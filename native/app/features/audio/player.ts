import { AudioPlayer, computed, signal } from "nsh";
import { EqAudio, EqPlatform, EqRepeatRun, type Queue, type QueueEntry, type RepeatInput, type Step } from "eq-native";
import { PlatformStore } from "../../stores/app";
import { asList, asRecord, describeError, num, str, surahInfo } from "../reader/data";

export type PlaybackState = "idle" | "loading" | "playing" | "paused" | "error";

export interface Recording {
  id: string;
  label: string;
  reciterId: string;
  offlineAllowed: boolean;
}

export interface RepeatPreset {
  id: string;
  name: string;
  input: RepeatInput;
}

const queueState = signal<Queue | null>(null);
const playback = signal<PlaybackState>("idle");
const position = signal({ current: 0, duration: 0 });
const rateState = signal<number>(EqAudio.DEFAULT_PLAYBACK_RATE);
const recordingState = signal<string | null>(EqAudio.defaultRecordingId());
const repeatStep = signal<Step | null>(null);
const errorState = signal<string | null>(null);
const retrying = signal(false);

let player: AudioPlayer | null = null;
let playerUrl: string | null = null;
let segmentStart = 0;
let segmentEnd: number | null = null;
let attempt = 0;
let segmentDone = false;
let run: EqRepeatRun | null = null;
let waitTimer: number | undefined;
let generation = 0;

export const AudioStore = {
  queue: (): Queue | null => queueState(),
  state: (): PlaybackState => playback(),
  position: (): { current: number; duration: number } => position(),
  rate: (): number => rateState(),
  recordingId: (): string | null => recordingState(),
  repeatStep: (): Step | null => repeatStep(),
  error: (): string | null => errorState(),
  retrying: (): boolean => retrying(),
  repeating: (): boolean => repeatStep() !== null,
};

export const currentAyah = computed<QueueEntry | null>(() => {
  const queue = queueState();
  if (queue === null) return null;
  return EqAudio.queueCurrent(queue);
});

export function audioAvailable(): boolean {
  return EqAudio.enabled() && recordingState() !== null;
}

export function recordings(): Recording[] {
  const out: Recording[] = [];
  for (const item of asList(EqAudio.recordings())) {
    const record = asRecord(item);
    if (record === null) continue;
    out.push({
      id: str(record, "id"),
      label: str(record, "label"),
      reciterId: str(record, "reciterId"),
      offlineAllowed: record.offlineAllowed === true,
    });
  }
  return out;
}

export function presets(): RepeatPreset[] {
  return presetsOf(EqAudio.presets());
}

function presetsOf(value: unknown): RepeatPreset[] {
  const out: RepeatPreset[] = [];
  for (const item of asList(value)) {
    const record = asRecord(item);
    const input = asRecord(record?.input ?? null);
    if (record === null || input === null) continue;
    out.push({
      id: str(record, "id"),
      name: str(record, "name"),
      input: {
        surah: num(input, "surah"),
        from: num(input, "from"),
        to: num(input, "to"),
        ayahRepeat: num(input, "ayahRepeat"),
        setRepeat: num(input, "setRepeat"),
        delayMs: num(input, "delayMs"),
      },
    });
  }
  return out;
}

export function savePreset(name: string, input: RepeatInput): RepeatPreset[] {
  return presetsOf(EqAudio.addPreset(name, input));
}

export function deletePreset(id: string): RepeatPreset[] {
  return presetsOf(EqAudio.removePreset(id));
}

function holdAwake(on: boolean): void {
  try {
    EqPlatform.holdScreenAwake(on);
  } catch (error) {
    PlatformStore.breadcrumb(`screen awake refused: ${describeError(error)}`);
  }
}

function setPlayback(next: PlaybackState): void {
  playback.set(next);
}

function releasePlayer(): void {
  if (player !== null) player.dispose();
  player = null;
  playerUrl = null;
}

function clearWait(): void {
  if (waitTimer !== undefined) clearTimeout(waitTimer);
  waitTimer = undefined;
}

function fail(message: string): void {
  generation += 1;
  clearWait();
  releasePlayer();
  errorState.set(message);
  retrying.set(false);
  setPlayback("error");
}

function finishSegment(): void {
  if (segmentDone) return;
  segmentDone = true;
  if (playback() === "paused") return;
  advance();
}

function advance(): void {
  if (run !== null) {
    stepRepeat();
    return;
  }
  const queue = queueState();
  if (queue === null) return;
  const next = EqAudio.queueStep(queue, true);
  if (next === null) {
    stop();
    return;
  }
  queueState.set(next);
  void playCurrent();
}

function attach(next: AudioPlayer): void {
  next.on("progress", (progress) => {
    if (next !== player) return;
    position.set({ current: progress.currentTime, duration: progress.duration });
    if (segmentEnd !== null && progress.currentTime >= segmentEnd) finishSegment();
  });
  next.on("buffer", (buffer) => {
    if (next !== player) return;
    if (buffer.buffering) {
      if (playback() === "playing") setPlayback("loading");
      return;
    }
    if (playback() === "loading") setPlayback("playing");
  });
  next.on("end", () => {
    if (next === player) finishSegment();
  });
  next.on("error", (info) => {
    if (next !== player) return;
    if (playback() === "paused") {
      releasePlayer();
      return;
    }
    retryOrFail(info.message);
  });
}

function retryOrFail(message: string): void {
  attempt += 1;
  const delay = attempt <= EqAudio.MAX_LOAD_RETRIES ? EqAudio.retryDelayMs(attempt) : null;
  if (delay === null) {
    fail(message);
    return;
  }
  releasePlayer();
  retrying.set(true);
  generation += 1;
  const token = generation;
  clearWait();
  waitTimer = setTimeout(() => {
    if (token === generation) void playCurrent();
  }, delay);
}

