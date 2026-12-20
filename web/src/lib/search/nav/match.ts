import type { QuranData } from "#lib/data/quran-data.js";

import { JUZ_ALIASES, PAGE_ALIASES, QURAN_ALIASES, SAJDA_ALIASES, SURAH_ALIASES, placeForAlias } from "./aliases";
import { juzKeywordFor } from "./juz-nicknames";
import {
  hasKeyword,
  isBareNumber,
  parseQuery,
  rangeNumbers,
  referenceNumbers,
  residualText,
  type AyahRange,
  type ParsedQuery,
} from "./parse";
import type { NavMatch } from "./types";

const JUZ_COUNT = 30;
const MUSHAF_PAGE_COUNT = 604;

function pushAyah(out: NavMatch[], data: QuranData, surah: number, ayah: number): void {
  const entry = data.surahByNum(surah);
  if (!entry || ayah < 1 || ayah > entry.ayahCount) return;
  out.push({ id: `ayah:${surah}:${ayah}`, score: 1, target: { kind: "ayah", surah, ayah } });
}

function pushAyahRange(out: NavMatch[], data: QuranData, range: AyahRange): void {
  const end = data.surahByNum(range.endSurah);
  if (!end || range.endAyah < 1 || range.endAyah > end.ayahCount) return;
  pushAyah(out, data, range.startSurah, range.startAyah);
}

function pushSurah(out: NavMatch[], data: QuranData, surah: number, score: number): void {
  if (!data.surahByNum(surah)) return;
  out.push({ id: `surah:${surah}`, score, target: { kind: "surah", surah } });
}

function pushJuz(out: NavMatch[], juz: number, score: number): void {
  if (juz < 1 || juz > JUZ_COUNT) return;
  out.push({ id: `juz:${juz}`, score, target: { kind: "juz", juz } });
}

function pushPage(out: NavMatch[], page: number, score: number): void {
  if (page < 1 || page > MUSHAF_PAGE_COUNT) return;
  out.push({ id: `page:${page}`, score, target: { kind: "page", page } });
}

export function matchSajdas(data: QuranData, parsed: ParsedQuery): NavMatch[] {
  const ref = referenceNumbers(parsed);
  const all = data.sajdas();
  const out: NavMatch[] = [];
  for (const sajda of all) {
    let score: number | null = 0.5;
    if (ref?.secondary !== undefined) {
      score = sajda.surah === ref.primary && sajda.ayah === ref.secondary ? 1 : null;
    } else if (ref?.primary !== undefined) {
      score = sajda.surah === ref.primary ? 1 : null;
    }
    if (score === null) continue;
    out.push({
      id: `sajda:${sajda.surah}:${sajda.ayah}`,
      score,
      target: {
        kind: "sajda",
        surah: sajda.surah,
        ayah: sajda.ayah,
        index: sajda.index,
        sajdaKind: sajda.kind,
      },
    });
  }
  return out;
}

export interface SplitPlace {
  readonly place: "meccan" | "medinan" | null;
  readonly text: string;
}

export function splitPlaceToken(raw: string): SplitPlace {
  const words = raw
    .trim()
    .split(/\s+/)
    .filter((word) => word.length > 0);
  let place: "meccan" | "medinan" | null = null;
  const kept: string[] = [];
  for (const word of words) {
    let candidate: "meccan" | "medinan" | null = null;
    if (place === null) candidate = placeForAlias(word.toLowerCase());
    if (candidate !== null) place = candidate;
    else kept.push(word);
  }
  return { place, text: kept.join(" ") };
}

export function isNavCandidate(raw: string): boolean {
  const parsed = parseQuery(raw);
  if (parsed.text.length < 2) return false;
  return parsed.numbers.length > 0 || hasKeyword(parsed, QURAN_ALIASES);
}

function rankAndCap(matches: readonly NavMatch[], limit: number): NavMatch[] {
  const indexed = matches.map((match, index) => ({ match, index }));
  indexed.sort((a, b) => b.match.score - a.match.score || a.index - b.index);
  return indexed.slice(0, limit).map(({ match }) => match);
}

function matchKeywordNav(
  data: QuranData,
  parsed: ReturnType<typeof parseQuery>,
  ref: ReturnType<typeof referenceNumbers>,
  range: ReturnType<typeof rangeNumbers>,
  out: NavMatch[],
): boolean {
  if (hasKeyword(parsed, SAJDA_ALIASES)) {
    out.push(...matchSajdas(data, parsed));
    return true;
  }
  if (hasKeyword(parsed, JUZ_ALIASES)) {
    if (ref?.primary !== undefined) pushJuz(out, ref.primary, 1);
    const nickname = juzKeywordFor(residualText(parsed, QURAN_ALIASES));
    if (nickname) pushJuz(out, nickname[1], 0.8);
    return true;
  }
  if (hasKeyword(parsed, PAGE_ALIASES)) {
    if (ref?.primary !== undefined) pushPage(out, ref.primary, 1);
    return true;
  }
  if (!hasKeyword(parsed, SURAH_ALIASES)) return false;
  if (range) pushAyahRange(out, data, range);
  else if (ref?.secondary !== undefined) pushAyah(out, data, ref.primary, ref.secondary);
  else if (ref?.primary !== undefined) pushSurah(out, data, ref.primary, 1);
  return true;
}

export function matchNav(data: QuranData, rawQuery: string, limit = 12): NavMatch[] {
  const parsed = parseQuery(rawQuery);
  if (parsed.isEmpty) return [];
  const ref = referenceNumbers(parsed);
  const range = rangeNumbers(parsed);
  const out: NavMatch[] = [];

  if (matchKeywordNav(data, parsed, ref, range, out)) return rankAndCap(out, limit);

  if (range) {
    pushAyahRange(out, data, range);
    return rankAndCap(out, limit);
  }
  if (ref?.secondary !== undefined) {
    pushAyah(out, data, ref.primary, ref.secondary);
    return rankAndCap(out, limit);
  }
  if (ref?.primary !== undefined && isBareNumber(parsed)) {
    pushSurah(out, data, ref.primary, 1);
    pushJuz(out, ref.primary, 0.9);
    pushPage(out, ref.primary, 0.8);
    return rankAndCap(out, limit);
  }

  const nickname = juzKeywordFor(residualText(parsed, QURAN_ALIASES));
  if (nickname) pushJuz(out, nickname[1], 0.8);

  const { place } = splitPlaceToken(parsed.text);
  if (place !== null) {
    const surahCount = data.surahs.filter((surah) => surah.place === place).length;
    out.push({ id: `place:${place}`, score: 0.85, target: { kind: "place", place, surahCount } });
  }

  return rankAndCap(out, limit);
}
