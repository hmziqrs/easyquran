import { clamp } from "es-toolkit";

import type { JsonRecord, JsonValue } from "#lib/storage/decoders.js";
import { asArray, asNumber, asObject, asString, readJSON, removeJSON, tryWriteJSON } from "#lib/storage/index.js";

import { defaultRecordingId, recordingById, reciterById, type AudioRecording } from "./catalogue";
import { cacheAudioFile, cachedAudioObjectUrl, offlineAllowed, type CacheResult } from "./offline";
import { DEFAULT_PLAYBACK_RATE, nearestRate, retryDelayMs, type PlaybackRate } from "./policy";
import {
  MAX_QUEUE_ITEMS,
  buildQueue,
  currentItem,
  isValidSegment,
  queueAt,
  stepQueue,
  surahBoundary,
  type PlayQueue,
  type QueueItem,
  type QueueSegment,
} from "./queue";
import {
  holdScreenAwake,
  normalizePlan,
  planSteps,
  runRepeat,
  waitMs,
  type RepeatPlanInput,
  type RepeatStep,
} from "./repeat";
import { isAllowedAudioUrl, resolveAyahAudio } from "./url";

export type AudioStatus = "idle" | "loading" | "playing" | "paused" | "error";

type Outcome = "ended" | "error" | "blocked" | "aborted";

export class AudioLoadError extends Error {
  constructor() {
    super("audio-load-failed");
    this.name = "AudioLoadError";
  }
}

export const AUDIO_SESSION_KEY = "easyquran.audio.session.v1";
export const AUDIO_PREFS_KEY = "easyquran.audio.prefs.v1";

interface SavedPrefs {
  readonly recordingId: string | undefined;
  readonly rate: number | undefined;
}

function parsePrefs(raw: JsonValue | undefined): SavedPrefs {
  const obj = asObject(raw);
  return {
    recordingId: obj ? asString(obj.recordingId) : undefined,
    rate: obj ? asNumber(obj.rate, 0, 2) : undefined,
  };
}

interface SavedSession {
  readonly recordingId: string;
  readonly segments: readonly QueueSegment[];
  readonly index: number;
  readonly rate: number;
}

function decodeSegment(obj: JsonRecord | undefined): QueueSegment | undefined {
  if (!obj) return undefined;
  const surah = asNumber(obj.surah, 1, 114);
  const from = asNumber(obj.from, 1, 286);
  const to = asNumber(obj.to, 1, 286);
  if (surah === undefined || from === undefined || to === undefined) return undefined;
  const segment = { surah, from, to };
  return isValidSegment(segment) ? segment : undefined;
}

function parseSession(raw: JsonValue | undefined): SavedSession | null {
  const obj = asObject(raw);
  if (!obj) return null;
  const recordingId = asString(obj.recordingId);
  const index = asNumber(obj.index, 0, MAX_QUEUE_ITEMS);
  const rate = asNumber(obj.rate, 0, 2);
  if (recordingId === undefined || index === undefined || rate === undefined) return null;
  const segments = asArray(obj.segments, (item) => decodeSegment(asObject(item)));
  return { recordingId, segments, index, rate };
}

function isNotAllowed(error: Error): boolean {
  return error.name === "NotAllowedError";
}

class AudioEngine {
  status = $state<AudioStatus>("idle");
  recordingId = $state<string | null>(null);
  queue = $state.raw<PlayQueue | null>(null);
  repeatStep = $state.raw<RepeatStep | null>(null);
  positionSec = $state(0);
  durationSec = $state(0);
  rate = $state<PlaybackRate>(DEFAULT_PLAYBACK_RATE);
  attempt = $state(0);
  caching = $state(false);
  panelOpen = $state(false);
  repeatRequest = $state.raw<{
    readonly surah: number;
    readonly from: number;
    readonly to: number;
    readonly seq: number;
  } | null>(null);

