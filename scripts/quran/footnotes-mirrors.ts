import { existsSync, readFileSync } from "node:fs";

import { plainText, qulMarkers } from "./footnotes-text.ts";
import { QUL_NOTES_MIRROR, type QulSource } from "./footnotes-sources.ts";

export function qulNotePages(): Map<string, string> {
  const pages = new Map<string, string>();
  if (!existsSync(QUL_NOTES_MIRROR)) return pages;
  for (const line of readFileSync(QUL_NOTES_MIRROR, "utf8").split("\n")) {
    if (!line) continue;
    const { id, body } = JSON.parse(line) as { id: string; body: string };
    pages.set(id, body);
  }
  return pages;
}

export function qulPageText(id: string, body: string): string {
  if (body === "") return "";
  const match =
    /^\s*<div id=title>\s*(\d+)\s*<\/div>\s*<div id="body">\s*<div class="p-6[^"]*">\s*<div>\s*<\/div>\s*<div>([\s\S]*)<\/div>\s*<\/div>\s*<\/div>\s*$/.exec(
      body,
    );
  if (!match || match[1] !== id) throw new Error(`unexpected QUL footnote page for ${id}`);
  return plainText(match[2] as string);
}

export function qulNoteIds(sources: readonly QulSource[]): string[] {
  const ids = new Set(
    sources.flatMap((source) => source.verses.flatMap((verse) => qulMarkers(verse.text))),
  );
  return [...ids].sort((left, right) => Number(left) - Number(right));
}
