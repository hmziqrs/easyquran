import { describe, expect, it } from "vite-plus/test";

import { sliceWords } from "#lib/quran/words/tokens.js";
import { transliterate } from "#lib/quran/words/transliterate.js";

const FATIHAH_1_1 = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";

const CASES: ReadonlyArray<readonly [string, string]> = [
  ["ٱلْحَمْدُ", "al-Ḥamdu"],
  ["لِلَّهِ", "lillāhi"],
  ["رَبِّ", "rabbi"],
  ["ٱلْعَٰلَمِينَ", "al-ʿĀlamīna"],
  ["مَٰلِكِ", "māliki"],
  ["يَوْمِ", "yawmi"],
  ["ٱلدِّينِ", "ad-Dīni"],
  ["إِيَّاكَ", "iyyāka"],
  ["نَسْتَعِينُ", "nastaʿīnu"],
  ["ٱهْدِنَا", "ihdinā"],
  ["ٱلصِّرَٰطَ", "aṣ-Ṣirāṭa"],
  ["ٱلَّذِينَ", "alladhīna"],
  ["أَنْعَمْتَ", "anʿamta"],
  ["عَلَيْهِمْ", "ʿalayhim"],
  ["ٱلضَّآلِّينَ", "aḍ-Ḍāllīna"],
  ["قَالُوا۟", "qālū"],
  ["إِنَّهُۥ", "innahū"],
  ["عَلَىٰ", "ʿalā"],
  ["بِٱللَّهِ", "billāhi"],
  ["رَحْمَةً", "raḥmatan"],
  ["ٱلسَّمَآءِ", "as-Samāʾi"],
  ["الله", "Allāh"],
  ["۞", ""],
];

describe("transliterate", () => {
  it("reads Al-Fatihah 1:1 word by word without touching the Arabic bytes", () => {
    const words = sliceWords(FATIHAH_1_1).filter((slice) => slice.word !== null);
    expect(words.map((slice) => transliterate(slice.text))).toEqual([
      "bismi",
      "Allāhi",
      "ar-Raḥmāni",
      "ar-Raḥīmi",
    ]);
    expect(
      sliceWords(FATIHAH_1_1)
        .map((slice) => slice.text)
        .join(""),
    ).toBe(FATIHAH_1_1);
  });

  it.each(CASES)("%s reads as %s", (arabic, latin) => {
    expect(transliterate(arabic)).toBe(latin);
  });
});
