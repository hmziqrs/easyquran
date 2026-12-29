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
        id: "qul.r20.en-sahih-international",
        language: "English",
        languageCode: "en",
        direction: "ltr",
        name: "Saheeh International",
        translator: "Saheeh International",
      }),
      entry({
        id: "en.pickthall",
        language: "English",
        languageCode: "en",
        direction: "ltr",
        name: "Pickthall",
        translator: "Marmaduke Pickthall",
      }),
      entry({
        id: "qul.en.ahmed",
        language: "English",
        languageCode: "en",
        direction: "ltr",
        name: "Ahmed Ali",
        translator: "Ahmed Ali",
      }),
      entry({
        id: "en.wahiduddin",
        language: "English",
        languageCode: "en",
        direction: "ltr",
        name: "Wahiduddin Khan",
        translator: "Wahiduddin Khan",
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
        id: "qul.ur.bayan",
        language: "Urdu",
        languageCode: "ur",
        direction: "rtl",
        name: "Bayan-ul-Quran",
        translator: "Dr. Israr Ahmad",
      }),
      entry({
        id: "ber.mensur",
        language: "Amazigh",
        languageCode: "ber",
        direction: "ltr",
        name: "At Mensur",
        translator: "Ramdane At Mansour",
      }),
      entry({
        id: "qul.r236.zgh-ramdane",
        language: "Amazigh",
        languageCode: "zgh",
        direction: "ltr",
        name: "Ramdane At Mansour",
        translator: "Ramdane At Mansour",
      }),
      entry({
        id: "ms.basmeih",
        language: "Malay",
        languageCode: "ms",
        direction: "ltr",
        name: "Basmeih",
        translator: "Abdullah Muhammad Basmeih",
      }),
      entry({
        id: "quranenc.fr.hamidullah",
        language: "French",
        languageCode: "fr",
        direction: "ltr",
        name: "Hamidullah",
        translator: "Muhammad Hamidullah",
      }),
      entry({
        id: "tr.diyanet",
        language: "Turkish",
        languageCode: "tr",
        direction: "ltr",
        name: "Diyanet",
        translator: "Diyanet Isleri",
      }),
      entry({
        id: "id.indonesian",
        language: "Indonesian",
        languageCode: "id",
        direction: "ltr",
        name: "Kemenag",
        translator: "Kemenag",
      }),
      entry({
        id: "es.cortes",
        language: "Spanish",
        languageCode: "es",
        direction: "ltr",
        name: "Cortés",
        translator: "Hernán Cortés",
      }),
    ],
    nav: {
      url: new URL("https://example.test/al-fatihah"),
      params: {},
      state: {},
    },
    goto: vi.fn().mockResolvedValue(undefined),
    countries: [] as string[],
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
vi.mock("#lib/data/footnotes.js", () => ({
  hasFootnotes: (id: string) => id === "en.pickthall" || id === "ur.jalandhry",
}));
vi.mock("$app/navigation", () => ({ goto: h.goto }));
vi.mock("#lib/stores/reader.svelte.js", () => ({ reader: h.readerStub }));
vi.mock("#lib/paraglide/runtime.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("#lib/paraglide/runtime.js")>();
  return { ...actual, deLocalizeUrl: (url: URL | string) => new URL(url) };
});
vi.mock("#lib/components/translation/translation-region.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("#lib/components/translation/translation-region.js")>();
  return { ...actual, detectCountries: () => h.countries };
});
vi.mock("#lib/hotkeys.svelte.js", () => ({
  registerHotkey: () => ({ unregister: () => {} }),
}));
vi.mock("#lib/quran/catalogue.js", () => {
  const byId = new Map(h.catalogue.map((t) => [t.id, t]));
  const translationSourceOf = (id: string): string => {
    if (id.startsWith("qul.")) return "qul";
    if (id.startsWith("quranenc.")) return "quranenc";
    return "tanzil";
  };
  const flags = new Map([
    ["ar", { flag: "\u{1F1F8}\u{1F1E6}", country: "Saudi Arabia" }],
    ["en", { flag: "\u{1F1EC}\u{1F1E7}", country: "United Kingdom" }],
    ["ur", { flag: "\u{1F1F5}\u{1F1F0}", country: "Pakistan" }],
    ["ms", { flag: "\u{1F1F2}\u{1F1FE}", country: "Malaysia" }],
    ["fr", { flag: "\u{1F1EB}\u{1F1E7}", country: "France" }],
    ["tr", { flag: "\u{1F1F9}\u{1F1F7}", country: "Turkey" }],
    ["id", { flag: "\u{1F1EE}\u{1F1E9}", country: "Indonesia" }],
    ["es", { flag: "\u{1F1EA}\u{1F1F8}", country: "Spain" }],
  ]);
  const autonyms = new Map([
    ["ar", "العربية"],
    ["ur", "اردو"],
    ["fr", "Français"],
    ["tr", "Türkçe"],
    ["id", "Bahasa Indonesia"],
    ["es", "Español"],
  ]);
  return {
    TRANSLATION_CATALOGUE: h.catalogue,
    TRANSLATION_CATALOGUE_BY_ID: byId,
    translationSourceOf,
    flagFor: (code: string) => flags.get(code) ?? { flag: "\u{1F310}", country: "" },
    nativeNameFor: (code: string) => autonyms.get(code) ?? null,
  };
});

