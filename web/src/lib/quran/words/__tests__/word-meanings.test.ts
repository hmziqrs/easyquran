import { describe, expect, it } from "vitest";

import { alignVerse, lexicalTokens, type SourceWord } from "#lib/quran/words/align.js";
import { enabledMeaningSources } from "#lib/quran/words/meaning-sources.js";
import { verseMeanings } from "#lib/quran/words/verse-meanings.js";

function words(...pairs: readonly (readonly [string, string])[]): SourceWord[] {
  return pairs.map(([arabic, meaning]) => ({ arabic, meaning }));
}

function meaningsOf(text: string, source: readonly SourceWord[]): string[] {
  return alignVerse(text, source).rows.map(([, , meaning]) => meaning);
}

describe("word meaning alignment", () => {
  it("skips pause marks and sajdah signs without shifting meanings", () => {
    const rows = alignVerse("لَا رَيْبَ ۛ فِيهِ ۩", words(["لَا", "no"], ["رَيْبَ ۛ", "doubt"], ["فِيهِ", "in it"])).rows;
    expect(rows.map(([token, , meaning]) => [token, meaning])).toEqual([
      [1, "no"],
      [2, "doubt"],
      [4, "in it"],
    ]);
  });

  it("puts a meaning on the first half of a split word and joins merged words", () => {
    expect(meaningsOf("بَعْدَ مَا جَآءَكَ", words(["بَعْدَمَا", "after what"], ["جَآءَكَ", "came"]))).toEqual([
      "after what",
      "",
      "came",
    ]);
    expect(meaningsOf("بَعْدَمَا", words(["بَعْدَ", "after"], ["مَا", "what"]))).toEqual(["after what"]);
  });

  it("leaves an unknown word blank instead of borrowing a neighbour's meaning", () => {
    const source = words(["قُلْ", "say"], ["كِتَٰبٌ", "book"], ["أَحَدٌ", "one"]);
    expect(meaningsOf("قُلْ هُوَ أَحَدٌ", source)).toEqual(["say", "", "one"]);
  });

  it("shows nothing for a verse whose reader text differs from the aligned one", () => {
    const rows = alignVerse("قُلْ هُوَ", words(["قُلْ", "say"], ["هُوَ", "he"])).rows;
    const entryAt = (word: number) => {
      const row = rows.find(([token]) => token === word);
      return row === undefined ? undefined : { arabic: row[1], meaning: row[2], transliteration: "" };
    };
    expect(verseMeanings(lexicalTokens("قُلْ هُوَ"), entryAt)?.get(2)).toBe("he");
    expect(verseMeanings(lexicalTokens("هُوَ قُلْ"), entryAt)).toBeUndefined();
  });

  it("ships no unlicensed source to production", () => {
    expect(enabledMeaningSources(true)).toEqual([]);
  });
});
