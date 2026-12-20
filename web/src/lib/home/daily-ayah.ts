import { QURAN } from "#lib/config/site.js";
import { fetchJsonWithTimeout } from "#lib/quran/fetch.js";
import { unwrapEnvelope } from "#lib/quran/wire.js";
import { asNumber, asObject, asString } from "#lib/storage/index.js";

export interface DailyAyah {
  readonly surah: number;
  readonly ayah: number;
  readonly text: string;
}

function decodeDailyAyah(raw: unknown): DailyAyah | null {
  const body = asObject(unwrapEnvelope(raw));
  if (!body) return null;
  const ayah = asObject(body.ayah);
  const surah = ayah === undefined ? undefined : asNumber(ayah.surah, 1, 114);
  const num = ayah === undefined ? undefined : asNumber(ayah.ayah, 1, 286);
  const text = ayah === undefined ? undefined : asString(ayah.text);
  if (surah === undefined || num === undefined || text === undefined || text.length === 0) return null;
  return { surah, ayah: num, text };
}

const DAILY_K = 1103;
const DAILY_C = 4177;
const DAILY_VERSE_COUNT = 6236;
const DAY_MS = 86_400_000;

export function utcDateKey(now: Date): string {
  return now.toISOString().slice(0, 10);
}

export function secondsUntilUtcMidnight(now: Date): number {
  const nextMidnight = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1);
  return Math.max(1, Math.ceil((nextMidnight - now.getTime()) / 1000));
}

export function dailyGlobalIndex(utcDate: string): number {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(utcDate);
  if (!match) throw new RangeError(`daily ayah date must be YYYY-MM-DD: ${utcDate}`);
  const [, year, month, day] = match;
  const days = Math.round((Date.UTC(Number(year), Number(month) - 1, Number(day)) - Date.UTC(1970, 0, 1)) / DAY_MS);
  const slot = (((days * DAILY_K + DAILY_C) % DAILY_VERSE_COUNT) + DAILY_VERSE_COUNT) % DAILY_VERSE_COUNT;
  return slot + 1;
}

export async function fetchDailyAyah(signal?: AbortSignal): Promise<DailyAyah | null> {
  if (!QURAN.apiBase) return null;
  try {
    const body = await fetchJsonWithTimeout(`${QURAN.apiBase}/random`, {
      headers: { accept: "application/json" },
      signal,
    });
    return decodeDailyAyah(body);
  } catch {
    return null;
  }
}
