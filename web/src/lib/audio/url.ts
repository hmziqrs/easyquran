import type { AudioRecording } from "./catalogue";

export interface AyahRef {
  readonly surah: number;
  readonly ayah: number;
}

export interface ResolvedAyahAudio {
  readonly url: string;
  readonly startSec: number;
  readonly endSec: number | null;
}

const SURAH_COUNT = 114;

function pad3(n: number): string {
  return String(n).padStart(3, "0");
}

export function isSurahNumber(n: number): boolean {
  return Number.isInteger(n) && n >= 1 && n <= SURAH_COUNT;
}

export function isValidAyahRef(ref: AyahRef, ayahCount?: number): boolean {
  if (!isSurahNumber(ref.surah)) return false;
  if (!Number.isInteger(ref.ayah) || ref.ayah < 1) return false;
  return ayahCount === undefined || ref.ayah <= ayahCount;
}

export function expandTemplate(template: string, ref: AyahRef): string {
  return template.replaceAll("{surah}", pad3(ref.surah)).replaceAll("{ayah}", pad3(ref.ayah));
}

export function resolveAyahAudio(
  recording: AudioRecording,
  ref: AyahRef,
  ayahCount?: number,
): ResolvedAyahAudio | null {
  if (!isValidAyahRef(ref, ayahCount)) return null;
  const timing = recording.timing;
  if (timing.kind === "file-per-ayah") {
    return { url: expandTemplate(recording.urlTemplate, ref), startSec: 0, endSec: null };
  }
  const startMs = timing.ayahStartMs[ref.ayah];
  if (startMs === undefined) return null;
  const nextMs = timing.ayahStartMs[ref.ayah + 1];
  return {
    url: expandTemplate(recording.urlTemplate, ref),
    startSec: startMs / 1000,
    endSec: nextMs === undefined ? null : nextMs / 1000,
  };
}

export function isAllowedAudioUrl(url: string): boolean {
  try {
    return new URL(url).protocol === "https:";
  } catch {
    return false;
  }
}
