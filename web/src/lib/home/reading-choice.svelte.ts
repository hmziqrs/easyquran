import { browser } from "$app/env";

import { TRANSLATION_BY_ID, TRANSLATIONS } from "#lib/data/translations.js";
import { asObject, asString, readJSON, writeJSON } from "#lib/storage/index.js";

const STORAGE_KEY = "easyquran.home.reading";
const SCHEMA_VERSION = 1;

export type ReadingChoice = { mode: "arabic" } | { mode: "translation"; sourceId: string };

function decodeChoice(raw: unknown): ReadingChoice | null {
  const stored = asObject(raw);
  if (!stored || stored.v !== SCHEMA_VERSION) return null;
  const mode = asString(stored.mode);
  if (mode === "arabic") return { mode: "arabic" };
  if (mode !== "translation") return null;
  const sourceId = asString(stored.sourceId);
  if (sourceId === undefined || !TRANSLATION_BY_ID.has(sourceId)) return null;
  return { mode: "translation", sourceId };
}

export function translationForLanguage(code: string): string | null {
  const hit = TRANSLATIONS.find((entry) => entry.languageCode === code);
  return hit === undefined ? null : hit.id;
}

export function suggestedChoice(): ReadingChoice {
  if (!browser) return { mode: "arabic" };
  for (const tag of navigator.languages) {
    const primary = tag.split("-")[0]?.toLowerCase();
    if (primary === undefined) continue;
    if (primary === "ar") return { mode: "arabic" };
    const sourceId = translationForLanguage(primary);
    if (sourceId !== null) return { mode: "translation", sourceId };
  }
  return { mode: "arabic" };
}

export function languageLabelFor(sourceId: string): string | null {
  return TRANSLATION_BY_ID.get(sourceId)?.language ?? null;
}

class ReadingChoiceStore {
  #chosen = $state.raw<ReadingChoice | null>(null);

  hydrate(): void {
    if (!browser || this.#chosen !== null) return;
    this.#chosen = decodeChoice(readJSON(STORAGE_KEY));
  }

  get chosen(): ReadingChoice | null {
    return this.#chosen;
  }

  choose(choice: ReadingChoice): void {
    this.#chosen = choice;
    if (browser) writeJSON(STORAGE_KEY, { v: SCHEMA_VERSION, ...choice });
  }
}

export const readingChoice = new ReadingChoiceStore();
