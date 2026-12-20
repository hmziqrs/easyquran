import { clamp } from "es-toolkit";

export const PLAYBACK_RATES = [0.75, 1, 1.25, 1.5, 2] as const;
export type PlaybackRate = (typeof PLAYBACK_RATES)[number];
export const DEFAULT_PLAYBACK_RATE: PlaybackRate = 1;

export function nearestRate(value: number): PlaybackRate {
  if (!Number.isFinite(value)) return DEFAULT_PLAYBACK_RATE;
  let best: PlaybackRate = DEFAULT_PLAYBACK_RATE;
  let bestGap = Infinity;
  for (const rate of PLAYBACK_RATES) {
    const gap = Math.abs(rate - value);
    if (gap < bestGap) {
      best = rate;
      bestGap = gap;
    }
  }
  return best;
}

export const MAX_LOAD_RETRIES = 3;

export function retryDelayMs(attempt: number): number | null {
  if (!Number.isInteger(attempt) || attempt < 1 || attempt > MAX_LOAD_RETRIES) return null;
  return 1000 * 2 ** (attempt - 1);
}

export const OFFLINE_AUDIO_MAX_BYTES = 300 * 1024 * 1024;
export const OFFLINE_AUDIO_MAX_FILE_BYTES = 20 * 1024 * 1024;

export function admitOfflineBytes(usedBytes: number, fileBytes: number): boolean {
  if (!Number.isFinite(fileBytes) || fileBytes <= 0) return false;
  if (fileBytes > OFFLINE_AUDIO_MAX_FILE_BYTES) return false;
  return usedBytes + fileBytes <= OFFLINE_AUDIO_MAX_BYTES;
}

export const REPEAT_LIMITS = {
  ayahRepeat: { min: 1, max: 20 },
  setRepeat: { min: 1, max: 100 },
  delayMs: { min: 0, max: 10_000 },
} as const;

export const MAX_REPEAT_STEPS = 5000;

export function clampInt(value: number, limit: { readonly min: number; readonly max: number }): number {
  if (!Number.isFinite(value)) return limit.min;
  return clamp(Math.round(value), limit.min, limit.max);
}