  #el: HTMLAudioElement | null = null;
  #settle: ((outcome: Outcome) => void) | null = null;
  #token: object | null = null;
  #startSec = 0;
  #endSec: number | null = null;
  #run: AbortController | null = null;
  #objectUrl: string | null = null;
  #releaseWake: (() => void) | null = null;
  #hydrated = false;
  #held = false;
  #heldStatus: AudioStatus = "loading";
  #resume: (() => void) | null = null;

  get recording(): AudioRecording | undefined {
    return this.recordingId === null ? undefined : recordingById(this.recordingId);
  }

  get item(): QueueItem | undefined {
    return this.queue === null ? undefined : currentItem(this.queue);
  }

  get preferredRecordingId(): string | undefined {
    return this.recordingId ?? defaultRecordingId();
  }

  hydrate(): void {
    if (this.#hydrated) return;
    this.#hydrated = true;
    const prefs = parsePrefs(readJSON(AUDIO_PREFS_KEY));
    if (prefs.recordingId !== undefined && recordingById(prefs.recordingId)) {
      this.recordingId = prefs.recordingId;
    }
    if (prefs.rate !== undefined) this.rate = nearestRate(prefs.rate);
    const saved = parseSession(readJSON(AUDIO_SESSION_KEY));
    if (!saved || !recordingById(saved.recordingId)) return;
    const queue = buildQueue(saved.segments);
    if (!queue) return;
    this.recordingId = saved.recordingId;
    this.queue = queueAt(queue, saved.index) ?? queue;
    this.rate = nearestRate(saved.rate);
    this.status = "paused";
  }

  playQueue(recordingId: string, segments: readonly QueueSegment[]): boolean {
    if (!recordingById(recordingId)) return false;
    const queue = buildQueue(segments);
    if (!queue) return false;
    this.recordingId = recordingId;
    this.queue = queue;
    this.#persist();
    this.#runQueue();
    return true;
  }

  play(): void {
    if (!this.#run) {
      if (this.queue) this.#runQueue();
      return;
    }
    if (this.#held) {
      this.status = this.#heldStatus;
      this.#releaseHold();
    }
    const el = this.#el;
    const token = this.#token;
    if (el && token && this.#settle && el.paused) this.#startElement(el, token);
  }

  pause(): void {
    if (this.status === "playing" || this.status === "loading") {
      this.#heldStatus = this.status;
      this.status = "paused";
    }
    if (this.#run) this.#held = true;
    this.#declarePlayback("none");
    this.#el?.pause();
  }

  toggle(): void {
    if (this.status === "playing" || this.status === "loading") this.pause();
    else this.play();
  }

  next(): void {
    if (this.queue) this.#moveTo(stepQueue(this.queue, 1));
  }

  prev(): void {
    if (this.queue) this.#moveTo(stepQueue(this.queue, -1));
  }

  nextSurah(): void {
    const index = this.#boundary(1);
    if (index !== null) this.jumpTo(index);
  }

  prevSurah(): void {
    const index = this.#boundary(-1);
    if (index !== null) this.jumpTo(index);
  }

  jumpTo(index: number): void {
    if (!this.queue) return;
    this.#moveTo(queueAt(this.queue, index));
  }

  seek(sec: number): void {
    const el = this.#el;
    if (!el || !Number.isFinite(sec)) return;
    const span = this.durationSec;
    el.currentTime = this.#startSec + clamp(sec, 0, span > 0 ? span : 0);
  }

  setRate(value: number): void {
    const rate = nearestRate(value);
    this.rate = rate;
    if (this.#el) this.#el.playbackRate = rate;
    this.#persist();
    this.#persistPrefs();
  }

  setRecording(recordingId: string): void {
    if (!recordingById(recordingId) || recordingId === this.recordingId) return;
    const resume = this.status === "playing" || this.status === "loading";
    if (this.repeatStep !== null) this.stop();
    this.recordingId = recordingId;
    this.#persist();
    this.#persistPrefs();
    if (resume && this.queue) this.#runQueue();
    else this.#cancel();
  }

  setPanelOpen(open: boolean): void {
    this.panelOpen = open;
  }

  close(): void {
    this.#cancel();
    this.#releaseObjectUrl();
    this.queue = null;
    this.panelOpen = false;
    this.positionSec = 0;
    this.durationSec = 0;
    this.status = "idle";
    removeJSON(AUDIO_SESSION_KEY);
  }

  requestRepeat(surah: number, from: number, to: number): void {
    if (!this.queue) this.#cue({ surah, from, to });
    const seq = (this.repeatRequest?.seq ?? 0) + 1;
    this.repeatRequest = { surah, from, to, seq };
    this.panelOpen = true;
  }

  retry(): void {
    if (this.queue) this.#runQueue();
  }

  stop(): void {
    this.#cancel();
    this.status = this.queue ? "paused" : "idle";
  }

  startRepeat(recordingId: string, input: RepeatPlanInput, ayahCount: number): boolean {
    const recording = recordingById(recordingId);
    const plan = recording ? normalizePlan(input, ayahCount) : null;
    if (!recording || !plan) return false;
    const queue = this.#queueCovering(plan);
    if (!queue) return false;
    this.#cancel();
    this.recordingId = recording.id;
    const controller = new AbortController();
    const signal = controller.signal;
    this.#run = controller;
    this.#releaseWake = holdScreenAwake();
    const steps = planSteps(plan);
    void (async () => {
      try {
        const result = await runRepeat(
          steps,
          plan.delayMs,
          {
            play: async (step, playSignal) => {
              const outcome = await this.#playItem(recording, step, playSignal);
              if (outcome === "blocked") throw new AudioLoadError();
            },
            wait: (ms, waitSignal) => this.#repeatGap(ms, waitSignal),
            onStep: (step) => {
              this.repeatStep = step;
              this.#showStep(queue, step);
            },
          },
          signal,
        );
        if (result === "done") this.status = "idle";
      } catch {
        if (!signal.aborted) this.status = "error";
      } finally {
        if (this.#run === controller) {
          this.#run = null;
          this.repeatStep = null;
          this.#releaseWakeLock();
        }
      }
    })();
    return true;
  }

  stopRepeat(): void {
    if (this.repeatStep === null) return;
    this.stop();
  }

  async cacheQueue(): Promise<CacheResult> {
    const recording = this.recording;
    const queue = this.queue;
    if (!recording || !queue || !offlineAllowed(recording)) return "failed";
    const urls = new Set<string>();
    for (const item of queue.items) {
      const resolved = resolveAyahAudio(recording, item);
      if (resolved) urls.add(resolved.url);
    }
    this.caching = true;
    try {
      for (const url of urls) {
        if (!isAllowedAudioUrl(url)) return "failed";
        const result = await cacheAudioFile(recording, url);
        if (result !== "ok") return result;
      }
      return "ok";
    } finally {
      this.caching = false;
    }
  }

  #cue(segment: QueueSegment): void {
    const recordingId = this.preferredRecordingId;
    const queue = buildQueue([segment]);
    if (recordingId === undefined || !queue) return;
    this.recordingId = recordingId;
    this.queue = queue;
    this.status = "paused";
  }

  #queueCovering({ surah, from, to }: QueueSegment): PlayQueue | null {
    const holds = (ayah: number): boolean =>
      this.queue?.items.some((item) => item.surah === surah && item.ayah === ayah) ?? false;
    return holds(from) && holds(to) ? this.queue : buildQueue([{ surah, from, to }]);
  }

  #showStep(queue: PlayQueue, step: RepeatStep): void {
    const index = queue.items.findIndex((item) => item.surah === step.surah && item.ayah === step.ayah);
    this.queue = queueAt(queue, index) ?? queue;
    this.#persist();
    this.#updateMediaSession();
  }

  #boundary(direction: 1 | -1): number | null {
    return this.queue === null ? null : surahBoundary(this.queue, direction);
  }

