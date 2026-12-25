import { clientQuranEnvironment } from "#lib/quran/client-environment.js";
import { QuranDataEnvironment } from "#lib/quran/environment.js";
import { enabledMeaningSources } from "#lib/quran/words/meaning-sources.js";
import type { MeaningSource } from "#lib/quran/words/types.js";
import { onStorageKey, readJSON, writeJSON } from "#lib/storage/safe-storage.js";

import { verseMetrics } from "./verse-metrics.svelte.js";

const KEY = "easyquran.word-by-word.v1";
const GLOSSED_LINE_HEIGHT = 3.4;
const PLAIN_LINE_HEIGHT = verseMetrics.arabicLineHeight;

interface Choice {
  on: boolean;
  sourceId: string;
}

export const WORD_LANGUAGES: readonly MeaningSource[] = enabledMeaningSources(
  clientQuranEnvironment() === QuranDataEnvironment.Production,
);

function stored(): Choice {
  const value = readJSON(KEY);
  const choice = { on: false, sourceId: WORD_LANGUAGES[0]?.id ?? "" };
  if (typeof value !== "object" || value === null || Array.isArray(value)) return choice;
  if (value.on === true) choice.on = true;
  const known = WORD_LANGUAGES.find((source) => source.id === value.sourceId);
  if (known !== undefined) choice.sourceId = known.id;
  return choice;
}

const choice = $state<Choice>(stored());

function apply(next: Choice): void {
  choice.on = next.on;
  choice.sourceId = next.sourceId;
  verseMetrics.arabicLineHeight = next.on ? GLOSSED_LINE_HEIGHT : PLAIN_LINE_HEIGHT;
}

apply(stored());
onStorageKey(KEY, () => apply(stored()));

export const wordByWord = {
  get on(): boolean {
    return choice.on;
  },
  get source(): MeaningSource | undefined {
    return WORD_LANGUAGES.find((source) => source.id === choice.sourceId);
  },
  setOn(on: boolean): void {
    apply({ on, sourceId: choice.sourceId });
    writeJSON(KEY, choice);
  },
  setSource(sourceId: string): void {
    apply({ on: choice.on, sourceId });
    writeJSON(KEY, choice);
  },
};
