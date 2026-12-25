import type { WordRow } from "./meaning-sources.ts";
import { sliceWords } from "./tokens.ts";

export interface SourceWord {
  readonly arabic: string;
  readonly meaning: string;
}

export interface VerseAlignment {
  readonly rows: readonly WordRow[];
  readonly split: number;
  readonly merged: number;
  readonly unmatched: readonly string[];
}

interface ReaderToken {
  readonly token: number;
  readonly arabic: string;
}

export function skeleton(word: string): string {
  return word
    .normalize("NFD")
    .replace(/\u0649(?=\p{M}*\u0670)/gu, "")
    .replace(/[^\p{Lo}]/gu, "")
    .replace(/[\u0621\u0627\u0671]/gu, "")
    .replace(/[\u0649\u064A\u0626\u06CC]/gu, "\u064A")
    .replace(/\u0624/gu, "\u0648");
}

export function lexicalTokens(text: string): readonly ReaderToken[] {
  return sliceWords(text).flatMap((slice) => {
    if (slice.word === null || !/\p{Lo}/u.test(slice.text)) return [];
    return [{ token: slice.word, arabic: slice.text }];
  });
}

interface Group {
  readonly readers: number;
  readonly words: number;
}

function matchGroup(tokens: readonly ReaderToken[], words: readonly SourceWord[]): Group | null {
  let readers = 1;
  let count = 1;
  while (readers <= tokens.length && count <= words.length) {
    const left = skeleton(
      tokens
        .slice(0, readers)
        .map((t) => t.arabic)
        .join(""),
    );
    const right = skeleton(
      words
        .slice(0, count)
        .map((w) => w.arabic)
        .join(""),
    );
    if (left === right) return { readers, words: count };
    if (right.startsWith(left)) readers += 1;
    else if (left.startsWith(right)) count += 1;
    else return null;
  }
  return null;
}

function nextAnchor(tokens: readonly ReaderToken[], words: readonly SourceWord[]): Group {
  for (let distance = 1; distance <= 4; distance += 1) {
    for (let readers = 0; readers <= distance; readers += 1) {
      const count = distance - readers;
      if (matchGroup(tokens.slice(readers), words.slice(count)) !== null) return { readers, words: count };
    }
  }
  return { readers: tokens.length, words: words.length };
}

export function alignVerse(text: string, words: readonly SourceWord[]): VerseAlignment {
  let tokens = lexicalTokens(text);
  let rest = words;
  const rows: WordRow[] = [];
  const unmatched: string[] = [];
  let split = 0;
  let merged = 0;
  while (tokens.length > 0) {
    const group = matchGroup(tokens, rest);
    if (group === null) {
      const skip = nextAnchor(tokens, rest);
      for (const token of tokens.slice(0, skip.readers)) {
        rows.push([token.token, token.arabic, ""]);
        unmatched.push(token.arabic);
      }
      unmatched.push(...rest.slice(0, skip.words).map((word) => `source:${word.arabic}`));
      tokens = tokens.slice(skip.readers);
      rest = rest.slice(skip.words);
      continue;
    }
    const meaning = rest
      .slice(0, group.words)
      .map((word) => word.meaning)
      .filter(Boolean)
      .join(" ");
    tokens.slice(0, group.readers).forEach((token, index) => {
      rows.push([token.token, token.arabic, index === 0 ? meaning : ""]);
    });
    if (group.readers > 1) split += 1;
    if (group.words > 1) merged += 1;
    tokens = tokens.slice(group.readers);
    rest = rest.slice(group.words);
  }
  unmatched.push(...rest.map((word) => `source:${word.arabic}`));
  return { rows, split, merged, unmatched };
}
