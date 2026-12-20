import { browser } from "$app/env";

import { asArray, asObject, asString, isFutureSchema, onStorageKey, readJSON, writeJSON } from "#lib/storage/index.js";
import { translationRecents } from "#lib/stores/translation-recents.svelte.js";

export type ReadingText = "arabic" | "translation";

const READING_TEXT_STORAGE_KEY = "easyquran.reader.reading-text";
const READING_TEXT_SCHEMA_VERSION = 1;
export const READING_RECENT_MAX = 8;

interface PersistedReadingText {
  v: number;
  text: ReadingText;
  translationId: string | null;
  recent: string[];
}

function decodeReadingText(raw: unknown): PersistedReadingText {
  const fallback: PersistedReadingText = {
    v: READING_TEXT_SCHEMA_VERSION,
    text: "arabic",
    translationId: null,
    recent: [],
  };
  if (isFutureSchema(raw, READING_TEXT_SCHEMA_VERSION)) return fallback;
  const stored = asObject(raw);
  if (!stored) return fallback;
  return {
    v: READING_TEXT_SCHEMA_VERSION,
    text: asString(stored.text) === "translation" ? "translation" : "arabic",
    translationId: asString(stored.translationId) ?? null,
    recent: asArray(stored.recent, asString).slice(0, READING_RECENT_MAX),
  };
}

export class ReadingTextStore {
  #text = $state<ReadingText>("arabic");
  #translationId = $state<string | null>(null);
  #recent = $state<string[]>([]);
  #teardown: (() => void) | null = null;

  constructor() {
    if (!browser) return;
    this.#load();
    this.#teardown = onStorageKey(READING_TEXT_STORAGE_KEY, () => this.#load());
  }

  #load(): void {
    const stored = decodeReadingText(readJSON(READING_TEXT_STORAGE_KEY));
    this.#text = stored.text;
    this.#translationId = stored.translationId;
    this.#recent = stored.recent;
  }

  #commit(): void {
    if (!browser) return;
    writeJSON(READING_TEXT_STORAGE_KEY, {
      v: READING_TEXT_SCHEMA_VERSION,
      text: this.#text,
      translationId: this.#translationId,
      recent: this.#recent,
    });
  }

  dispose(): void {
    this.#teardown?.();
    this.#teardown = null;
  }

  get text(): ReadingText {
    return this.#text;
  }

  get translationId(): string | null {
    return this.#translationId;
  }

  get recent(): readonly string[] {
    return translationRecents.rankIds(this.#recent);
  }

  readArabic(): void {
    if (this.#text === "arabic") return;
    this.#text = "arabic";
    this.#commit();
  }

  readTranslation(id: string | null = null): void {
    const nextId = id ?? this.#translationId;
    const nextRecent =
      nextId === null
        ? this.#recent
        : [nextId, ...this.#recent.filter((x) => x !== nextId)].slice(0, READING_RECENT_MAX);
    const recentSame = nextRecent.length === this.#recent.length && nextRecent.every((x, i) => x === this.#recent[i]);
    if (this.#text === "translation" && nextId === this.#translationId && recentSame) return;
    this.#text = "translation";
    this.#translationId = nextId;
    this.#recent = nextRecent;
    this.#commit();
  }
}

export const readingText = new ReadingTextStore();
