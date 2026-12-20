export const TAFSIR_TRANSLATION_IDS: ReadonlySet<string> = new Set(["ar.jalalayn", "ar.muyassar", "id.jalalayn"]);

export function isTafsirTranslation(id: string): boolean {
  return TAFSIR_TRANSLATION_IDS.has(id);
}

export interface TransliterationSegment {
  readonly text: string;
  readonly underline: boolean;
  readonly strong: boolean;
}

const TRANSLIT_TAG = /<(\/?)([uUbB])>/gu;

export function parseTransliterationSegments(text: string): readonly TransliterationSegment[] {
  if (!text.includes("<")) return [{ text, underline: false, strong: false }];
  const segments: TransliterationSegment[] = [];
  let underline = false;
  let strong = false;
  let cursor = 0;
  for (const match of text.matchAll(TRANSLIT_TAG)) {
    const at = match.index;
    const chunk = text.slice(cursor, at);
    if (chunk.length > 0) segments.push({ text: chunk, underline, strong });
    cursor = at + match[0].length;
    const closing = match[1] === "/";
    if (match[2] === "u" || match[2] === "U") underline = !closing;
    else strong = !closing;
  }
  const tail = text.slice(cursor);
  if (tail.length > 0) segments.push({ text: tail, underline, strong });
  return segments;
}

export function stripTransliterationMarkup(text: string): string {
  return text.replaceAll(TRANSLIT_TAG, "");
}