import { STACKED_MAX_EXTRAS } from "#lib/data/quran-types.js";
import { stackedTranslations } from "#lib/stores/stacked-translations.svelte.js";

import TranslationModal from "#lib/components/translation/TranslationModal.svelte";
import TranslationModalHost from "./TranslationModalHost.svelte";

const FILLER_IDS = ["en.pickthall", "ur.jalandhry", "ms.basmeih", "quranenc.fr.hamidullah", "tr.diyanet"];

let target: HTMLElement;
let instance: ReturnType<typeof mount> | null = null;

const TRANSLATION_RECENTS_KEY = "easyquran.translations.recent";

const originalScrollIntoView: ((arg?: boolean | ScrollIntoViewOptions) => void) | undefined =
  Element.prototype.scrollIntoView?.bind(Element.prototype);
let scrolledIntoView: Element[] = [];

beforeEach(() => {
  h.countries = [];
  h.readerStub.isVerseMode = true;
  h.readerStub.isReadingMode = false;
  h.nav.url = new URL("https://example.test/al-fatihah");
  h.goto.mockClear();
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: TRANSLATION_RECENTS_KEY }));
  stackedTranslations.clear();
  scrolledIntoView = [];
  Element.prototype.scrollIntoView = function scrollSpy(this: Element): void {
    scrolledIntoView.push(this);
  };
  target = document.createElement("div");
  document.body.appendChild(target);
});

afterEach(() => {
  if (instance) void unmount(instance);
  instance = null;
  target.remove();
  Element.prototype.scrollIntoView = originalScrollIntoView;
  for (const el of document.querySelectorAll("[data-dialog-content], [data-dialog-overlay]")) {
    el.remove();
  }
});

const railOptions = (): HTMLButtonElement[] => {
  return [...document.querySelectorAll("[data-language-option]")] as HTMLButtonElement[];
};
const railOption = (language: string): HTMLButtonElement | undefined =>
  railOptions().find((b) => b.getAttribute("data-language-option") === language);
const railNames = (): string[] => railOptions().map((b) => b.querySelector("[data-language-name]")?.textContent ?? "");
const rail = (): HTMLElement => {
  return document.querySelector("[data-language-rail]") as HTMLElement;
};
const pane = (): HTMLElement => {
  return document.querySelector("[data-language-pane]") as HTMLElement;
};
const checkboxes = (): HTMLInputElement[] => {
  return [...document.querySelectorAll('input[type="checkbox"]')] as HTMLInputElement[];
};
const switchLinks = (): HTMLAnchorElement[] => {
  return [...document.querySelectorAll("a[data-sveltekit-preload-data]")] as HTMLAnchorElement[];
};
const searchInput = (): HTMLInputElement => {
  return document.querySelector('input[type="search"]') as HTMLInputElement;
};
const paneRowIds = (): string[] =>
  [...pane().querySelectorAll("li[data-translation-row]")].map((li) => li.getAttribute("data-translation-row") ?? "");

async function selectEnglish(): Promise<void> {
  railOption("English")?.click();
  await settle();
}

function settle(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 40));
}

async function setSearch(query: string): Promise<void> {
  const input = searchInput();
  input.value = query;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  await settle();
}

async function open(): Promise<void> {
  instance = mount(TranslationModal, {
    target,
    props: { open: true },
  });
  await settle();
}

