import { browser } from "$app/env";

const PROBE_KEY = "easyquran.storage-probe";
const HELD_KEY = "easyquran.storage-held";
const RESERVE_CHARS = 512 * 1024;

function release(key: string): void {
  try {
    localStorage.removeItem(key);
  } catch {}
}

function hasRoomFor(rows: readonly unknown[]): boolean {
  try {
    localStorage.setItem(PROBE_KEY, JSON.stringify(rows) + " ".repeat(RESERVE_CHARS));
    return true;
  } catch {
    return false;
  } finally {
    release(PROBE_KEY);
  }
}

export function fittingCount(rows: readonly unknown[]): number {
  if (!browser || rows.length === 0 || hasRoomFor(rows)) return rows.length;
  let fits = 0;
  let over = rows.length;
  while (over - fits > 1) {
    const mid = Math.floor((fits + over) / 2);
    if (hasRoomFor(rows.slice(0, mid))) fits = mid;
    else over = mid;
  }
  return fits;
}

export function holdingRoomFor<T>(rows: readonly unknown[], run: () => T): T {
  try {
    localStorage.setItem(HELD_KEY, JSON.stringify(rows));
  } catch {}
  try {
    return run();
  } finally {
    release(HELD_KEY);
  }
}
