import { EqQuran, EqRoutes, EqSync } from "eq-native";

import { getSync, QuranStore, tr } from "../../stores/app";
import { trArgs } from "../browse/copy";
import {
  asRecord,
  ayahPath,
  decodeAyah,
  numberOf,
  records,
  stringOf,
  surahName,
  verseLabel,
  type JsonRecord,
} from "../browse/data";
import { snippetFor } from "../azkar/snippets";

export type CardKind = "surah" | "ayah" | "range" | "zikr" | "snippet" | "collection";

export interface HomeCard {
  id: string;
  kind: CardKind;
  count: number;
  target: number | null;
  surah: number | null;
  ayah: number | null;
  ayahStart: number | null;
  ayahEnd: number | null;
  text: string | null;
  slug: string | null;
  itemCount: number;
}

export interface HomeWidget {
  id: string;
  visible: boolean;
}

export interface ReadingPlace {
  path: string;
  label: string;
}

export interface DailyVerse {
  date: string;
  surah: number;
  ayah: number;
  text: string | null;
}

export const HOME_WIDGET_IDS = ["continue-reading", "daily-ayah", "cards"] as const;

export type HomeWidgetId = (typeof HOME_WIDGET_IDS)[number];

const CARD_KINDS: readonly CardKind[] = ["surah", "ayah", "range", "zikr", "snippet", "collection"];

const WIDGET_COPY: Record<HomeWidgetId, { key: string; fallback: string }> = {
  "continue-reading": { key: "reader_index_yours_continue", fallback: "Continue reading" },
  "daily-ayah": { key: "reader_widget_daily_ayah_title", fallback: "Ayah of the day" },
  cards: { key: "reader_cards_title", fallback: "Your cards" },
};

export function widgetTitle(id: HomeWidgetId): string {
  const copy = WIDGET_COPY[id];
  return tr(copy.key, copy.fallback);
}

export function isHomeWidgetId(id: string): id is HomeWidgetId {
  return HOME_WIDGET_IDS.some((known) => known === id);
}

function decodeCard(row: JsonRecord): HomeCard | null {
  const id = stringOf(row, "id");
  const kind = CARD_KINDS.find((known) => known === stringOf(row, "kind"));
  if (id === null || kind === undefined) return null;
  const items = row["items"];
  return {
    id,
    kind,
    count: numberOf(row, "count") ?? 0,
    target: numberOf(row, "target"),
    surah: numberOf(row, "surah"),
    ayah: numberOf(row, "ayah"),
    ayahStart: numberOf(row, "ayahStart"),
    ayahEnd: numberOf(row, "ayahEnd"),
    text: stringOf(row, "text"),
    slug: stringOf(row, "slug"),
    itemCount: Array.isArray(items) ? items.length : 0,
  };
}

export function decodeCards(value: unknown): HomeCard[] {
  const out: HomeCard[] = [];
  for (const row of records(value)) {
    const card = decodeCard(row);
    if (card !== null) out.push(card);
  }
  return out;
}

export function decodeWidgets(value: unknown): HomeWidget[] {
  const out: HomeWidget[] = [];
  for (const row of records(value)) {
    const id = stringOf(row, "id");
    if (id === null) continue;
    out.push({ id, visible: row["visible"] !== false });
  }
  return out;
}

function snippetTitle(slug: string | null): string {
  if (slug === null) return "";
  return snippetFor(slug)?.title ?? slug;
}

const CARD_TITLES: Record<CardKind, (card: HomeCard) => string> = {
  surah: (card) => surahName(card.surah ?? 1),
  ayah: (card) => verseLabel(card.surah ?? 1, card.ayah ?? 1),
  range: (card) => `${surahName(card.surah ?? 1)} ${card.surah ?? 1}:${card.ayahStart ?? 1}–${card.ayahEnd ?? 1}`,
  zikr: (card) => card.text ?? "",
  snippet: (card) => snippetTitle(card.slug),
  collection: (card) => trArgs("reader_cards_items_many", "{count} items", { count: card.itemCount }),
};

export function cardTitle(card: HomeCard): string {
  return CARD_TITLES[card.kind](card);
}

