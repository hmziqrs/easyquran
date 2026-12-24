import { signal } from "nsh";

import { ARABIC_SIZE, changePrefs, prefs } from "../settings/prefs";
import { webFontId } from "../settings/webSettings";

export type ReaderMode = "verse" | "reading";

const tajweedOn = signal(false);
const wordsOn = signal(false);

export const ReaderPrefs = {
  tajweed: (): boolean => tajweedOn(),
  setTajweed: (on: boolean): void => tajweedOn.set(on),
  words: (): boolean => wordsOn(),
  setWords: (on: boolean): void => wordsOn.set(on),
  arabicSize: (): number => prefs().arabicSize,
  laneSize: (): number => prefs().translationSize,
  arabicFont: (): string | undefined => webFontId(prefs().arabicFont),
  laneFont(rtl: boolean): string | undefined {
    if (rtl || prefs().translationFont !== "serif") return undefined;
    return "serif";
  },
  bumpArabic(delta: number): void {
    const size = Math.min(ARABIC_SIZE.max, Math.max(ARABIC_SIZE.min, prefs().arabicSize + delta));
    changePrefs({ arabicSize: size });
  },
};
