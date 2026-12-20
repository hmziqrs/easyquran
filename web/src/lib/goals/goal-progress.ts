import { asLiteral, asNumber, asObject, asString } from "#lib/storage/decoders.js";

export const QURAN_AYAH_TOTAL = 6236;
export const GOAL_LIMIT = 10;
export const DAILY_MINUTES_MIN = 1;
export const DAILY_MINUTES_MAX = 600;
export const GOAL_SPAN_MAX_DAYS = 400;
const MS_PER_DAY = 86_400_000;
const ID_LENGTH = 36;
const DAY_RE = /^\d{4}-\d{2}-\d{2}$/u;

export const GOAL_KINDS = ["daily_minutes", "finish_quran"] as const;
export type GoalKind = (typeof GOAL_KINDS)[number];

export interface ReadingGoal {
  readonly id: string;
  readonly kind: GoalKind;
  readonly dailyMinutes: number | null;
  readonly startDay: string;
  readonly endDay: string;
  readonly pausedFrom: string | null;
  readonly pausedDays: number;
}

export interface ReadingDay {
  readonly localDay: string;
  readonly ayahsRead: number;
  readonly ms: number;
}

export type GoalState = "active" | "paused" | "completed" | "ended";

export interface GoalProgress {
  readonly done: number;
  readonly target: number;
  readonly state: GoalState;
}

function utcMidnight(day: string): number {
  if (!DAY_RE.test(day)) return Number.NaN;
  const [y, m, d] = day.split("-").map(Number);
  const time = Date.UTC(y ?? 0, (m ?? 1) - 1, d ?? 1);
  return new Date(time).getUTCDate() === d ? time : Number.NaN;
}

export function isDay(day: string): boolean {
  return !Number.isNaN(utcMidnight(day));
}

export function daysBetween(from: string, to: string): number {
  return Math.round((utcMidnight(to) - utcMidnight(from)) / MS_PER_DAY);
}

export function addDays(day: string, count: number): string {
  return new Date(utcMidnight(day) + count * MS_PER_DAY).toISOString().slice(0, 10);
}

export function creditedMinutes(day: ReadingDay): number {
  return Math.max(day.ms / 60_000, day.ayahsRead);
}

export function windowEnd(goal: ReadingGoal, today: string): string {
  const paused = goal.pausedFrom === null ? 0 : Math.max(0, daysBetween(goal.pausedFrom, today));
  return addDays(goal.endDay, goal.pausedDays + paused);
}

export function goalTarget(goal: ReadingGoal): number {
  if (goal.kind === "finish_quran") return QURAN_AYAH_TOTAL;
  const span = daysBetween(goal.startDay, goal.endDay) + 1;
  return (goal.dailyMinutes ?? 0) * span;
}

export function goalProgress(goal: ReadingGoal, days: readonly ReadingDay[], today: string): GoalProgress {
  const end = windowEnd(goal, today);
  let done = 0;
  for (const day of days) {
    if (day.localDay < goal.startDay || day.localDay > end) continue;
    done += goal.kind === "finish_quran" ? day.ayahsRead : creditedMinutes(day);
  }
  const target = goalTarget(goal);
  let state: GoalState = "active";
  if (done >= target) state = "completed";
  else if (goal.pausedFrom !== null) state = "paused";
  else if (today > end) state = "ended";
  return { done, target, state };
}

export function streakOf(days: readonly ReadingDay[], today: string): number {
  const readDays = new Set(days.filter((d) => d.ayahsRead > 0).map((d) => d.localDay));
  let cursor = readDays.has(today) ? today : addDays(today, -1);
  let count = 0;
  while (readDays.has(cursor)) {
    count += 1;
    cursor = addDays(cursor, -1);
  }
  return count;
}

export function calendarDays(today: string, weeks: number): string[] {
  const out: string[] = [];
  for (let back = weeks * 7 - 1; back >= 0; back -= 1) out.push(addDays(today, -back));
  return out;
}

export interface GoalDraft {
  readonly kind: GoalKind;
  readonly dailyMinutes: number | null;
  readonly startDay: string;
  readonly endDay: string;
}

export type GoalDraftError = "dates" | "span" | "minutes" | "limit";

export function draftError(draft: GoalDraft, existing: number): GoalDraftError | null {
  if (existing >= GOAL_LIMIT) return "limit";
  if (!isDay(draft.startDay) || !isDay(draft.endDay)) return "dates";
  const span = daysBetween(draft.startDay, draft.endDay);
  if (span < 0) return "dates";
  if (span + 1 > GOAL_SPAN_MAX_DAYS) return "span";
  if (draft.kind === "daily_minutes") {
    const minutes = draft.dailyMinutes;
    if (minutes === null || !Number.isInteger(minutes) || minutes < DAILY_MINUTES_MIN || minutes > DAILY_MINUTES_MAX) {
      return "minutes";
    }
  }
  return null;
}

export function goalFromDraft(draft: GoalDraft, id: string): ReadingGoal {
  return {
    id,
    kind: draft.kind,
    dailyMinutes: draft.kind === "daily_minutes" ? draft.dailyMinutes : null,
    startDay: draft.startDay,
    endDay: draft.endDay,
    pausedFrom: null,
    pausedDays: 0,
  };
}

export const GOAL_PRESETS = ["minutes_30", "finish_30", "finish_365"] as const;
export type GoalPreset = (typeof GOAL_PRESETS)[number];

export function presetDraft(preset: GoalPreset, today: string): GoalDraft {
  if (preset === "minutes_30") {
    return { kind: "daily_minutes", dailyMinutes: 15, startDay: today, endDay: addDays(today, 29) };
  }
  const span = preset === "finish_30" ? 30 : 365;
  return {
    kind: "finish_quran",
    dailyMinutes: null,
    startDay: today,
    endDay: addDays(today, span - 1),
  };
}

function decodeGoal(raw: unknown): ReadingGoal | undefined {
  const o = asObject(raw);
  if (o === undefined) return undefined;
  const id = asString(o.id);
  const kind = asLiteral<GoalKind>(o.kind, GOAL_KINDS);
  const startDay = asString(o.startDay) ?? "";
  const endDay = asString(o.endDay) ?? "";
  const pausedFrom = o.pausedFrom === null ? null : asString(o.pausedFrom);
  const pausedDays = asNumber(o.pausedDays, 0, GOAL_SPAN_MAX_DAYS);
  const minutes =
    kind === "daily_minutes" ? (asNumber(o.dailyMinutes, DAILY_MINUTES_MIN, DAILY_MINUTES_MAX) ?? null) : null;
  if (id === undefined || id.length !== ID_LENGTH || kind === undefined) return undefined;
  if (pausedFrom === undefined || pausedDays === undefined) return undefined;
  if (pausedFrom !== null && !isDay(pausedFrom)) return undefined;
  const draft: GoalDraft = { kind, dailyMinutes: minutes, startDay, endDay };
  if (draftError(draft, 0) !== null) return undefined;
  return { ...goalFromDraft(draft, id), pausedFrom, pausedDays };
}

export function decodeGoals(raw: unknown): readonly ReadingGoal[] {
  const list = asObject(raw)?.goals;
  if (!Array.isArray(list)) return [];
  const out: ReadingGoal[] = [];
  const seen = new Set<string>();
  for (const row of list) {
    const goal = decodeGoal(row);
    if (goal === undefined || seen.has(goal.id)) continue;
    seen.add(goal.id);
    out.push(goal);
    if (out.length >= GOAL_LIMIT) break;
  }
  return out;
}