async function playCurrent(): Promise<void> {
  const queue = queueState();
  const recording = recordingState();
  if (queue === null || recording === null) return;
  const entry = EqAudio.queueCurrent(queue);
  if (entry === null) return;
  segmentDone = false;
  const resolved = EqAudio.resolve(recording, entry.surah, entry.ayah);
  if (resolved === null || !EqAudio.isAllowedUrl(resolved.url)) {
    fail(`no audio for ${entry.surah}:${entry.ayah}`);
    return;
  }
  generation += 1;
  const token = generation;
  errorState.set(null);
  segmentStart = resolved.startSec;
  segmentEnd = resolved.endSec ?? null;
  setPlayback("loading");
  try {
    if (player === null || playerUrl !== resolved.url) {
      releasePlayer();
      const next = new AudioPlayer(resolved.url, { rate: rateState() });
      player = next;
      playerUrl = resolved.url;
      attach(next);
    }
    const active = player;
    if (segmentStart > 0) active.seek(segmentStart);
    await active.play();
    if (token !== generation) return;
    attempt = 0;
    retrying.set(false);
    setPlayback("playing");
  } catch (error) {
    if (token !== generation) return;
    retryOrFail(describeError(error));
  }
}

function startQueue(queue: Queue | null): void {
  if (queue === null) {
    fail("empty queue");
    return;
  }
  attempt = 0;
  queueState.set(queue);
  void playCurrent();
}

export function playFrom(surah: number, ayah: number, to?: number): void {
  cancelRepeat();
  const last = to ?? surahInfo(surah)?.ayahCount ?? ayah;
  startQueue(EqAudio.buildQueue([{ surah, from: ayah, to: Math.max(ayah, last) }]));
}

export function playSurah(surah: number): void {
  playFrom(surah, 1);
}

export function pause(): void {
  if (playback() !== "playing" && playback() !== "loading") return;
  generation += 1;
  clearWait();
  retrying.set(false);
  if (player !== null) player.pause();
  setPlayback("paused");
}

export function resume(): void {
  if (playback() !== "paused" && playback() !== "error") return;
  attempt = 0;
  if (segmentDone) {
    advance();
    return;
  }
  if (player === null) {
    void playCurrent();
    return;
  }
  generation += 1;
  const token = generation;
  const active = player;
  setPlayback("loading");
  active.play().then(
    () => {
      if (token === generation) setPlayback("playing");
    },
    (error: unknown) => {
      if (token === generation) retryOrFail(describeError(error));
    },
  );
}

export function togglePlay(): void {
  if (playback() === "playing" || playback() === "loading") {
    pause();
    return;
  }
  resume();
}

export function step(forward: boolean): void {
  const queue = queueState();
  if (queue === null) return;
  const next = EqAudio.queueStep(queue, forward);
  if (next === null) return;
  cancelRepeat();
  attempt = 0;
  queueState.set(next);
  void playCurrent();
}

export function stepSurah(forward: boolean): void {
  const queue = queueState();
  if (queue === null) return;
  const index = EqAudio.surahBoundary(queue, forward);
  if (index === null) return;
  const next = EqAudio.queueAt(queue, index);
  if (next === null) return;
  cancelRepeat();
  attempt = 0;
  queueState.set(next);
  void playCurrent();
}

export function seekTo(seconds: number): void {
  if (player === null) return;
  if (playback() === "paused") segmentDone = false;
  player.seek(Math.max(0, seconds));
}

export function setRate(value: number): void {
  const rate = EqAudio.nearestRate(value);
  rateState.set(rate);
  if (player !== null) player.rate = rate;
}

export function setRecording(id: string): void {
  if (id === recordingState()) return;
  recordingState.set(id);
  releasePlayer();
  if (segmentDone) return;
  if (playback() !== "playing" && playback() !== "loading") return;
  attempt = 0;
  void playCurrent();
}

export function stop(): void {
  generation += 1;
  cancelRepeat();
  clearWait();
  releasePlayer();
  queueState.set(null);
  position.set({ current: 0, duration: 0 });
  errorState.set(null);
  retrying.set(false);
  setPlayback("idle");
}

function cancelRepeat(): void {
  if (run === null) return;
  run.cancel();
  run.dispose();
  run = null;
  repeatStep.set(null);
  clearWait();
  holdAwake(false);
}

function stepRepeat(): void {
  const active = run;
  if (active === null) return;
  const next = active.next();
  if (next.action === "play" && next.step !== null && next.step !== undefined) {
    const current = next.step;
    repeatStep.set(current);
    attempt = 0;
    queueState.set(EqAudio.buildQueue([{ surah: current.surah, from: current.ayah, to: current.ayah }]));
    void playCurrent();
    return;
  }
  if (next.action === "wait") {
    const token = generation;
    setPlayback("playing");
    if (player !== null) player.pause();
    clearWait();
    waitTimer = setTimeout(() => {
      if (token === generation) stepRepeat();
    }, next.waitMs ?? 0);
    return;
  }
  cancelRepeat();
  stop();
}

export function startRepeat(input: RepeatInput): boolean {
  const plan = EqAudio.normalizePlan(input);
  if (plan === null || EqAudio.planLength(plan) === 0) return false;
  stop();
  run = new EqRepeatRun(plan);
  holdAwake(true);
  stepRepeat();
  return true;
}

export function stopRepeat(): void {
  stop();
}
