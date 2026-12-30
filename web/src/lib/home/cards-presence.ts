import { readJSON } from "#lib/storage/index.js";

export const HOME_CARDS_STORAGE_KEY = "easyquran.home.cards";

let heldOnlyInMemory = false;

export function noteCardsSave(saved: boolean): void {
  heldOnlyInMemory = !saved;
}

export function mayHaveHomeCards(): boolean {
  return heldOnlyInMemory || readJSON(HOME_CARDS_STORAGE_KEY) !== undefined;
}