describe("TranslationModal — master-detail layout", () => {
  it("renders the rail as the suggested head, a divider, then the alphabetical tail", async () => {
    await open();
    expect(railNames()).toEqual([
      "English",
      "Arabic",
      "Amazigh",
      "Amazigh",
      "French",
      "Indonesian",
      "Malay",
      "Spanish",
      "Turkish",
      "Urdu",
    ]);
    const english = railOption("English");
    expect(english?.textContent).toContain("\u{1F1EC}\u{1F1E7}");
    expect(english?.textContent).toContain("5");
    expect(english?.className).toContain("h-11");
    expect(english?.className).toContain("md:h-9");
    expect(english?.className).toContain("flex-none");
    const dividers = [...document.querySelectorAll("[data-language-rail] [data-rail-divider]")];
    expect(dividers).toHaveLength(1);
    expect(dividers[0]?.previousElementSibling?.getAttribute("data-language-option")).toBe("Arabic");
    expect(dividers[0]?.nextElementSibling?.getAttribute("data-language-option")).toBe("Amazigh");
  });

  it("keeps same-named languages distinct: two Amazigh tabs, each opening its own pane", async () => {
    await open();
    const amazighTabs = railOptions().filter((b) => b.querySelector("[data-language-name]")?.textContent === "Amazigh");
    expect(amazighTabs).toHaveLength(2);
    amazighTabs[1]?.click();
    await settle();
    expect(paneRowIds()).toEqual(["qul.r236.zgh-ramdane"]);
    amazighTabs[0]?.click();
    await settle();
    expect(paneRowIds()).toEqual(["ber.mensur"]);
  });

  it("ranks the preferred language, English, other browser languages, the country's, then Arabic", async () => {
    const originalLanguages = navigator.languages;
    Object.defineProperty(navigator, "languages", {
      value: ["tr", "ur-PK", "zz-XX"],
      configurable: true,
    });
    h.countries = ["MY"];
    try {
      await open();
      expect(railNames()).toEqual([
        "Turkish",
        "English",
        "Urdu",
        "Malay",
        "Arabic",
        "Amazigh",
        "Amazigh",
        "French",
        "Indonesian",
        "Spanish",
      ]);
      expect(paneRowIds()).toEqual(["tr.diyanet"]);
    } finally {
      Object.defineProperty(navigator, "languages", {
        value: originalLanguages,
        configurable: true,
      });
    }
  });

  it("shows the native autonym as a muted secondary under rail language names", async () => {
    await open();
    const urdu = railOption("Urdu");
    const autonym = urdu?.querySelector("[data-language-autonym]");
    expect(autonym?.textContent).toBe("\u0627\u0631\u062F\u0648");
    expect(autonym?.getAttribute("dir")).toBe("auto");
    expect(railOption("English")?.querySelector("[data-language-autonym]")).toBeNull();
    expect(railOption("Arabic")?.querySelector("[data-language-autonym]")?.textContent).toBe(
      "\u0627\u0644\u0639\u0631\u0628\u064A\u0629",
    );
  });

  it("opens on the reader's browser language, falling back to English", async () => {
    await open();
    const active = railOptions().find((b) => b.getAttribute("aria-current") === "true");
    expect(active?.getAttribute("data-language-option")).toBe("English");
    expect(paneRowIds()).toEqual(["qul.en.ahmed", "en.pickthall", "en.sahih", "en.wahiduddin"]);
  });

  it("opens on the first selected translation's language and dots languages in use", async () => {
    stackedTranslations.setIds(["ur.jalandhry"]);
    await open();
    expect(paneRowIds()).toEqual(["qul.ur.bayan", "ur.jalandhry"]);
    expect(railOption("Urdu")?.querySelector("[data-language-in-use]")).not.toBeNull();
    expect(railOption("English")?.querySelector("[data-language-in-use]")).toBeNull();
  });

  it("scrolls the selected rail row into view (open auto-select and keyboard moves)", async () => {
    const onPick = vi.fn();
    instance = mount(TranslationModal, {
      target,
      props: {
        open: true,
        readPick: { current: "qul.ur.bayan", quick: [], onPick },
      },
    });
    await settle();
    const scrolledOnOpen = scrolledIntoView.map((el) => el.getAttribute("data-language-option"));
    expect(scrolledOnOpen).toContain("Urdu");

    const english = railOption("English");
    english?.focus();
    english?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await settle();
    const scrolledOnKey = scrolledIntoView.map((el) => el.getAttribute("data-language-option"));
    expect(scrolledOnKey).toContain("Arabic");
  });

  it("selecting a rail language swaps the pane rows", async () => {
    await open();
    railOption("Turkish")?.click();
    await settle();
    expect(paneRowIds()).toEqual(["tr.diyanet"]);
  });

  it("moves keyboard focus through the rail with arrow keys", async () => {
    await open();
    const english = railOption("English");
    english?.focus();
    expect(document.activeElement).toBe(english);
    english?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await settle();
    const arabic = railOption("Arabic");
    expect(document.activeElement).toBe(arabic);
    expect(arabic?.getAttribute("aria-current")).toBe("true");
    arabic?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    await settle();
    expect(document.activeElement).toBe(english);
    expect(english?.getAttribute("aria-current")).toBe("true");
  });

  it("gives every non-picking row a toggleable checkbox and no Primary text anywhere", async () => {
    await open();
    await selectEnglish();
    expect(checkboxes()).toHaveLength(4);
    const sahih = pane().querySelector('li[data-translation-row="en.sahih"]');
    expect(sahih?.querySelector('input[type="checkbox"]')).toBeTruthy();
    expect(document.body.textContent).not.toContain("Primary");
  });

  it("keeps the whole-wrapper search focus ring and offers a clear button", async () => {
    await open();
    const input = searchInput();
    const wrapper = input.closest("div");
    expect(wrapper?.className).toContain("focus-within:border-border-strong");
    expect(input.className).not.toContain("focus-visible:outline-2");
    expect(document.querySelector('button[aria-label="Clear search"]')).toBeNull();
    await setSearch("urdu");
    const clear = document.querySelector<HTMLButtonElement>('button[aria-label="Clear search"]');
    expect(clear).toBeTruthy();
    clear?.click();
    await settle();
    expect(searchInput().value).toBe("");
    expect(railOptions()).toHaveLength(10);
  });

  it.each([
    ["urdu", "Urdu", 2, 2],
    ["englsh", "English", 4, 5],
    ["israr", "Urdu", 1, 1],
    ["khan", "English", 1, 1],
    ["turkey", "Turkish", 1, 1],
    ["cortes", "Spanish", 1, 1],
  ])("fuzzy search %s finds %i grouped row(s) from %i match(es)", async (query, _language, rowCount, matchCount) => {
    await open();
    await setSearch(query);
    const rows = document.querySelectorAll("li[data-translation-row]");
    expect(rows).toHaveLength(rowCount);
    expect(rows[0]?.querySelector("[data-row-language]")?.textContent).toBeTruthy();
    expect(railOptions().length).toBeLessThanOrEqual(rowCount);
    expect(document.querySelector("[data-results-count]")?.textContent).toContain(`${matchCount} translation`);
  });

  it("reports no matches for an unmatched query and restores on clear", async () => {
    await open();
    await setSearch("zzz-no-match");
    expect(document.querySelector("li[data-translation-row]")).toBeNull();
    expect(railOptions()).toHaveLength(0);
    expect(document.querySelector('[role="status"]')?.textContent).toContain("No translations");
    await setSearch("");
    expect(railOptions()).toHaveLength(10);
    expect(paneRowIds().length).toBeGreaterThan(0);
  });

  it("searches by native-script autonym (stress S2: اردو and mixed-script urdu اردو)", async () => {
    await open();
    await setSearch("\u0627\u0631\u062F\u0648");
    expect(paneRowIds()).toEqual(["qul.ur.bayan", "ur.jalandhry"]);
    expect(railOptions()).toHaveLength(1);
    await setSearch("urdu \u0627\u0631\u062F\u0648");
    expect(paneRowIds()).toEqual(["qul.ur.bayan", "ur.jalandhry"]);
  });

  it("toggles a stacked extra and syncs the ?more= url param", async () => {
    await open();
    railOptions()
      .find((b) => b.getAttribute("data-language-option") === "Urdu")
      ?.click();
    await settle();
    const box = checkboxes().find((c) => c.getAttribute("aria-label") === "Maulana Jalal ad-Din");
    expect(box).toBeTruthy();
    box?.click();
    expect([...stackedTranslations.ids]).toEqual(["ur.jalandhry"]);
    expect(h.goto).toHaveBeenCalledTimes(1);
    const url = h.goto.mock.calls[0]?.[0] as URL;
    expect(url.searchParams.get("more")).toBe("ur.jalandhry");
  });

  it("navigates to another translation preserving position and closes the modal", async () => {
    h.nav.url = new URL("https://example.test/t/en/sahih/juz/30");
    await open();
    await selectEnglish();
    const link = switchLinks().find((a) => a.getAttribute("aria-label")?.includes("Pickthall"));
    expect(link?.getAttribute("href")).toContain("/t/en/pickthall/juz/30");
    link?.click();
    await settle();
    expect(document.querySelector("input[type='search']")).toBeNull();
  });

  it("closing also holds for the current route's own row link (same URL)", async () => {
    h.nav.url = new URL("https://example.test/t/en/sahih/juz/30");
    await open();
    await selectEnglish();
    const link = switchLinks().find((a) => a.getAttribute("aria-label")?.includes("Saheeh"));
    expect(link?.getAttribute("href")).toContain("/t/en/sahih/juz/30");
    link?.click();
    await settle();
    expect(document.querySelector("input[type='search']")).toBeNull();
  });

  it("checks a row when its name is tapped and keeps the modal open", async () => {
    await open();
    await selectEnglish();
    const row = pane().querySelector('li[data-translation-row="en.pickthall"]');
    const label = row?.querySelector("label[data-row-target]");
    expect(label?.querySelector("a")).toBeNull();
    const name = label?.querySelector("span.truncate") as HTMLElement | null;
    expect(name?.textContent?.trim()).toBe("Pickthall");
    name?.click();
    await settle();
    expect([...stackedTranslations.ids]).toEqual(["en.pickthall"]);
    expect(document.querySelector("input[type='search']")).not.toBeNull();
  });

  it("disables unselected rows once the stack is full", async () => {
    const filler = Array.from({ length: STACKED_MAX_EXTRAS - FILLER_IDS.length }, (_, i) => `filler.${i}`);
    stackedTranslations.setIds([...FILLER_IDS, ...filler]);
    await open();
    railOptions()
      .find((b) => b.getAttribute("data-language-option") === "Indonesian")
      ?.click();
    await settle();
    const extra = checkboxes().find((c) => c.getAttribute("aria-label") === "Kemenag");
    expect(extra?.disabled).toBe(true);
    expect(document.querySelector("[data-cap-note]")?.textContent).toContain("Remove one to add another");
  });

  it("carries the quiet cap note and Done button in the footer; Done closes", async () => {
    await open();
    expect(document.querySelector("[data-cap-note]")?.textContent).toContain("Up to 15 translations");
    const done = document.querySelector<HTMLButtonElement>("button[data-done]");
    expect(done?.textContent?.trim()).toBe("Done");
    done?.click();
    await settle();
    expect(document.querySelector("input[type='search']")).toBeNull();
  });
});

