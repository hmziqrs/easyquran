import { countBy } from "es-toolkit";

import type { CardBase } from "./cards.svelte.js";

const DAY_MS = 86_400_000;

export type DayCounts = Readonly<Record<string, number>>;

export interface ActivityDay {
  readonly day: string;
  readonly count: number;
}

export interface CardStats {
  readonly total: number;
  readonly today: number;
  readonly last7: number;
  readonly last30: number;
  readonly currentStreak: number;
  readonly bestStreak: number;
  readonly lastRecitedAt: number | null;
  readonly activity30: readonly ActivityDay[];
}

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

export function dayKeyOf(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function daysOf(card: Pick<CardBase, "events" | "days">): DayCounts {
  return card.days ?? countBy(card.events ?? [], (ms) => dayKeyOf(ms));
}

function utcDayKeyOf(ms: number): string {
  const d = new Date(ms);
  return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`;
}

function diffDays(laterKey: string, earlierKey: string): number {
  return (Date.parse(laterKey) - Date.parse(earlierKey)) / DAY_MS;
}

function dayKeysEndingAt(nowMs: number, n: number): string[] {
  const keys: string[] = [];
  const cursor = new Date(nowMs);
  for (let i = 0; i < n; i += 1) {
    keys.unshift(dayKeyOf(cursor.getTime()));
    cursor.setDate(cursor.getDate() - 1);
  }
  return keys;
}

function windowCount(counts: ReadonlyMap<string, number>, days: readonly string[]): number {
  let sum = 0;
  for (const day of days) sum += counts.get(day) ?? 0;
  return sum;
}

function currentStreak(days: readonly string[], todayKey: string): number {
  const last = days[days.length - 1];
  if (last === undefined) return 0;
  const yesterdayKey = utcDayKeyOf(Date.parse(todayKey) - DAY_MS);
  if (last !== todayKey && last !== yesterdayKey) return 0;
  let streak = 1;
  for (let i = days.length - 1; i > 0; i -= 1) {
    const current = days[i];
    const previous = days[i - 1];
    if (current === undefined || previous === undefined) break;
    if (diffDays(current, previous) !== 1) break;
    streak += 1;
  }
  return streak;
}

function bestStreak(days: readonly string[]): number {
  let best = 0;
  let run = 0;
  let previous: string | undefined;
  for (const day of days) {
    run = previous !== undefined && diffDays(day, previous) === 1 ? run + 1 : 1;
    if (run > best) best = run;
    previous = day;
  }
  return best;
}

export function cardStats(card: Pick<CardBase, "count" | "events" | "days">, nowMs: number): CardStats {
  const events = card.events ?? [];
  const todayKey = dayKeyOf(nowMs);
  const counts = new Map(Object.entries(daysOf(card)));
  const lastRecitedAt = events.length === 0 ? null : Math.max(...events);
  const days = [...counts.keys()].sort();
  return {
    total: card.count,
    today: counts.get(todayKey) ?? 0,
    last7: windowCount(counts, dayKeysEndingAt(nowMs, 7)),
    last30: windowCount(counts, dayKeysEndingAt(nowMs, 30)),
    currentStreak: currentStreak(days, todayKey),
    bestStreak: bestStreak(days),
    lastRecitedAt,
    activity30: dayKeysEndingAt(nowMs, 30).map((day) => ({ day, count: counts.get(day) ?? 0 })),
  };
}
