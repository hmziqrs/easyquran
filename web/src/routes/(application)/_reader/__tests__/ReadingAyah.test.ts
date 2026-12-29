import { mount } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { nav } = vi.hoisted(() => ({
  nav: { url: { hash: "" }, params: {} },
}));

vi.mock("$app/env", () => ({ browser: true }));
vi.mock("$app/state", () => ({ page: nav }));

import ReadingAyah from "#src/routes/(application)/_reader/ReadingAyah.svelte";

let target: HTMLElement;

beforeEach(() => {
  nav.params = {};
  target = document.createElement("div");
  document.body.appendChild(target);
});

describe("ReadingAyah translation rendering (TRX-02, TRX-11, EC-45)", () => {
  it("shows the empty-verse note under the declared direction with the catalogue name", () => {
    nav.params = { lang: "ku", translator: "asan" };
    mount(ReadingAyah, {
      target,
      props: { text: "", n: 3, vKey: "108:3", isTranslation: true, translationLang: "ku" },
    });
    const line = target.querySelector(".translation-text") as HTMLElement;
    expect(line.getAttribute("dir")).toBe("rtl");
    expect(line.querySelector(".verse-missing")?.textContent).toContain(
      "No translation for this verse in ته‌فسیری ئاسان.",
    );
  });

  it("parses transliteration marks into styled runs with the legend, never raw tags", () => {
    mount(ReadingAyah, {
      target,
      props: {
        text: "Bismi All<u>a</U>hi a<b>l</B>rra<u>h</U>m",
        n: 1,
        vKey: "1:1",
        isTranslation: true,
      },
    });
    const line = target.querySelector(".translation-text") as HTMLElement;
    expect(line.getAttribute("dir")).toBe("auto");
    expect(line.textContent).not.toContain("<");
    expect(line.querySelector("u.translit-long")?.textContent).toBe("a");
    expect(line.querySelector("b.translit-assimilated")?.textContent).toBe("l");
    expect(line.querySelector(".translit-legend")?.textContent).toContain("Underlined");
  });

  it("keeps the Arabic reading line untouched (no note, no legend)", () => {
    mount(ReadingAyah, { target, props: { text: "بِسْمِ", n: 1, vKey: "1:1" } });
    expect(target.querySelector(".arabic-text")).not.toBeNull();
    expect(target.querySelector(".verse-missing")).toBeNull();
    expect(target.querySelector(".translit-legend")).toBeNull();
  });
});
