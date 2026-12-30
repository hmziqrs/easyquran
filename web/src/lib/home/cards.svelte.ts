import { browser } from "$app/env";

import { snippetForSlug } from "#lib/data/snippets.js";
import { TRANSLATION_CATALOGUE_BY_ID } from "#lib/quran/catalogue.js";
import { asNumberRecord, type JsonRecord } from "#lib/storage/decoders.js";
import {
  asArray,
  asLiteral,
  asNumber,
  asObject,
  asString,
  onStorageKey,
  readJSON,
  tryWriteJSON,
} from "#lib/storage/index.js";

import { dayKeyOf, daysOf, type DayCounts } from "./card-stats.js";
import { HOME_CARDS_STORAGE_KEY, noteCardsSave } from "./cards-presence.js";
import { parseTimeHHMM, type ScheduleSlot } from "./schedule.js";

export const SCHEMA_VERSION = 1;

export const CARD_KINDS = ["surah", "ayah", "range", "zikr", "snippet", "collection"] as const;
export type CardKind = (typeof CARD_KINDS)[number];

export interface CardBase {
  readonly id: string;
  readonly kind: CardKind;
  readonly count: number;
  readonly target?: number;
  readonly createdAt: string;
  readonly events?: readonly number[];
  readonly days?: DayCounts;
  readonly schedule?: readonly ScheduleSlot[];
}

export interface SurahCard extends CardBase {
  readonly kind: "surah";
  readonly surah: number;
  readonly sourceId: string | null;
}

export interface AyahCard extends CardBase {
  readonly kind: "ayah";
  readonly surah: number;
  readonly ayah: number;
  readonly sourceId: string | null;
}

export interface RangeCard extends CardBase {
  readonly kind: "range";
  readonly surah: number;
  readonly ayahStart: number;
  readonly ayahEnd: number;
  readonly sourceId: string | null;
}

export interface ZikrCard extends CardBase {
  readonly kind: "zikr";
  readonly text: string;
  readonly zikrId?: string;
}

export interface SnippetCard extends CardBase {
  readonly kind: "snippet";
  readonly slug: string;
  readonly sourceId: string | null;
}

export type CollectionItem =
  | {
      readonly surah: number;
      readonly ayahStart?: number;
      readonly ayahEnd?: number;
      readonly sourceId: string | null;
    }
  | {
      readonly slug: string;
      readonly sourceId: string | null;
    };

export interface CollectionCard extends CardBase {
  readonly kind: "collection";
  readonly items: readonly CollectionItem[];
}

export type HomeCard = SurahCard | AyahCard | RangeCard | ZikrCard | SnippetCard | CollectionCard;

const SURAH_MIN = 1;
const SURAH_MAX = 114;
const AYAH_MAX = 286;
const RANGE_SPAN_MAX = 50;
const TARGET_MAX = 10_000;
const COUNT_MAX = 1_000_000;
const ZIKR_TEXT_MAX = 120;
const ID_MAX = 64;
const CREATED_AT_MAX = 32;
export const MAX_CARDS = 24;
export const MAX_COLLECTION_ITEMS = 12;
export const EVENTS_CAP = 500;
export const DAYS_CAP = 3660;
const DAY_KEY = /^\d{4}-\d{2}-\d{2}$/u;
export const MAX_SCHEDULE_SLOTS = 8;
const SLOT_LABEL_MAX = 40;
const EVENT_MS_MAX = 4_102_444_800_000;

export function newCardId(): string {
  return crypto.randomUUID();
}

export function nowStamp(): string {
  return new Date().toISOString();
}

function decodeSourceId(raw: unknown): string | null {
  const id = asString(raw);
  if (id === undefined) return null;
  return TRANSLATION_CATALOGUE_BY_ID.has(id) ? id : null;
}

function decodeTarget(raw: unknown): number | undefined {
  return asNumber(raw, 1, TARGET_MAX);
}

function decodeEventMs(raw: unknown): number | undefined {
  return asNumber(raw, 0, EVENT_MS_MAX);
}

