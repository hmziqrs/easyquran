import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$app/env", () => ({ browser: true, dev: false, building: false }));

const STORAGE_KEY = "easyquran.azkar.sunnah-counts";
const LATE = new Date(2026, 11, 24, 23, 59, 0).getTime();
const NEXT_DAY = new Date(2026, 11, 25, 8, 0, 0).getTime();

async function openPage() {
  vi.resetModules();
  const { sunnahCounts } = await import("#lib/azkar/sunnah-counts.svelte.js");
  const close = sunnahCounts.watch();
  return { counts: sunnahCounts, close };
}

describe("daily sunnah counts", () => {
  let close = (): void => undefined;

  beforeEach(() => {
    window.localStorage.clear();
    vi.useFakeTimers();
    vi.setSystemTime(LATE);
  });

  afterEach(() => {
    close();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it("survives a reload, adds to another tab's taps and stops at the target", async () => {
    const first = await openPage();
    first.counts.increment("a", 3);
    first.close();
    const second = await openPage();
    close = second.close;
    expect(second.counts.count("a")).toBe(1);
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ v: 1, day: "2026-12-24", counts: { a: 2 } }));
    second.counts.increment("a", 3);
    second.counts.increment("a", 3);
    second.counts.increment("b", 1);
    second.counts.increment("b", 1);
    expect([second.counts.count("a"), second.counts.count("b")]).toEqual([3, 1]);
  });

  it("resets at local midnight while the page stays open", async () => {
    const page = await openPage();
    close = page.close;
    page.counts.increment("a", 3);
    vi.advanceTimersByTime(61_000);
    expect(page.counts.count("a")).toBe(0);
  });

  it("resets when the page returns from the background on a later day", async () => {
    const page = await openPage();
    close = page.close;
    page.counts.increment("a", 3);
    vi.setSystemTime(NEXT_DAY);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(page.counts.count("a")).toBe(0);
  });

  it("keeps the visible count when the device refuses the write", async () => {
    const page = await openPage();
    close = page.close;
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    page.counts.increment("a", 3);
    page.counts.increment("a", 3);
    window.dispatchEvent(new Event("focus"));
    expect(page.counts.count("a")).toBe(2);
  });
});
