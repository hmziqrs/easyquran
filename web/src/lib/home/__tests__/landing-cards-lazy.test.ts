import { afterEach, describe, expect, it, vi } from "vitest";

vi.setConfig({ testTimeout: 15_000 });

vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "https://eq.test/api",
  PUBLIC_QURAN_API_BASE: undefined,
  PUBLIC_ENV: undefined,
  PUBLIC_FCM_VAPID_KEY: undefined,
}));

vi.mock("#lib/data/quran-data-client.js", () => ({
  peekQuranData: () => undefined,
  loadQuranData: () => new Promise(() => {}),
}));

const STRIP = "#lib/home/LandingCardsStrip.svelte";
const STORAGE_KEY = "easyquran.home.cards";
const CARD = { id: "c1", kind: "zikr", text: "Placeholder card", count: 0, createdAt: "2026-01-01T00:00:00.000Z" };
const STORED = JSON.stringify({ v: 1, cards: [CARD] });

let dispose: (() => void) | null = null;

async function mountHome() {
  vi.resetModules();
  const [svelte, component] = await Promise.all([import("svelte"), import("#lib/home/LandingCards.svelte")]);
  const target = document.createElement("div");
  document.body.appendChild(target);
  const instance = svelte.mount(component.default, { target });
  svelte.flushSync();
  dispose = () => {
    void svelte.unmount(instance);
  };
  return target;
}

const shows = (target: HTMLElement) =>
  vi.waitFor(() => expect(target.textContent).toContain(CARD.text), { timeout: 10_000 });

afterEach(() => {
  dispose?.();
  dispose = null;
  vi.doUnmock(STRIP);
  document.body.innerHTML = "";
  localStorage.clear();
});

describe("home cards load only for visitors who have them", () => {
  it("does not load the strip without stored cards", async () => {
    const requested = vi.fn();
    vi.doMock(STRIP, (importOriginal) => {
      requested();
      return importOriginal();
    });
    const target = await mountHome();
    await vi.dynamicImportSettled();
    expect(requested).not.toHaveBeenCalled();
    expect(target.textContent).not.toContain(CARD.text);
  });

  it("shows stored cards", async () => {
    localStorage.setItem(STORAGE_KEY, STORED);
    await shows(await mountHome());
  });

  it("shows cards first saved in another tab", async () => {
    const target = await mountHome();
    localStorage.setItem(STORAGE_KEY, STORED);
    window.dispatchEvent(new StorageEvent("storage", { key: STORAGE_KEY }));
    await shows(target);
  });

  it("still looks for cards after a save that storage refused", async () => {
    vi.resetModules();
    const presence = await import("#lib/home/cards-presence.js");
    expect(presence.mayHaveHomeCards()).toBe(false);
    presence.noteCardsSave(false);
    expect(presence.mayHaveHomeCards()).toBe(true);
    presence.noteCardsSave(true);
    expect(presence.mayHaveHomeCards()).toBe(false);
  });
});
