import { browser } from "$app/env";

import {
  asArray,
  asNumber,
  asObject,
  asString,
  asStringRecord,
  isFutureSchema,
  onStorageKey,
  readJSON,
  writeJSON,
} from "#lib/storage/index.js";

const TRANSLATION_RECENTS_STORAGE_KEY = "easyquran.translations.recent";
const TRANSLATION_RECENTS_SCHEMA_VERSION = 1;
export const TRANSLATION_RECENTS_MAX = 20;

export interface TranslationRecentEntry {
  readonly id: string;
  readonly lastUsedAt: number;
  readonly useCount: number;
}

interface PersistedTranslationRecents {
  v: number;
  entries: TranslationRecentEntry[];
  authors: Record<string, string>;
}

interface RecentsEnvelope {
  v: number;
  entries: TranslationRecentEntry[];
  authors?: Record<string, string>;
}

function decodeEntry(raw: unknown): TranslationRecentEntry | undefined {
  const stored = asObject(raw);
  if (!stored) return undefined;
  const id = asString(stored.id);
  const lastUsedAt = asNumber(stored.lastUsedAt, 0, Number.MAX_SAFE_INTEGER);
  const useCount = asNumber(stored.useCount, 1, Number.MAX_SAFE_INTEGER);
  if (id === undefined || id === "" || lastUsedAt === undefined || useCount === undefined) {
    return undefined;
  }
  return { id, lastUsedAt, useCount };
}

function decodeTranslationRecents(raw: unknown): PersistedTranslationRecents {
  const fallback: PersistedTranslationRecents = {
    v: TRANSLATION_RECENTS_SCHEMA_VERSION,
    entries: [],
    authors: {},
  };
  if (isFutureSchema(raw, TRANSLATION_RECENTS_SCHEMA_VERSION)) return fallback;
  const stored = asObject(raw);
  if (!stored) return fallback;
  const seen = new Set<string>();
  const entries: TranslationRecentEntry[] = [];
  for (const entry of asArray(stored.entries, decodeEntry)) {
    if (seen.has(entry.id)) continue;
    seen.add(entry.id);
    entries.push(entry);
    if (entries.length >= TRANSLATION_RECENTS_MAX) break;
  }
  const authors: Record<string, string> = {};
  for (const [key, id] of Object.entries(asStringRecord(stored.authors))) {
    if (key !== "" && id !== "") authors[key] = id;
  }
  return { v: TRANSLATION_RECENTS_SCHEMA_VERSION, entries, authors };
}

export class TranslationRecentsStore {
  #entries = $state<TranslationRecentEntry[]>([]);
  #authorVariants = $state.raw<Record<string, string>>({});
  #teardown: (() => void) | null = null;

  constructor() {
    if (!browser) return;
    this.#load();
    this.#teardown = onStorageKey(TRANSLATION_RECENTS_STORAGE_KEY, () => this.#load());
  }

  #load(): void {
    const stored = decodeTranslationRecents(readJSON(TRANSLATION_RECENTS_STORAGE_KEY));
    this.#entries = stored.entries;
    this.#authorVariants = stored.authors;
  }

  #commit(entries: TranslationRecentEntry[], authors: Record<string, string>): void {
    this.#entries = entries;
    this.#authorVariants = authors;
    if (browser) {
      const envelope: RecentsEnvelope = { v: TRANSLATION_RECENTS_SCHEMA_VERSION, entries };
      if (Object.keys(authors).length > 0) envelope.authors = authors;
      writeJSON(TRANSLATION_RECENTS_STORAGE_KEY, envelope);
    }
  }

  dispose(): void {
    this.#teardown?.();
    this.#teardown = null;
  }

  get ids(): readonly string[] {
    return this.#entries.map((entry) => entry.id);
  }

  rankOf(id: string): number {
    return this.#entries.findIndex((entry) => entry.id === id);
  }

  rankIds(ids: readonly string[]): string[] {
    return [...ids].sort((a, b) => this.#unrankedAfter(a) - this.#unrankedAfter(b));
  }

  record(id: string, at: number = Date.now(), authorKey?: string): void {
    if (id === "") return;
    const previous = this.#entries.find((entry) => entry.id === id);
    const entry: TranslationRecentEntry = {
      id,
      lastUsedAt: at,
      useCount: previous === undefined ? 1 : previous.useCount + 1,
    };
    const authors = { ...this.#authorVariants };
    if (authorKey !== undefined && authorKey !== "") authors[authorKey] = id;
    this.#commit(
      [entry, ...this.#entries.filter((existing) => existing.id !== id)].slice(0, TRANSLATION_RECENTS_MAX),
      authors,
    );
  }

  authorVariant(authorKey: string): string | undefined {
    return this.#authorVariants[authorKey];
  }

  #unrankedAfter(id: string): number {
    const rank = this.rankOf(id);
    return rank === -1 ? Number.MAX_SAFE_INTEGER : rank;
  }
}

export const translationRecents = new TranslationRecentsStore();
