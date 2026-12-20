import { QuranScript } from "#lib/data/quran-types.js";

import type { WordSource } from "./types.ts";

export function wordSourceFor(script: QuranScript, sources: readonly WordSource[]): WordSource | undefined {
  if (script !== QuranScript.Uthmani && script !== QuranScript.SimpleClean) return undefined;
  return sources[0];
}
