import { homeCards, type HomeCard } from "./cards.svelte.js";

export interface CardUndoState {
  readonly card: HomeCard;
  readonly failed: boolean;
}

const UNDO_WINDOW_MS = 5000;

let state = $state<CardUndoState | null>(null);
let timer: ReturnType<typeof setTimeout> | undefined;

function scheduleExpiry(): void {
  clearTimeout(timer);
  timer = setTimeout(() => {
    state = null;
  }, UNDO_WINDOW_MS);
}

export function cardUndoState(): CardUndoState | null {
  return state;
}

export function armCardUndo(card: HomeCard): void {
  state = { card, failed: false };
  scheduleExpiry();
}

export function dismissCardUndo(): void {
  clearTimeout(timer);
  state = null;
}

export function undoCardRemoval(): void {
  const current = state;
  if (current === null) return;
  if (homeCards.add(current.card)) {
    clearTimeout(timer);
    state = null;
    return;
  }
  state = { ...current, failed: true };
  scheduleExpiry();
}
