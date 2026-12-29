import { mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const h = vi.hoisted(() => {
  const entry = (spec: {
    id: string;
    language: string;
    languageCode: string;
    direction: "ltr" | "rtl";
    name: string;
    translator: string | null;
  }) => ({
    ...spec,
    sizeBytes: 2048,
    downloadUrl: "",
  });
  return {
    catalogue: [
      entry({
        id: "ar.muyassar",
        language: "Arabic",
        languageCode: "ar",
        direction: "rtl",
        name: "Al-Muyassar",
        translator: "Al-Muyassar",
      }),
      entry({
        id: "en.sahih",
        language: "English",
        languageCode: "en",
        direction: "ltr",
        name: "Saheeh International",
        translator: "Saheeh International",
      }),
      entry({
        id: "ur.jalandhry",
        language: "Urdu",
        languageCode: "ur",
        direction: "rtl",
        name: "Jalandhry",
        translator: "Maulana Jalal ad-Din",
      }),
      entry({
        id: "ms.basmeih",
        language: "Malay",
        languageCode: "ms",
        direction: "ltr",
        name: "Basmeih",
        translator: "Abdullah Muhammad Basmeih",
      }),
    ],
    nav: {
      url: new URL("https://example.test/al-fatihah"),
      params: {},
      state: {},
    },
    goto: vi.fn().mockResolvedValue(undefined),
    readerStub: {
      isVerseMode: true,
      isReadingMode: false,
    },
  };
});

vi.mock("$app/env", () => ({ browser: true, dev: false }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: undefined,
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
  PUBLIC_TURNSTILE_SITE_KEY: undefined,
}));
vi.mock("$app/state", () => ({ page: h.nav }));
vi.mock("$app/navigation", () => ({ goto: h.goto }));
vi.mock("#lib/stores/reader.svelte.js", () => ({ reader: h.readerStub }));
vi.mock("#lib/hotkeys.svelte.js", () => ({
  registerHotkey: () => ({ unregister: () => {} }),
}));
vi.mock("#lib/components/translation/translation-region.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("#lib/components/translation/translation-region.js")>();
  return { ...actual, detectCountries: () => [] };
});
vi.mock("#lib/quran/catalogue.js", () => {
  const byId = new Map(h.catalogue.map((t) => [t.id, t]));
  const translationSourceOf = (id: string): string => {
    if (id.startsWith("qul.")) return "qul";
    if (id.startsWith("quranenc.")) return "quranenc";
    return "tanzil";
  };
  return {
    TRANSLATION_CATALOGUE: h.catalogue,
    TRANSLATION_CATALOGUE_BY_ID: byId,
    translationSourceOf,
    flagFor: () => ({ flag: "\u{1F310}", country: "" }),
    nativeNameFor: () => null,
  };
});

import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";

import TranslationButton from "#src/routes/(application)/_reader/TranslationButton.svelte";

let target: HTMLElement;
let instance: ReturnType<typeof mount> | null = null;

beforeEach(() => {
  h.readerStub.isVerseMode = true;
  h.readerStub.isReadingMode = false;
  h.goto.mockClear();
  localStorage.clear();
  stackedTranslations.clear();
  target = document.createElement("div");
  document.body.appendChild(target);
});

afterEach(() => {
  if (instance) void unmount(instance);
  instance = null;
  target.remove();
  for (const el of document.querySelectorAll("[data-dialog-content], [data-dialog-overlay]")) {
    el.remove();
  }
});

function settle(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 40));
}

describe("TranslationButton badge", () => {
  it("shows the stacked count excluding the route translation", () => {
    stackedTranslations.setIds(["en.sahih", "ur.jalandhry", "ms.basmeih"]);
    instance = mount(TranslationButton, { target, props: { routeTranslationId: "en.sahih" } });
    const badge = target.querySelector("[data-translation-count]");
    expect(badge?.textContent?.trim()).toBe("2");
  });

  it("carries no reading-mode warning on the badge (reading picks its text in the header)", () => {
    stackedTranslations.setIds(["en.sahih", "ur.jalandhry"]);
    h.readerStub.isVerseMode = false;
    h.readerStub.isReadingMode = true;
    instance = mount(TranslationButton, { target, props: { routeTranslationId: "en.sahih" } });
    const badge = target.querySelector("[data-translation-count]");
    expect(badge?.getAttribute("title")).toBeNull();
  });

  it("opens the modal on click", async () => {
    instance = mount(TranslationButton, { target, props: { routeTranslationId: "en.sahih" } });
    const button = target.querySelector("button[aria-haspopup='dialog']") as HTMLButtonElement;
    expect(document.querySelector("input[type='search']")).toBeNull();
    button.dispatchEvent(new MouseEvent("click", { bubbles: true, composed: true }));
    await settle();
    expect(button.getAttribute("aria-expanded")).toBe("true");
  });
});
