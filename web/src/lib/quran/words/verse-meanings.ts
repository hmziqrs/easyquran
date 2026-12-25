import type { WordEntry } from "./types.ts";

interface Token {
  readonly token: number;
  readonly arabic: string;
}

export function verseMeanings(
  tokens: readonly Token[],
  entryAt: (word: number) => WordEntry | undefined,
): ReadonlyMap<number, string> | undefined {
  const meanings = new Map<number, string>();
  for (const { token, arabic } of tokens) {
    const entry = entryAt(token);
    if (entry?.arabic !== arabic) return undefined;
    meanings.set(token, entry.meaning);
  }
  return meanings;
}
