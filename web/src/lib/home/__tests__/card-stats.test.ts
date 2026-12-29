import { describe, expect, it } from "vitest";

import { cardStats, dayKeyOf } from "#lib/home/card-stats.js";

function at(year: number, month: number, day: number, hours = 12, minutes = 0): number {
  return new Date(year, month - 1, day, hours, minutes, 0, 0).getTime();
}

const NOW = at(2026, 10, 13, 18, 0);

describe("dayKeyOf — device-local calendar day", () => {
  it("formats local year/month/day zero-padded", () => {
    expect(dayKeyOf(NOW)).toBe("2026-10-13");
    expect(dayKeyOf(at(2026, 1, 5))).toBe("2026-01-05");
  });

  it("follows the local day boundary, not UTC", () => {
    expect(dayKeyOf(at(2026, 10, 13, 23, 30))).toBe("2026-10-13");
    expect(dayKeyOf(at(2026, 10, 14, 0, 30))).toBe("2026-10-14");
  });
});

describe("cardStats — empty and legacy cards", () => {
  it("returns an all-zero strip for a card without events", () => {
    const stats = cardStats({ count: 0, events: undefined }, NOW);
    expect(stats.total).toBe(0);
    expect(stats.today).toBe(0);
    expect(stats.last7).toBe(0);
    expect(stats.last30).toBe(0);
    expect(stats.currentStreak).toBe(0);
    expect(stats.bestStreak).toBe(0);
    expect(stats.lastRecitedAt).toBeNull();
    expect(stats.activity30).toHaveLength(30);
    expect(stats.activity30.every((day) => day.count === 0)).toBe(true);
  });

  it("keeps count as the total for legacy cards written before the ring", () => {
    const stats = cardStats({ count: 42, events: undefined }, NOW);
    expect(stats.total).toBe(42);
    expect(stats.today).toBe(0);
    expect(stats.lastRecitedAt).toBeNull();
  });

  it("spans the strip 30 local days ending today, oldest first", () => {
    const stats = cardStats({ count: 0, events: undefined }, NOW);
    expect(stats.activity30[0]?.day).toBe("2026-09-14");
    expect(stats.activity30[29]?.day).toBe("2026-10-13");
  });
});

describe("cardStats — calendar-day windows", () => {
  it("counts events inside the local-day windows ending today", () => {
    const events = [
      at(2026, 10, 13, 9, 0),
      at(2026, 10, 12, 22, 0),
      at(2026, 10, 6, 8, 0),
      at(2026, 9, 13, 10, 0),
      at(2026, 9, 12, 10, 0),
    ];
    const stats = cardStats({ count: events.length, events }, NOW);
    expect(stats.today).toBe(1);
    expect(stats.last7).toBe(2);
    expect(stats.last30).toBe(3);
  });

  it("buckets multiple same-day events onto one strip day", () => {
    const events = [at(2026, 10, 12, 6, 0), at(2026, 10, 12, 13, 0), at(2026, 10, 12, 21, 0)];
    const stats = cardStats({ count: 3, events }, NOW);
    expect(stats.last7).toBe(3);
    const stripDay = stats.activity30.find((day) => day.day === "2026-10-12");
    expect(stripDay?.count).toBe(3);
  });

  it("splits events 23h apart across midnight into two days", () => {
    const events = [at(2026, 10, 12, 23, 30), at(2026, 10, 13, 0, 30)];
    const stats = cardStats({ count: 2, events }, NOW);
    expect(stats.today).toBe(1);
    expect(stats.last7).toBe(2);
  });
});

describe("cardStats — streaks", () => {
  it("counts the current streak only over consecutive days up to today", () => {
    const events = [at(2026, 10, 8), at(2026, 10, 9), at(2026, 10, 10), at(2026, 10, 13)];
    const stats = cardStats({ count: events.length, events }, NOW);
    expect(stats.currentStreak).toBe(1);
    expect(stats.bestStreak).toBe(3);
  });

  it("grants the grace day: yesterday keeps a streak alive, two days ago does not", () => {
    const alive = cardStats({ count: 3, events: [at(2026, 10, 10), at(2026, 10, 11), at(2026, 10, 12)] }, NOW);
    expect(alive.currentStreak).toBe(3);
    const dead = cardStats({ count: 1, events: [at(2026, 10, 11)] }, NOW);
    expect(dead.currentStreak).toBe(0);
    expect(dead.bestStreak).toBe(1);
  });

  it("walks streaks across month boundaries via day-string compare", () => {
    const events = [at(2026, 1, 30), at(2026, 1, 31), at(2026, 2, 1)];
    const stats = cardStats({ count: 3, events }, at(2026, 2, 1, 9, 0));
    expect(stats.currentStreak).toBe(3);
    expect(stats.bestStreak).toBe(3);
  });

  it("keeps the best streak when the current one reset", () => {
    const events = [
      at(2026, 9, 1),
      at(2026, 9, 2),
      at(2026, 9, 3),
      at(2026, 9, 4),
      at(2026, 9, 5),
      at(2026, 10, 12),
      at(2026, 10, 13),
    ];
    const stats = cardStats({ count: events.length, events }, NOW);
    expect(stats.bestStreak).toBe(5);
    expect(stats.currentStreak).toBe(2);
  });
});

describe("cardStats — last recited", () => {
  it("reports the newest event for an unsorted ring", () => {
    const first = at(2026, 10, 13, 8, 0);
    const second = at(2026, 10, 13, 17, 30);
    const stats = cardStats({ count: 2, events: [second, first] }, NOW);
    expect(stats.lastRecitedAt).toBe(second);
  });
});
