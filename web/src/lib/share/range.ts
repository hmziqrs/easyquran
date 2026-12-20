export const SHARE_SPAN_MAX = 50;

export type RangeProblem = "invalid" | "too-long";

export function rangeProblem(from: number, to: number, ayahCount: number): RangeProblem | null {
  if (!Number.isSafeInteger(from) || !Number.isSafeInteger(to)) return "invalid";
  if (from < 1 || to > ayahCount || from > to) return "invalid";
  if (to - from + 1 > SHARE_SPAN_MAX) return "too-long";
  return null;
}