function capEvents(events: readonly number[]): number[] {
  let excess = events.length - EVENTS_CAP;
  if (excess <= 0) return [...events];
  const thinned = events.filter((ms, index) => {
    const next = events[index + 1];
    if (excess === 0 || next === undefined || dayKeyOf(next) !== dayKeyOf(ms)) return true;
    excess -= 1;
    return false;
  });
  return thinned.slice(-EVENTS_CAP);
}

function decodeEvents(raw: unknown): number[] | undefined {
  const events = capEvents(asArray(raw, decodeEventMs));
  return events.length > 0 ? events : undefined;
}

function decodeDays(raw: unknown): DayCounts | undefined {
  const entries = Object.entries(asNumberRecord(raw, 1, COUNT_MAX))
    .filter(([day]) => DAY_KEY.test(day))
    .sort(([a], [b]) => a.localeCompare(b))
    .slice(-DAYS_CAP);
  return entries.length > 0 ? Object.fromEntries(entries) : undefined;
}

function addTap(days: DayCounts, ms: number): DayCounts {
  const day = dayKeyOf(ms);
  return { ...days, [day]: (days[day] ?? 0) + 1 };
}

function decodeSlot(row: unknown): ScheduleSlot | undefined {
  const record = asObject(row);
  if (!record) return undefined;
  const id = asString(record.id);
  const label = asString(record.label);
  const time = parseTimeHHMM(asString(record.time) ?? "");
  if (id === undefined || id.length === 0 || id.length > ID_MAX) return undefined;
  if (label === undefined || label.length === 0 || label.length > SLOT_LABEL_MAX) return undefined;
  if (time === undefined) return undefined;
  return { id, label, time };
}

function decodeSchedule(raw: unknown): ScheduleSlot[] | undefined {
  const slots = asArray(raw, decodeSlot).slice(0, MAX_SCHEDULE_SLOTS);
  return slots.length > 0 ? slots : undefined;
}

function decodeCollectionItem(row: unknown): CollectionItem | undefined {
  const record = asObject(row);
  if (!record) return undefined;
  const sourceId = decodeSourceId(record.sourceId);
  const slug = asString(record.slug);
  if (slug !== undefined) {
    if (snippetForSlug(slug) === null) return undefined;
    return { slug, sourceId };
  }
  const surah = asNumber(record.surah, SURAH_MIN, SURAH_MAX);
  if (surah === undefined) return undefined;
  const ayahStart = asNumber(record.ayahStart, 1, AYAH_MAX);
  const ayahEnd = asNumber(record.ayahEnd, 1, AYAH_MAX);
  if (ayahStart === undefined && ayahEnd === undefined) {
    return { surah, sourceId };
  }
  if (ayahStart === undefined || ayahEnd === undefined || ayahStart > ayahEnd) return undefined;
  if (ayahEnd - ayahStart + 1 > RANGE_SPAN_MAX) return undefined;
  return { surah, ayahStart, ayahEnd, sourceId };
}

function decodeBase<K extends CardKind>(row: JsonRecord, kind: K): (Omit<CardBase, "kind"> & { kind: K }) | undefined {
  const id = asString(row.id);
  if (id === undefined || id.length === 0 || id.length > ID_MAX) return undefined;
  const count = asNumber(row.count, 0, COUNT_MAX) ?? 0;
  const createdAt = asString(row.createdAt) ?? nowStamp();
  return {
    id,
    kind,
    count,
    target: decodeTarget(row.target),
    createdAt: createdAt.length > 0 && createdAt.length <= CREATED_AT_MAX ? createdAt : nowStamp(),
    events: decodeEvents(row.events),
    days: decodeDays(row.days),
    schedule: decodeSchedule(row.schedule),
  };
}

