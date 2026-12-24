import { browser } from "$app/env";

import { dayKeyOf } from "#lib/home/card-stats.js";
import { asNumberRecord, type NumberRecord } from "#lib/storage/decoders.js";
import { asObject, onStorageKey, readJSON, tryWriteJSON } from "#lib/storage/index.js";

const STORAGE_KEY = "easyquran.azkar.sunnah-counts";
const SCHEMA_VERSION = 1;
export const SUNNAH_COUNT_MAX = 100_000;

interface DayTally {
  readonly day: string;
  readonly counts: NumberRecord;
}

function freshTally(day: string): DayTally {
  return { day, counts: {} };
}

function decodeTally(raw: unknown, today: string): DayTally {
  const stored = asObject(raw);
  if (stored?.v !== SCHEMA_VERSION || stored.day !== today) return freshTally(today);
  return { day: today, counts: asNumberRecord(stored.counts, 0, SUNNAH_COUNT_MAX) };
}

function msUntilTomorrow(nowMs: number): number {
  const now = new Date(nowMs);
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1).getTime() - nowMs;
}

class SunnahCountsStore {
  #tally = $state.raw<DayTally>(freshTally(""));
  #unsaved = false;

  count(id: string): number {
    return this.#tally.counts[id] ?? 0;
  }

  increment(id: string, limit: number): void {
    this.#commit((counts) => ({ ...counts, [id]: Math.min(limit, (counts[id] ?? 0) + 1) }));
  }

  reset(id: string): void {
    this.#commit((counts) => ({ ...counts, [id]: 0 }));
  }

  watch(): () => void {
    if (!browser) return () => {};
    let timer: ReturnType<typeof setTimeout> | undefined;
    const sync = (): void => {
      this.#tally = this.#latest();
      clearTimeout(timer);
      timer = setTimeout(sync, msUntilTomorrow(Date.now()));
    };
    const stopStorage = onStorageKey(STORAGE_KEY, sync);
    document.addEventListener("visibilitychange", sync);
    window.addEventListener("focus", sync);
    window.addEventListener("pageshow", sync);
    sync();
    return () => {
      clearTimeout(timer);
      stopStorage();
      document.removeEventListener("visibilitychange", sync);
      window.removeEventListener("focus", sync);
      window.removeEventListener("pageshow", sync);
    };
  }

  #latest(): DayTally {
    const today = dayKeyOf(Date.now());
    const held = this.#tally.day === today ? this.#tally : freshTally(today);
    if (this.#unsaved) return held;
    const stored = readJSON(STORAGE_KEY);
    return stored === undefined ? held : decodeTally(stored, today);
  }

  #commit(change: (counts: NumberRecord) => NumberRecord): void {
    const { day, counts } = this.#latest();
    this.#tally = { day, counts: change(counts) };
    this.#unsaved = !tryWriteJSON(STORAGE_KEY, { v: SCHEMA_VERSION, ...this.#tally });
  }
}

export const sunnahCounts = new SunnahCountsStore();
