import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$app/env", () => ({ browser: true, dev: false, building: false }));
vi.mock("$app/env/public", () => ({
  PUBLIC_API_BASE_URL: "/api",
  PUBLIC_FCM_VAPID_KEY: "",
  PUBLIC_QURAN_API_BASE: "",
  PUBLIC_ENV: "local",
}));

import { cardStats } from "#lib/home/card-stats.js";
import { decodeCards, EVENTS_CAP, type HomeCard } from "#lib/home/cards.svelte.js";

const STORAGE_KEY = "easyquran.home.cards";
const NOW = new Date(2026, 11, 24, 12).getTime();
const YESTERDAY = new Date(2026, 11, 23, 12).getTime();

function legacyRow(events: number[]) {
  return { id: "c1", kind: "zikr", text: "SubhanAllah", count: events.length, createdAt: "2026-12-01", events };
}

function reread(raw: string | null): HomeCard {
  const [card] = decodeCards(JSON.parse(raw ?? "null"));
  if (card === undefined) throw new Error("card must survive");
  return card;
}

async function storeWith(events: number[]) {
  window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ v: 1, cards: [legacyRow(events)] }));
  vi.resetModules();
  const { homeCards } = await import("#lib/home/cards.svelte.js");
  homeCards.hydrate();
  return homeCards;
}

describe("per-day card counts", () => {
  beforeEach(() => {
    window.localStorage.clear();
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("carries the old tap history over and keeps counting past the tap ring", async () => {
    const store = await storeWith([YESTERDAY, YESTERDAY, NOW]);
    for (let tap = 0; tap < EVENTS_CAP + 100; tap += 1) store.increment("c1");
    const card = reread(window.localStorage.getItem(STORAGE_KEY));
    const stats = cardStats(card, NOW);
    expect(card.events).toHaveLength(EVENTS_CAP);
    expect(stats.today).toBe(EVENTS_CAP + 101);
    expect(stats.last30).toBe(EVENTS_CAP + 103);
    expect(stats.currentStreak).toBe(2);
  });

  it("reads a backup made before per-day counts existed", () => {
    const card = reread(JSON.stringify({ v: 1, cards: [legacyRow([YESTERDAY, NOW, NOW])] }));
    expect(card.days).toBeUndefined();
    expect(cardStats(card, NOW)).toMatchObject({ today: 2, last30: 3, currentStreak: 2 });
  });

  it("keeps per-day counts through a backup round trip", () => {
    const days = { "2026-12-23": 900, "2026-12-24": 4 };
    const card = reread(JSON.stringify({ v: 1, cards: [{ ...legacyRow([NOW]), days }] }));
    expect(cardStats(reread(JSON.stringify({ v: 1, cards: [card] })), NOW).last30).toBe(904);
  });
});