describe("TranslationModal — live reader position (stress S1)", () => {
  afterEach(() => {
    window.history.replaceState({}, "", "/");
  });

  it("derives the switch href from the live url over a stale page-store url", async () => {
    h.nav.url = new URL("https://example.test/al-fatihah");
    window.history.replaceState({}, "", "/al-baqarah");
    await open();
    await selectEnglish();
    const link = switchLinks().find((a) => a.getAttribute("aria-label")?.includes("Pickthall"));
    expect(link?.getAttribute("href")).toContain("/al-baqarah/t/en/pickthall");
  });

  it("keeps deriving from the page-store url when the live url is not a reader route", async () => {
    h.nav.url = new URL("https://example.test/juz/2");
    await open();
    await selectEnglish();
    const link = switchLinks().find((a) => a.getAttribute("aria-label")?.includes("Pickthall"));
    expect(link?.getAttribute("href")).toContain("/t/en/pickthall/juz/2");
  });

  it("re-derives the live position on every reopen, not just the first", async () => {
    h.nav.url = new URL("https://example.test/al-fatihah");
    window.history.replaceState({}, "", "/al-baqarah");
    let setOpen: (open: boolean) => void = () => {};
    instance = mount(TranslationModalHost, {
      target,
      props: {
        expose: (setter: (open: boolean) => void) => {
          setOpen = setter;
        },
      },
    });
    await settle();
    const pickthallHref = async (): Promise<string | null | undefined> => {
      await selectEnglish();
      return switchLinks()
        .find((a) => a.getAttribute("aria-label")?.includes("Pickthall"))
        ?.getAttribute("href");
    };
    expect(await pickthallHref()).toContain("/al-baqarah/t/en/pickthall");
    setOpen(false);
    await settle();
    window.history.replaceState({}, "", "/ar-rum");
    setOpen(true);
    await settle();
    expect(await pickthallHref()).toContain("/ar-rum/t/en/pickthall");
  });
});

