import { signal } from "nsh";

export interface RepeatSeed {
  surah: number;
  from: number;
  to: number;
}

const openState = signal(false);
const seedState = signal<RepeatSeed | null>(null);

export const RepeatSheetState = {
  open: (): boolean => openState(),
  seed: (): RepeatSeed | null => seedState(),
  show(seed: RepeatSeed | null): void {
    seedState.set(seed);
    openState.set(true);
  },
  hide(): void {
    openState.set(false);
  },
};