function decodeRangeCard(shim: JsonRecord, surah: number): HomeCard | undefined {
  const ayahStart = asNumber(shim.ayahStart, 1, AYAH_MAX);
  const ayahEnd = asNumber(shim.ayahEnd, 1, AYAH_MAX);
  if (ayahStart === undefined || ayahEnd === undefined || ayahStart > ayahEnd) return undefined;
  if (ayahEnd - ayahStart + 1 > RANGE_SPAN_MAX) return undefined;
  const base = decodeBase(shim, "range");
  return base === undefined
    ? undefined
    : { ...base, surah, ayahStart, ayahEnd, sourceId: decodeSourceId(shim.sourceId) };
}

function decodeSurahCard(shim: JsonRecord, kind: "surah" | "ayah" | "range"): HomeCard | undefined {
  const surah = asNumber(shim.surah, SURAH_MIN, SURAH_MAX);
  if (surah === undefined) return undefined;
  if (kind === "range") return decodeRangeCard(shim, surah);
  if (kind === "ayah") {
    const ayah = asNumber(shim.ayah, 1, AYAH_MAX);
    if (ayah === undefined) return undefined;
    const base = decodeBase(shim, kind);
    return base === undefined ? undefined : { ...base, surah, ayah, sourceId: decodeSourceId(shim.sourceId) };
  }
  const base = decodeBase(shim, kind);
  return base === undefined ? undefined : { ...base, surah, sourceId: decodeSourceId(shim.sourceId) };
}

function decodeOtherCard(shim: JsonRecord, kind: "zikr" | "snippet" | "collection"): HomeCard | undefined {
  if (kind === "zikr") {
    const text = asString(shim.text);
    if (text === undefined || text.trim().length === 0 || text.length > ZIKR_TEXT_MAX) {
      return undefined;
    }
    const base = decodeBase(shim, kind);
    const zikrId = asString(shim.zikrId);
    const known = zikrId !== undefined && zikrId.length <= ID_MAX ? zikrId : undefined;
    return base === undefined ? undefined : { ...base, text, zikrId: known };
  }
  if (kind === "snippet") {
    const slug = asString(shim.slug);
    if (slug === undefined || snippetForSlug(slug) === null) return undefined;
    const base = decodeBase(shim, kind);
    return base === undefined ? undefined : { ...base, slug, sourceId: decodeSourceId(shim.sourceId) };
  }
  const items = asArray(shim.items, decodeCollectionItem).slice(0, MAX_COLLECTION_ITEMS);
  if (items.length === 0) return undefined;
  const base = decodeBase(shim, kind);
  return base === undefined ? undefined : { ...base, items };
}

function decodeCard(row: unknown): HomeCard | undefined {
  const shim = asObject(row);
  if (!shim) return undefined;
  const kind = asLiteral(shim.kind, CARD_KINDS);
  if (kind === undefined) return undefined;
  if (kind === "surah" || kind === "ayah" || kind === "range") return decodeSurahCard(shim, kind);
  return decodeOtherCard(shim, kind);
}

function duplicateCard(card: HomeCard): HomeCard {
  if (card.kind === "collection") {
    return {
      ...card,
      id: newCardId(),
      count: 0,
      createdAt: nowStamp(),
      events: undefined,
      days: undefined,
      schedule: card.schedule?.map((slot) => ({ ...slot })),
      items: card.items.map((item) => ({ ...item })),
    };
  }
  return {
    ...card,
    id: newCardId(),
    count: 0,
    createdAt: nowStamp(),
    events: undefined,
    days: undefined,
    schedule: card.schedule?.map((slot) => ({ ...slot })),
  };
}

function withTally(next: HomeCard, held: HomeCard): HomeCard {
  const kept = { ...next, count: held.count, events: held.events, days: held.days };
  if (kept.kind !== "zikr" || held.kind !== "zikr" || kept.text !== held.text) return kept;
  return { ...kept, zikrId: kept.zikrId ?? held.zikrId };
}

function withTarget(card: HomeCard, clamped: number | undefined): HomeCard {
  if (clamped === undefined) return { ...card, target: undefined };
  return { ...card, target: clamped };
}