describe("TranslationModal — selected chips", () => {
  it("pins chips in stacked-store order with reorder arrows + remove on every chip", async () => {
    stackedTranslations.setIds(["ur.jalandhry", "ms.basmeih"]);
    await open();
    const chips = [...document.querySelectorAll("[data-selected-chips] [data-chip]")];
    expect(chips.map((c) => c.getAttribute("data-chip"))).toEqual(["ur.jalandhry", "ms.basmeih"]);
    for (const chip of chips) {
      expect(chip.querySelector('button[aria-label="Move up"]')).toBeTruthy();
      expect(chip.querySelector('button[aria-label="Move down"]')).toBeTruthy();
      expect(chip.querySelector('button[aria-label="Remove"]')).toBeTruthy();
    }
    const meta = document.querySelector("[data-selected-chips]");
    expect(meta?.textContent).toContain(`2/${STACKED_MAX_EXTRAS}`);
    expect(meta?.textContent).toContain("Clear all");
  });

  it("reorders, removes, and clears extras from the chips row, syncing ?more=", async () => {
    stackedTranslations.setIds(["ur.jalandhry", "ms.basmeih"]);
    await open();
    const chip = document.querySelector('[data-chip="ms.basmeih"]');
    chip?.querySelector('button[aria-label="Move up"]')?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect([...stackedTranslations.ids]).toEqual(["ms.basmeih", "ur.jalandhry"]);
    document
      .querySelector('[data-chip="ur.jalandhry"] button[aria-label="Remove"]')
      ?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect([...stackedTranslations.ids]).toEqual(["ms.basmeih"]);
    const clearAll = [...document.querySelectorAll("[data-selected-chips] button")].find(
      (b) => b.textContent?.trim() === "Clear all",
    );
    clearAll?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect([...stackedTranslations.ids]).toEqual([]);
    const lastUrl = h.goto.mock.calls.at(-1)?.[0] as URL;
    expect(lastUrl.searchParams.get("more")).toBeNull();
  });

  it("updates the chips row live when toggling a pane row", async () => {
    await open();
    expect(document.querySelector("[data-selected-chips]")).toBeNull();
    railOptions()
      .find((b) => b.getAttribute("data-language-option") === "Urdu")
      ?.click();
    await settle();
    const box = checkboxes().find((c) => c.getAttribute("aria-label") === "Maulana Jalal ad-Din");
    box?.click();
    await settle();
    expect(document.querySelector("[data-selected-chips]")?.textContent).toContain("Jalandhry");
    box?.click();
    await settle();
    expect(document.querySelector("[data-selected-chips]")).toBeNull();
  });
});

