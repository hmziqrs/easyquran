import { hasFootnotes } from "#lib/data/footnotes.js";

export const TAFSIR_TRANSLATION_IDS: ReadonlySet<string> = new Set(["ar.jalalayn", "ar.muyassar", "id.jalalayn"]);

export function isTafsirTranslation(id: string): boolean {
  return TAFSIR_TRANSLATION_IDS.has(id);
}

export interface TranslationSegment {
  readonly text: string;
  readonly underline: boolean;
  readonly strong: boolean;
  readonly italic: boolean;
  readonly sup: boolean;
  readonly note: string | null;
}

// why: QUL's export wraps some digits of a foot_note id in a second tag, e.g. foot_note=33<sup foot_note=1>2</sup>3.
const BROKEN_NOTE_TAG =
  /<sup\s+foot_note=((?:\d|<sup\s+foot_note=\d+>\d+<\/sup>)*<sup\s+foot_note=\d+>\d+<\/sup>\d*)>/giu;
const DOUBLED_NOTE_TAG = /(<sup\s+foot_note=\d+>)<sup\s+foot_note=\d+>(\d*)(<\/sup>)<\/sup>/giu;
const TOKEN =
  /<sup\s+foot_note=["']?(\d+)["']?\s*>([^<]*)<\/sup\s*>|<(\/?)(sup|small|span|strong|br|a|u|b|i)(?=[\s/>])[^<>]*>|\[\s*([0-9٠-٩۰-۹]+)\s*\]/giu;
const PUNCTUATION_OR_SPACE = /^(?:$|[\s.,;:!?)\]،؛؟。、，」』”’»])/u;

const MARK_BY_TAG: Readonly<Record<string, "underline" | "strong" | "italic" | "sup">> = {
  u: "underline",
  b: "strong",
  strong: "strong",
  i: "italic",
  sup: "sup",
};

function firstNonEmpty(value: string | undefined, fallback: string): string {
  if (value === undefined || value === "") return fallback;
  return value;
}

function repairNoteTag(_tag: string, brokenId: string): string {
  return `<sup foot_note=${brokenId.replaceAll(/<[^>]*>/gu, "")}>`;
}

function repairNoteTags(text: string): string {
  const repaired = text.replaceAll(DOUBLED_NOTE_TAG, "$1$2$3").replaceAll(BROKEN_NOTE_TAG, repairNoteTag);
  return repaired === text ? text : repairNoteTags(repaired);
}

function asciiDigits(digits: string): string {
  return digits.replaceAll(/[٠-٩۰-۹]/gu, (digit) => String(digit.charCodeAt(0) % 16));
}

function bracketsAreNotes(sourceId: string | null | undefined): boolean {
  return sourceId?.startsWith("quranenc.") === true && hasFootnotes(sourceId);
}

function plainSegment(text: string): TranslationSegment {
  return { text, underline: false, strong: false, italic: false, sup: false, note: null };
}

export function hasTransliterationMarks(text: string): boolean {
  return /<[ub]>/iu.test(text);
}

export function parseTranslationSegments(text: string, sourceId?: string | null): readonly TranslationSegment[] {
  const brackets = text.includes("[") && bracketsAreNotes(sourceId);
  if (!text.includes("<") && !brackets) return [plainSegment(text)];
  const source = repairNoteTags(text);
  const segments: TranslationSegment[] = [];
  const marks = { underline: false, strong: false, italic: false, sup: false };
  let cursor = 0;

  function push(chunk: string, note: string | null = null): void {
    if (chunk.length > 0 || note !== null) segments.push({ ...marks, text: chunk, note });
  }

  for (const match of source.matchAll(TOKEN)) {
    const [token, footnote, label, slash, tag, bracket] = match;
    if (bracket !== undefined && !brackets) continue;
    push(source.slice(cursor, match.index));
    cursor = match.index + token.length;
    if (footnote !== undefined) {
      push(firstNonEmpty(label?.trim(), footnote), footnote);
      continue;
    }
    if (bracket !== undefined) {
      const marker = String(Number(asciiDigits(bracket)));
      push(marker, marker);
      continue;
    }
    const mark = MARK_BY_TAG[tag?.toLowerCase() ?? ""];
    if (mark !== undefined) marks[mark] = slash !== "/";
    else if (tag?.toLowerCase() === "br") push(" ");
  }
  push(source.slice(cursor));
  return segments;
}

export function plainTranslationText(text: string, sourceId?: string | null): string {
  if (!text.includes("<") && !(text.includes("[") && bracketsAreNotes(sourceId))) return text;
  let out = "";
  let removed = false;
  for (const segment of parseTranslationSegments(text, sourceId)) {
    if (segment.note !== null || segment.sup) {
      removed = true;
      continue;
    }
    let chunk = segment.text;
    if (removed) {
      if (out === "" || /\s$/u.test(out)) chunk = chunk.trimStart();
      if (PUNCTUATION_OR_SPACE.test(chunk)) out = out.trimEnd();
      removed = false;
    }
    out += chunk;
  }
  return removed ? out.trimEnd() : out.replace(/\s+$/u, "");
}