const CARD_KIND_COPY: Record<CardKind, { key: string; fallback: string }> = {
  surah: { key: "reader_cards_kind_surah", fallback: "Surah" },
  ayah: { key: "reader_cards_kind_ayah", fallback: "Ayah" },
  range: { key: "reader_cards_kind_range", fallback: "Range" },
  zikr: { key: "reader_cards_kind_zikr", fallback: "Zikr" },
  snippet: { key: "reader_cards_kind_snippet", fallback: "Azkar set" },
  collection: { key: "reader_cards_kind_collection", fallback: "Collection" },
};

export function cardKindLabel(kind: CardKind): string {
  const copy = CARD_KIND_COPY[kind];
  return tr(copy.key, copy.fallback);
}

export function isTargetDone(card: HomeCard): boolean {
  return card.target !== null && card.count >= card.target;
}

export function cardProgress(card: HomeCard): string {
  if (isTargetDone(card)) return tr("reader_cards_target_done", "Target reached");
  if (card.target !== null) {
    return trArgs("reader_cards_count_of", "{count} of {target}", { count: card.count, target: card.target });
  }
  return trArgs("reader_cards_count_plain", "{count} recited", { count: card.count });
}

const CARD_PATHS: Record<CardKind, (card: HomeCard) => string | null> = {
  surah: (card) => EqRoutes.surahPath(card.surah ?? 1),
  ayah: (card) => ayahPath(card.surah ?? 1, card.ayah ?? 1),
  range: (card) => ayahPath(card.surah ?? 1, card.ayahStart ?? 1),
  zikr: () => null,
  snippet: (card) => (card.slug === null ? null : EqRoutes.snippetPath(card.slug)),
  collection: () => null,
};

export function cardPath(card: HomeCard): string | null {
  return CARD_PATHS[card.kind](card);
}

export function nextZikrCard(cards: readonly HomeCard[], currentId: string, slug: string): HomeCard | null {
  const at = cards.findIndex((card) => card.id === currentId);
  const rotated = at < 0 ? [...cards] : [...cards.slice(at + 1), ...cards.slice(0, at)];
  const eligible = rotated.filter(
    (card) => card.kind !== "zikr" && !(card.kind === "snippet" && card.slug === slug) && !isTargetDone(card),
  );
  return eligible[0] ?? null;
}

export async function readingPlace(): Promise<ReadingPlace | null> {
  const sync = getSync();
  const offer = await sync.resumeOffer();
  const thread = asRecord(await sync.latestThread());
  const surah = thread === null ? null : numberOf(thread, "surah");
  const ayah = thread === null ? null : numberOf(thread, "ayah");
  const fallback = surah === null || ayah === null ? null : ayahPath(surah, ayah);
  const path = offer ?? fallback;
  if (path === null) return null;
  if (surah === null || ayah === null) return { path, label: tr("reader_index_yours_continue", "Continue reading") };
  return {
    path,
    label: trArgs("reader_continue_reading", "Continue reading — {reference}", { reference: verseLabel(surah, ayah) }),
  };
}

export function todaysVerse(): Omit<DailyVerse, "text"> | null {
  const row = asRecord(EqSync.dailyAyah(null));
  if (row === null) return null;
  const surah = numberOf(row, "surah");
  const ayah = numberOf(row, "ayah");
  if (surah === null || ayah === null) return null;
  return { date: stringOf(row, "date") ?? "", surah, ayah };
}

export async function loadDailyVerse(sourceId?: string): Promise<DailyVerse | null> {
  const today = todaysVerse();
  if (today === null) return null;
  const ayah = decodeAyah(await EqQuran.readAyah(sourceId ?? QuranStore.defaultSource(), today.surah, today.ayah));
  return { ...today, text: ayah?.text ?? null };
}

export const ZIKR_PRESETS: readonly string[] = [
  "سُبْحَانَ ٱللَّٰهِ",
  "ٱلْحَمْدُ لِلَّٰهِ",
  "ٱللَّٰهُ أَكْبَرُ",
  "لَا إِلَٰهَ إِلَّا ٱللَّٰهُ",
  "أَسْتَغْفِرُ ٱللَّٰهَ",
];

export function newCardId(): string {
  return crypto.randomUUID();
}
