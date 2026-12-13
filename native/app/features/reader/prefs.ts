import { signal } from "nsh";

export type ReaderMode = "verse" | "reading";

const tajweedOn = signal(false);
const wordsOn = signal(false);
const arabicSize = signal(28);
const laneSize = signal(16);

export const ARABIC_SIZE = { min: 18, max: 48, step: 2 } as const;
export const LANE_SIZE = { min: 12, max: 26, step: 1 } as const;

export const ReaderPrefs = {
  tajweed: (): boolean => tajweedOn(),
  setTajweed: (on: boolean): void => tajweedOn.set(on),
  words: (): boolean => wordsOn(),
  setWords: (on: boolean): void => wordsOn.set(on),
  arabicSize: (): number => arabicSize(),
  laneSize: (): number => laneSize(),
  bumpArabic(delta: number): void {
    arabicSize.set(Math.min(ARABIC_SIZE.max, Math.max(ARABIC_SIZE.min, arabicSize() + delta)));
  },
  bumpLane(delta: number): void {
    laneSize.set(Math.min(LANE_SIZE.max, Math.max(LANE_SIZE.min, laneSize() + delta)));
  },
};
