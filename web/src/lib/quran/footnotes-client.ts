import { QURAN } from "#lib/config/site.js";

import { fetchJsonWithTimeout, type JsonDocument, MalformedDataError } from "./fetch";
import { unwrapEnvelope } from "./wire";

export type SurahFootnotes = ReadonlyMap<number, ReadonlyMap<string, string>>;

const cache = new Map<string, Promise<SurahFootnotes>>();

function decode(body: JsonDocument): SurahFootnotes {
  const payload = unwrapEnvelope(body) as { notes?: unknown } | null;
  if (!Array.isArray(payload?.notes)) throw new MalformedDataError("malformed footnotes");
  const notes = new Map<number, Map<string, string>>();
  for (const note of payload.notes as { ayah?: unknown; marker?: unknown; text?: unknown }[]) {
    const { ayah, marker, text } = note;
    if (typeof ayah !== "number" || typeof marker !== "string" || typeof text !== "string") {
      throw new MalformedDataError("malformed footnote");
    }
    const verse = notes.get(ayah) ?? new Map<string, string>();
    notes.set(ayah, verse.set(marker, text));
  }
  return notes;
}

async function fetchSurah(translationId: string, surah: number): Promise<SurahFootnotes> {
  if (!QURAN.apiBase) throw new Error("quran api base not configured (PUBLIC_QURAN_API_BASE)");
  const url = `${QURAN.apiBase}/footnotes/${encodeURIComponent(translationId)}/${surah}`;
  return decode(await fetchJsonWithTimeout(url, { headers: { accept: "application/json" }, timeout: 10_000 }));
}

export function loadFootnotes(translationId: string, surah: number): Promise<SurahFootnotes> {
  const key = `${translationId}/${surah}`;
  const cached = cache.get(key);
  if (cached !== undefined) return cached;
  const request = fetchSurah(translationId, surah).catch((error: unknown) => {
    cache.delete(key);
    throw error;
  });
  cache.set(key, request);
  return request;
}