  #moveTo(next: PlayQueue | null): void {
    if (next === null) return;
    this.queue = next;
    this.#persist();
    this.#runQueue();
  }

  #element(): HTMLAudioElement {
    if (this.#el) return this.#el;
    const el = new Audio();
    el.preload = "auto";
    el.addEventListener("loadedmetadata", () => {
      if (this.#startSec > 0) el.currentTime = this.#startSec;
      const end = this.#endSec ?? el.duration;
      this.durationSec = Number.isFinite(end) ? Math.max(0, end - this.#startSec) : 0;
    });
    el.addEventListener("timeupdate", () => {
      this.positionSec = Math.max(0, el.currentTime - this.#startSec);
      if (this.#endSec !== null && el.currentTime >= this.#endSec) {
        el.pause();
        this.#settleWith("ended");
      }
    });
    el.addEventListener("ended", () => this.#settleWith("ended"));
    el.addEventListener("error", () => this.#settleWith("error"));
    el.addEventListener("playing", () => {
      this.status = "playing";
      this.attempt = 0;
    });
    el.addEventListener("waiting", () => {
      if (this.status === "playing") this.status = "loading";
    });
    el.addEventListener("pause", () => {
      if (this.status === "playing" && this.#settle) this.status = "paused";
    });
    this.#el = el;
    this.#wireMediaSession();
    return el;
  }

  #wireMediaSession(): void {
    if (!("mediaSession" in navigator)) return;
    const session = navigator.mediaSession;
    const handlers: readonly [MediaSessionAction, () => void][] = [
      ["play", () => this.play()],
      ["pause", () => this.pause()],
      ["previoustrack", () => this.prev()],
      ["nexttrack", () => this.next()],
      ["seekbackward", () => this.seek(this.positionSec - 10)],
      ["seekforward", () => this.seek(this.positionSec + 10)],
    ];
    for (const [action, handler] of handlers) {
      try {
        session.setActionHandler(action, handler);
      } catch {
        // why: setActionHandler throws for actions this browser does not support.
      }
    }
  }

  #updateMediaSession(): void {
    if (!("mediaSession" in navigator)) return;
    const item = this.item;
    const recording = this.recording;
    if (!item || !recording) return;
    try {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: `${item.surah}:${item.ayah}`,
        artist: reciterById(recording.reciterId)?.name ?? "",
        album: recording.label,
      });
    } catch {
      // why: MediaMetadata is missing in some browsers, so the constructor throws there.
    }
  }

  #settleWith(outcome: Outcome): void {
    const settle = this.#settle;
    this.#settle = null;
    settle?.(outcome);
  }

  #startElement(el: HTMLAudioElement, token: object): void {
    el.play().catch((error: Error) => {
      if (this.#token !== token) return;
      if (error.name !== "AbortError") {
        this.#settleWith(isNotAllowed(error) ? "blocked" : "error");
        return;
      }
      if (el.paused && this.status === "loading") this.status = "paused";
    });
  }

  #untilReleased(signal: AbortSignal): Promise<void> {
    if (signal.aborted) return Promise.resolve();
    return new Promise((resolve) => {
      const finish = (): void => {
        signal.removeEventListener("abort", finish);
        this.#resume = null;
        resolve();
      };
      this.#resume = finish;
      signal.addEventListener("abort", finish, { once: true });
    });
  }

  #releaseHold(): void {
    this.#held = false;
    this.#resume?.();
  }

  #declarePlayback(state: MediaSessionPlaybackState): void {
    if ("mediaSession" in navigator) navigator.mediaSession.playbackState = state;
  }

  async #repeatGap(ms: number, signal: AbortSignal): Promise<void> {
    if (!this.#held) {
      this.status = "playing";
      this.#declarePlayback("playing");
    }
    await waitMs(ms, signal);
    this.#declarePlayback("none");
  }

  #releaseObjectUrl(): void {
    if (this.#objectUrl === null) return;
    URL.revokeObjectURL(this.#objectUrl);
    this.#objectUrl = null;
  }

  #releaseWakeLock(): void {
    this.#releaseWake?.();
    this.#releaseWake = null;
  }

  #cancel(): void {
    this.#run?.abort();
    this.#run = null;
    this.repeatStep = null;
    this.#settleWith("aborted");
    this.#held = false;
    this.#declarePlayback("none");
    this.#el?.pause();
    this.#releaseWakeLock();
  }

  #runQueue(): void {
    this.#cancel();
    const controller = new AbortController();
    this.#run = controller;
    void this.#drive(controller);
  }

  async #drive(controller: AbortController): Promise<void> {
    const signal = controller.signal;
    try {
      while (!signal.aborted) {
        const queue = this.queue;
        const recording = this.recording;
        const item = queue ? currentItem(queue) : undefined;
        if (!queue || !recording || !item) {
          this.status = "error";
          return;
        }
        this.#updateMediaSession();
        const outcome = await this.#playItem(recording, item, signal);
        if (outcome !== "ended") return;
        const next = stepQueue(queue, 1);
        if (!next) {
          this.status = "idle";
          return;
        }
        this.queue = next;
        this.#persist();
      }
    } catch {
      if (!signal.aborted) this.status = "error";
    } finally {
      if (this.#run === controller) this.#run = null;
    }
  }

  async #playItem(
    recording: AudioRecording,
    item: { readonly surah: number; readonly ayah: number },
    signal: AbortSignal,
  ): Promise<Outcome> {
    for (let attempt = 0; ; attempt++) {
      if (this.#held) await this.#untilReleased(signal);
      if (signal.aborted) return "aborted";
      const resolved = resolveAyahAudio(recording, item);
      if (!resolved || !isAllowedAudioUrl(resolved.url)) throw new AudioLoadError();
      this.status = "loading";
      const local = await cachedAudioObjectUrl(recording, resolved.url);
      if (signal.aborted) {
        if (local) URL.revokeObjectURL(local);
        return "aborted";
      }
      const el = this.#element();
      this.#releaseObjectUrl();
      this.#objectUrl = local;
      this.#startSec = resolved.startSec;
      this.#endSec = resolved.endSec;
      this.positionSec = 0;
      this.durationSec = 0;
      el.playbackRate = this.rate;

      const token = {};
      this.#token = token;
      const outcome = new Promise<Outcome>((resolve) => {
        this.#settle = resolve;
      });
      const onAbort = (): void => {
        el.pause();
        this.#settleWith("aborted");
      };
      signal.addEventListener("abort", onAbort, { once: true });
      el.src = local ?? resolved.url;
      if (!this.#held) this.#startElement(el, token);

      const result = await outcome;
      signal.removeEventListener("abort", onAbort);
      if (result === "ended" || result === "aborted") return result;
      if (result === "blocked") {
        this.status = "paused";
        return "blocked";
      }
      const wait = retryDelayMs(attempt + 1);
      if (wait === null) throw new AudioLoadError();
      this.attempt = attempt + 1;
      this.#heldStatus = "loading";
      this.status = this.#held ? "paused" : "loading";
      await waitMs(wait, signal);
    }
  }

  #persistPrefs(): void {
    tryWriteJSON(AUDIO_PREFS_KEY, { recordingId: this.recordingId, rate: this.rate });
  }

  #persist(): void {
    const queue = this.queue;
    if (!queue || this.recordingId === null) return;
    tryWriteJSON(AUDIO_SESSION_KEY, {
      recordingId: this.recordingId,
      segments: queue.segments,
      index: queue.index,
      rate: this.rate,
    });
  }
}

export const audio = new AudioEngine();
