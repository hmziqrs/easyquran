import type { SessionRound, SyncPosition } from "./schema";

export interface RoundVerdict {
  readonly restored: boolean;
  readonly belowFloor: boolean;
}

export const FIRST_PAGE: SyncPosition = { since: 0, after: -1, base: 0, sweep: false, history: false, epoch: null };

export function positionOf({ since, after, base, sweep, history, epoch }: SyncPosition): SyncPosition {
  return { since, after, base, sweep, history, epoch };
}

export function hasWholeHistory(requested: SyncPosition, held: SyncPosition, round: SessionRound): boolean {
  return round.history && (requested.after < 0 || held.history);
}

export function isSamePage(a: SyncPosition, b: SyncPosition): boolean {
  return a.since === b.since && a.after === b.after;
}

export function judgeRound(requested: SyncPosition, held: SyncPosition, round: SessionRound): RoundVerdict {
  const left = (epoch: string | null): boolean => epoch !== null && epoch !== round.syncEpoch;
  return {
    restored: left(requested.epoch) || left(held.epoch) || requested.since > round.latestRev,
    belowFloor: requested.since > 0 && requested.since < round.tombstoneFloor,
  };
}

export function nextPosition(
  requested: SyncPosition,
  held: SyncPosition,
  round: SessionRound,
  verdict: RoundVerdict,
): SyncPosition {
  const epoch = round.syncEpoch ?? held.epoch;
  if (verdict.restored || verdict.belowFloor) return { ...FIRST_PAGE, sweep: !verdict.restored, epoch };
  if (!isSamePage(requested, held)) return held;
  if (requested.since > 0) return { ...FIRST_PAGE, since: round.rev, epoch };
  const base = requested.after < 0 ? round.latestRev : held.base;
  if (round.more) {
    const history = hasWholeHistory(requested, held, round);
    return { since: 0, after: round.rev, base, sweep: held.sweep, history, epoch };
  }
  return { ...FIRST_PAGE, since: base, epoch };
}