describe("TranslationModal — touch & tap targets (stress S8-S14)", () => {
  it("makes the whole row the toggle target via a label cover over checkbox+name+author", async () => {
    await open();
    await selectEnglish();
    const row = pane().querySelector('li[data-translation-row="en.pickthall"]');
    const label = row?.querySelector("label[data-row-target]") as HTMLLabelElement | null;
    const box = row?.querySelector('input[type="checkbox"]');
    expect(label).toBeTruthy();
    expect(label?.getAttribute("for")).toBe(box?.id);
    expect(box?.id).toBe("tmodal-rail-en.pickthall");
    expect(label?.className).toContain("min-h-11");
    expect(label?.className).toContain("touch-manipulation");
    const link = row?.querySelector("a[data-switch]");
    expect(link?.closest("label")).toBeNull();
    expect(link?.className).toContain("self-stretch");
    label?.click();
    await settle();
    expect([...stackedTranslations.ids]).toEqual(["en.pickthall"]);
    const routeRow = pane().querySelector('li[data-translation-row="en.sahih"]');
    expect(routeRow?.querySelector("label[data-row-target]")).toBeTruthy();
    expect(routeRow?.querySelector("div[data-row-cover]")).toBeNull();
  });

  it("contains overscroll in the scroll containers and pads the dialog for safe areas", async () => {
    await open();
    expect(rail().className).toContain("overscroll-contain");
    expect(pane().className).toContain("overscroll-contain");
    const content = document.querySelector("[data-dialog-content]");
    expect(content?.className).toContain("env(safe-area-inset-left)");
    expect(content?.className).toContain("env(safe-area-inset-right)");
  });
});

describe("TranslationModal — reading mode", () => {
  it("leaves the selection free in reading mode: boxes enabled, chips shown, no notice", async () => {
    h.readerStub.isVerseMode = false;
    h.readerStub.isReadingMode = true;
    stackedTranslations.setIds(["ur.jalandhry"]);
    await open();
    expect(checkboxes().length).toBeGreaterThan(0);
    for (const box of checkboxes()) {
      expect(box.disabled).toBe(false);
    }
    expect(pane().textContent).not.toContain("Only one translation is shown in reading mode");
    expect(document.querySelector("[data-selected-chips]")).not.toBeNull();
    expect(switchLinks().length).toBeGreaterThan(0);
  });
});

describe("TranslationModal — Reading's picker", () => {
  it("shows recent picks, marks the flowing one, and picks with one tap instead of checkboxes", async () => {
    stackedTranslations.setIds(["en.sahih"]);
    const onPick = vi.fn();
    instance = mount(TranslationModal, {
      target,
      props: {
        open: true,
        readPick: { current: "ur.jalandhry", quick: ["ur.jalandhry", "en.sahih"], onPick },
      },
    });
    await settle();
    const quick = [...document.querySelectorAll<HTMLButtonElement>("[data-quick-pick]")];
    expect(quick.map((b) => b.dataset.quickPick)).toEqual(["ur.jalandhry", "en.sahih"]);
    expect(quick[0]?.getAttribute("aria-pressed")).toBe("true");
    expect(document.querySelector("[data-selected-chips]")).toBeNull();
    expect(checkboxes()).toHaveLength(0);
    const row = document.querySelector<HTMLButtonElement>("[data-row-pick]");
    expect(row).not.toBeNull();
    row?.click();
    expect(onPick).toHaveBeenCalledWith(row?.dataset.rowPick);
  });
});