export function decodeCards(raw: unknown): readonly HomeCard[] {
  const stored = asObject(raw);
  if (!stored) return [];
  if (stored.v !== SCHEMA_VERSION) return [];
  const cards = asArray(stored.cards, decodeCard);
  const seen = new Set<string>();
  const unique: HomeCard[] = [];
  for (const card of cards) {
    if (seen.has(card.id)) continue;
    seen.add(card.id);
    unique.push(card);
    if (unique.length >= MAX_CARDS) break;
  }
  return unique;
}

class HomeCardsStore {
  #cards = $state.raw<readonly HomeCard[]>([]);
  #hydrated = false;
  #unsaved = false;
  #teardown: (() => void) | null = null;

  constructor() {
    if (!browser) return;
    this.#teardown = onStorageKey(HOME_CARDS_STORAGE_KEY, () => {
      const next = decodeCards(readJSON(HOME_CARDS_STORAGE_KEY));
      if (JSON.stringify(next) !== JSON.stringify(this.#cards)) this.#cards = next;
    });
  }

  hydrate(): void {
    if (this.#hydrated || !browser) return;
    this.#hydrated = true;
    this.#cards = this.#latest();
  }

  dispose(): void {
    this.#teardown?.();
    this.#teardown = null;
  }

  get list(): readonly HomeCard[] {
    return this.#cards;
  }

  get full(): boolean {
    return this.#cards.length >= MAX_CARDS;
  }

  add(card: HomeCard): boolean {
    let added = false;
    this.#commit((cards) => {
      if (cards.length >= MAX_CARDS) return cards;
      added = true;
      return [...cards, card];
    });
    return added;
  }

  remove(id: string): void {
    this.#commit((cards) => cards.filter((card) => card.id !== id));
  }

  increment(id: string): void {
    const now = Date.now();
    this.#commit((cards) =>
      cards.map((card) => {
        if (card.id !== id) return card;
        const events = capEvents([...(card.events ?? []), now]);
        const days = addTap(daysOf(card), now);
        if (card.count >= COUNT_MAX) return { ...card, events, days };
        return { ...card, count: card.count + 1, events, days };
      }),
    );
  }

  reset(id: string): void {
    this.#commit((cards) => cards.map((card) => (card.id === id ? { ...card, count: 0 } : card)));
  }

  replace(next: HomeCard): void {
    this.#commit((cards) => cards.map((card) => (card.id === next.id ? withTally(next, card) : card)));
  }

  duplicate(id: string): boolean {
    const card = this.#latest().find((entry) => entry.id === id);
    if (card === undefined) return false;
    return this.add(duplicateCard(card));
  }

  setTarget(id: string, target: number | undefined): void {
    const clamped = target === undefined ? undefined : asNumber(target, 1, TARGET_MAX);
    if (target !== undefined && clamped === undefined) return;
    this.#commit((cards) => cards.map((card) => (card.id === id ? withTarget(card, clamped) : card)));
  }

  setSource(id: string, sourceId: string | null): void {
    const next = sourceId === null ? null : decodeSourceId(sourceId);
    if (sourceId !== null && next === null) return;
    this.#commit((cards) =>
      cards.map((card) => {
        if (card.id !== id || !("sourceId" in card) || card.sourceId === next) return card;
        return { ...card, sourceId: next };
      }),
    );
  }

  #latest(): readonly HomeCard[] {
    if (!browser || this.#unsaved) return this.#cards;
    const stored = readJSON(HOME_CARDS_STORAGE_KEY);
    return stored === undefined ? this.#cards : decodeCards(stored);
  }

  #commit(change: (cards: readonly HomeCard[]) => readonly HomeCard[]): void {
    this.#cards = change(this.#latest());
    if (!browser) return;
    const saved = tryWriteJSON(HOME_CARDS_STORAGE_KEY, { v: SCHEMA_VERSION, cards: this.#cards });
    this.#unsaved = !saved;
    noteCardsSave(saved);
  }
}

export const homeCards = new HomeCardsStore();
