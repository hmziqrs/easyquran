import { signal } from "nsh";
import type { LaneData, VerseData } from "./model";

export type ReaderSheet =
  | { kind: "none" }
  | { kind: "translations" }
  | { kind: "tafsir"; verse: VerseData }
  | { kind: "words"; verse: VerseData; lanes: LaneData[] };

export function createSheetState() {
  const state = signal<ReaderSheet>({ kind: "none" });
  return {
    current: (): ReaderSheet => state(),
    open: (next: ReaderSheet): void => state.set(next),
    close: (): void => state.set({ kind: "none" }),
  };
}

export type SheetState = ReturnType<typeof createSheetState>;