describe("TranslationModal — mobile collapse", () => {
  it("hides the rail once a language is tapped and returns via Back", async () => {
    await open();
    expect(rail().className).not.toContain("hidden");
    railOptions()
      .find((b) => b.getAttribute("data-language-option") === "Urdu")
      ?.click();
    await settle();
    expect(rail().className).toContain("hidden");
    expect(pane().className).toContain("flex");
    const back = document.querySelector('button[aria-label="Back"]');
    expect(back).toBeTruthy();
    back?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await settle();
    expect(rail().className).not.toContain("hidden");
  });

  it("shows the pane over the rail while searching on small screens", async () => {
    await open();
    await setSearch("urdu");
    expect(rail().className).toContain("hidden");
    expect(pane().className).toContain("flex");
  });
});

describe("TranslationModal — selected list on phones", () => {
  it("stacks selected translations on their own rows so the controls cannot crush them", async () => {
    stackedTranslations.setIds(["ur.jalandhry", "en.pickthall"]);
    await open();
    const list = document.querySelector("[data-selected-list]");
    expect(list?.className).toContain("w-full");
    expect(list?.className).toContain("flex-col");
    expect(document.querySelector("[data-stack-toggle]")?.className).toContain("flex-wrap");
  });
});

describe("TranslationModal — with notes filter", () => {
  it("lists only translations with notes, alongside search, and drops empty languages", async () => {
    await open();
    document.querySelector<HTMLButtonElement>("[data-notes-filter]")?.click();
    await settle();
    expect(railNames()).toEqual(["English", "Urdu"]);
    await selectEnglish();
    expect(paneRowIds()).toEqual(["en.pickthall"]);
    expect(pane().querySelector("[data-row-notes]")).not.toBeNull();
    await setSearch("saheeh");
    expect(paneRowIds()).toEqual([]);
  });
});

describe("TranslationModal — recently used translations (MRU)", () => {
  function setRecents(ids: string[]): void {
    window.localStorage.setItem(
      TRANSLATION_RECENTS_KEY,
      JSON.stringify({
        v: 1,
        entries: ids.map((id, i) => ({ id, lastUsedAt: i + 1, useCount: 1 })),
      }),
    );
    window.dispatchEvent(new StorageEvent("storage", { key: TRANSLATION_RECENTS_KEY }));
  }
  function clearRecents(): void {
    window.localStorage.removeItem(TRANSLATION_RECENTS_KEY);
    window.dispatchEvent(new StorageEvent("storage", { key: TRANSLATION_RECENTS_KEY }));
  }
  const readRecents = (): { entries: { id: string; useCount: number }[] } | null =>
    JSON.parse(window.localStorage.getItem(TRANSLATION_RECENTS_KEY) ?? "null") as {
      entries: { id: string; useCount: number }[];
    } | null;
  const taggedRowIds = (): string[] =>
    paneRowIds().filter((id) => pane().querySelector(`li[data-translation-row="${id}"] [data-row-recent]`) !== null);

  it("is untouched-order until a use exists, then sorts recent rows first and tags them", async () => {
    clearRecents();
    await open();
    await selectEnglish();
    expect(taggedRowIds()).toEqual([]);
    expect(paneRowIds()).toEqual(["qul.en.ahmed", "en.pickthall", "en.sahih", "en.wahiduddin"]);
    setRecents(["ur.jalandhry", "en.wahiduddin", "en.pickthall"]);
    await settle();
    expect(paneRowIds()).toEqual(["en.wahiduddin", "en.pickthall", "qul.en.ahmed", "en.sahih"]);
    expect(taggedRowIds()).toEqual(["en.wahiduddin", "en.pickthall"]);
  });

  it("stacking records a use and tags the row at once; unstacking records nothing", async () => {
    clearRecents();
    await open();
    await selectEnglish();
    expect(taggedRowIds()).toEqual([]);
    const cover = pane().querySelector<HTMLElement>('li[data-translation-row="en.pickthall"] label[data-row-target]');
    cover?.click();
    await settle();
    expect(readRecents()?.entries).toEqual([{ id: "en.pickthall", lastUsedAt: expect.any(Number), useCount: 1 }]);
    expect(taggedRowIds()).toEqual(["en.pickthall"]);
    cover?.click();
    await settle();
    expect([...stackedTranslations.ids]).toEqual([]);
    expect(readRecents()?.entries).toHaveLength(1);
  });

  it("Reading's picker records a one-tap pick (row or quick chip) as a use", async () => {
    clearRecents();
    const onPick = vi.fn();
    instance = mount(TranslationModal, {
      target,
      props: {
        open: true,
        readPick: { current: "ur.jalandhry", quick: ["ur.jalandhry"], onPick },
      },
    });
    await settle();
    const row = document.querySelector<HTMLButtonElement>("[data-row-pick]");
    expect(row).not.toBeNull();
    row?.click();
    expect(onPick).toHaveBeenCalledWith(row?.dataset.rowPick);
    expect(readRecents()?.entries[0]?.id).toBe(row?.dataset.rowPick);
  });

  it("offers tafsir only under the Commentary section — never in the list, search, or a reading pick (TRX-01)", async () => {
    await open();
    railOption("Arabic")?.click();
    await settle();
    const plainRows = [...pane().querySelectorAll("li[data-translation-row]")].filter(
      (li) => li.closest("[data-commentary-group]") === null,
    );
    expect(plainRows).toHaveLength(0);
    const section = document.querySelector("[data-commentary-group]");
    expect(section).not.toBeNull();
    expect(section?.querySelector('li[data-translation-row="ar.muyassar"]')).not.toBeNull();
    expect(section?.querySelectorAll("a[data-sveltekit-preload-data]").length ?? 0).toBe(0);
    await setSearch("muyassar");
    expect(paneRowIds()).toEqual([]);
    expect(document.querySelector("[data-results-count]")?.textContent?.trim()).toBe("0 translations");
    await setSearch("");
    if (instance) void unmount(instance);
    instance = mount(TranslationModal, {
      target,
      props: { open: true, readPick: { current: "en.sahih", quick: [], onPick: vi.fn() } },
    });
    await settle();
    railOption("Arabic")?.click();
    await settle();
    expect(document.querySelector("[data-commentary-group]")).toBeNull();
  });
});

