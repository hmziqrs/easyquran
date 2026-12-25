import { SvelteMap } from "svelte/reactivity";

import type { SurahFootnotes } from "#lib/quran/footnotes-client.js";

const loaded = new SvelteMap<string, SurahFootnotes>();

export function surahNotes(translationId: string, surah: number): SurahFootnotes | undefined {
  return loaded.get(`${translationId}/${surah}`);
}

export async function loadSurahNotes(translationId: string, surah: number): Promise<void> {
  const { loadFootnotes } = await import("#lib/quran/footnotes-client.js");
  loaded.set(`${translationId}/${surah}`, await loadFootnotes(translationId, surah));
}
