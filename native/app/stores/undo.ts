import { signal } from "nsh";

export interface UndoEntry {
  label: string;
  undo: () => void | Promise<unknown>;
  redo?: () => void | Promise<unknown>;
}

const LIMIT = 50;
const past = signal<readonly UndoEntry[]>([]);
const future = signal<readonly UndoEntry[]>([]);
let epoch = 0;

export function undoEpoch(): number {
  return epoch;
}

export function clearUndo(): void {
  epoch += 1;
  past.set([]);
  future.set([]);
}

export function pushUndo(entry: UndoEntry): void {
  past.set([...past(), entry].slice(-LIMIT));
  future.set([]);
}

export function canUndo(): boolean {
  return past().length > 0;
}

export function canRedo(): boolean {
  return future().length > 0;
}

export async function undo(): Promise<UndoEntry | null> {
  const list = past();
  const entry = list.at(-1);
  if (entry === undefined) return null;
  past.set(list.slice(0, -1));
  const mine = epoch;
  await entry.undo();
  if (entry.redo !== undefined && mine === epoch) future.set([...future(), entry]);
  return entry;
}

export async function redo(): Promise<UndoEntry | null> {
  const list = future();
  const entry = list.at(-1);
  if (entry === undefined || entry.redo === undefined) return null;
  future.set(list.slice(0, -1));
  const mine = epoch;
  await entry.redo();
  if (mine === epoch) past.set([...past(), entry].slice(-LIMIT));
  return entry;
}