describe("TranslationModal — one author, multiple sources (Feature 8)", () => {
  function setRecents(ids: string[]): void {
    window.localStorage.setItem(
      TRANSLATION_RECENTS_KEY,
      JSON.stringify({
        v: 1,
        entries: ids.map((id, i) => ({ id, lastUsedAt: i + 1, useCount: 1 })),
      }),
    );
    window.dispatchEvent(new StorageEvent("storage", { key: TRANSLATION_RECENTS_KEY }));
  }
  function clearRecents(): void {
    window.localStorage.removeItem(TRANSLATION_RECENTS_KEY);
    window.dispatchEvent(new StorageEvent("storage", { key: TRANSLATION_RECENTS_KEY }));
  }
  const mainRowIds = (): string[] =>
    [...pane().querySelectorAll("li[data-translation-row]")]
      .filter((li) => li.closest("[data-commentary-group]") === null)
      .map((li) => li.getAttribute("data-translation-row") ?? "");
  const sourcesToggle = (): HTMLButtonElement | null => pane().querySelector("[data-sources-toggle]");
  const variantRow = (): Element | null =>
    pane().querySelector('li[data-translation-row="qul.r20.en-sahih-international"]');

  it("collapses a multi-source author onto one row with a sources disclosure", async () => {
    clearRecents();
    await open();
    await selectEnglish();
    expect(mainRowIds()).toEqual(["qul.en.ahmed", "en.pickthall", "en.sahih", "en.wahiduddin"]);
    const toggle = sourcesToggle();
    expect(toggle?.getAttribute("aria-expanded")).toBe("false");
    expect(toggle?.textContent).toContain("2 translations");
    expect(variantRow()).toBeNull();
    toggle?.click();
    await settle();
    expect(sourcesToggle()?.getAttribute("aria-expanded")).toBe("true");
    expect(variantRow()?.querySelector("[data-row-size]")?.textContent).toBe("2 KB");
    expect(variantRow()?.querySelector("[data-row-source]")?.textContent?.trim()).toBe("QUL");
    expect(variantRow()?.className).toContain("ms-6");
    expect(variantRow()?.querySelector("[data-author-line]")).toBeNull();
  });

  it("resolves the collapsed row to the selected variant, checked", async () => {
    clearRecents();
    stackedTranslations.setIds(["qul.r20.en-sahih-international"]);
    await open();
    await selectEnglish();
    expect(mainRowIds()).toContain("qul.r20.en-sahih-international");
    expect(mainRowIds()).not.toContain("en.sahih");
    const box = pane().querySelector<HTMLInputElement>(
      'li[data-translation-row="qul.r20.en-sahih-international"] input[type="checkbox"]',
    );
    expect(box?.checked).toBe(true);
  });

  it("recents rank the author, not the variant", async () => {
    setRecents(["qul.r20.en-sahih-international", "en.sahih", "en.wahiduddin"]);
    await open();
    await selectEnglish();
    expect(mainRowIds()).toEqual(["qul.r20.en-sahih-international", "en.wahiduddin", "qul.en.ahmed", "en.pickthall"]);
  });

  it("groups search results by author too", async () => {
    clearRecents();
    await open();
    await setSearch("saheeh");
    expect(paneRowIds()).toEqual(["en.sahih"]);
    expect(document.querySelector("[data-results-count]")?.textContent?.trim()).toBe("2 translations");
  });
});
