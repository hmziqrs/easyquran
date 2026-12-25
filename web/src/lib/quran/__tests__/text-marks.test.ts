import { describe, expect, it } from "vitest";

import { TRANSLATION_BY_ID } from "#lib/data/translations.js";
import {
  isTafsirTranslation,
  parseTranslationSegments,
  plainTranslationText,
  TAFSIR_TRANSLATION_IDS,
} from "#lib/quran/text-marks.js";

describe("tafsir allow-list guard (F22)", () => {
  it("every tafsir id is a baked translation row with a direction and credit", () => {
    for (const id of TAFSIR_TRANSLATION_IDS) {
      const row = TRANSLATION_BY_ID.get(id);
      expect(row, id).toBeDefined();
      expect(row?.name.trim() ?? "", id).not.toBe("");
      expect(["ltr", "rtl"], id).toContain(row?.direction);
    }
  });
});

describe("isTafsirTranslation (TRX-01 frozen allow-list)", () => {
  it("marks exactly the pure tafsir works filed among translations", () => {
    expect([...TAFSIR_TRANSLATION_IDS].toSorted()).toEqual(["ar.jalalayn", "ar.muyassar", "id.jalalayn"]);
    expect(isTafsirTranslation("ar.jalalayn")).toBe(true);
    expect(isTafsirTranslation("ar.muyassar")).toBe(true);
    expect(isTafsirTranslation("id.jalalayn")).toBe(true);
    expect(isTafsirTranslation("id.muntakhab")).toBe(false);
    expect(isTafsirTranslation("qul.r151.tafsir-e-usmani")).toBe(false);
    expect(isTafsirTranslation("ru.kuliev-alsaadi")).toBe(false);
    expect(isTafsirTranslation("en.sahih")).toBe(false);
    expect(isTafsirTranslation("ar")).toBe(false);
    expect(isTafsirTranslation("qul.ar.muyassar")).toBe(false);
    expect(isTafsirTranslation("ar.muyassar.v2")).toBe(false);
  });
});

function marked(text: string): [string, string][] {
  return parseTranslationSegments(text).map((segment) => [segment.text, segment.note ?? ""]);
}

describe("parseTranslationSegments", () => {
  it("parses transliteration runs with case-insensitive closers", () => {
    expect(parseTranslationSegments("All<u>a</U>hi a<b>l</B>r").map((s) => [s.text, s.underline, s.strong])).toEqual([
      ["All", false, false],
      ["a", true, false],
      ["hi a", false, false],
      ["l", false, true],
      ["r", false, false],
    ]);
  });

  it("reads plain, quoted and wrapped footnote tags as references", () => {
    expect(marked('a<sup foot_note=231153>1</sup> b<a class=f><sup foot_note="182954">2</sup></a>')).toEqual([
      ["a", ""],
      ["1", "231153"],
      [" b", ""],
      ["2", "182954"],
    ]);
  });

  it("rebuilds a footnote id that has a tag nested inside it", () => {
    expect(marked("x<sup foot_note=33<sup foot_note=326538>2</sup>3>1</sup>")).toEqual([
      ["x", ""],
      ["1", "3323"],
    ]);
  });

  it("keeps angle brackets that are part of the translation", () => {
    const text = "a < b, <جەننەت> and &gt;Dienet Gott. < Ich war Zeuge";
    expect(plainTranslationText(text)).toBe(text);
  });
});

describe("plainTranslationText", () => {
  it("drops references and grammatical marks and keeps wrapped words", () => {
    expect(
      plainTranslationText(
        "<span class=h>Master</span><sup foot_note=1>1</sup> of you<sup>sg</sup> <small>(all)</small> day <sup foot_note=2>2</sup>.",
      ),
    ).toBe("Master of you (all) day.");
    expect(plainTranslationText("Bismi All<u>a</U>hi a<b>l</B>rra<u>h</U>m")).toBe("Bismi Allahi alrrahm");
  });

  it("treats a bracket number as a reference only for QuranEnc translations with notes", () => {
    expect(plainTranslationText("Mercy[4] to all [١].", "quranenc.en.saheeh")).toBe("Mercy to all.");
    expect(plainTranslationText("Mercy[4]", "en.sahih")).toBe("Mercy[4]");
    expect(plainTranslationText("Mercy[4]")).toBe("Mercy[4]");
  });
});
