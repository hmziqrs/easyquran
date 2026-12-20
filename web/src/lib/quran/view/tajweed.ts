import { QuranScript, type QuranScript as QuranScriptValue } from "../../data/quran-types.ts";

export type TajweedRuleLetter =
  | "h"
  | "s"
  | "l"
  | "n"
  | "p"
  | "m"
  | "q"
  | "o"
  | "c"
  | "f"
  | "w"
  | "i"
  | "a"
  | "u"
  | "d"
  | "b"
  | "g";

const RULE_COLORS: Readonly<Record<TajweedRuleLetter, string>> = Object.freeze({
  h: "#9e9e9e",
  s: "#9e9e9e",
  l: "#9e9e9e",
  n: "#537fff",
  p: "#4050ff",
  m: "#000ebc",
  o: "#2144c1",
  q: "#dd0008",
  c: "#d500b7",
  f: "#9400a8",
  w: "#c20067",
  i: "#26bffd",
  a: "#169200",
  u: "#169200",
  d: "#a1a1a1",
  b: "#a1a1a1",
  g: "#ff7e1e",
});

function isRuleLetter(value: string): value is TajweedRuleLetter {
  return value in RULE_COLORS;
}

export function tajweedRuleColor(rule: TajweedRuleLetter): string {
  return RULE_COLORS[rule];
}

export interface TajweedSegment {
  readonly text: string;
  readonly rule: TajweedRuleLetter | null;
}

interface ScanCursor {
  index: number;
}

function takeOpener(text: string, cursor: ScanCursor): { rule: TajweedRuleLetter; bodyStart: number } | null {
  const letter = text[cursor.index + 1];
  if (letter === undefined || !isRuleLetter(letter)) return null;
  let bodyStart = cursor.index + 2;
  if (text[bodyStart] === ":") {
    const digitStart = bodyStart + 1;
    let digitEnd = digitStart;
    while (digitEnd < text.length && (text[digitEnd] ?? "") >= "0" && (text[digitEnd] ?? "") <= "9") digitEnd += 1;
    if (digitEnd === digitStart || text[digitEnd] !== "[") return null;
    bodyStart = digitEnd + 1;
  } else if (text[bodyStart] === "[") {
    bodyStart += 1;
  } else {
    return null;
  }
  return { rule: letter, bodyStart };
}

const BARE_ARABIC_GROUP = /^[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF\u200C\uFD70-\uFDFF\uFE70-\uFEFF\u200D]+$/u;

function isBareArabicGroup(text: string, open: number, close: number): boolean {
  if (close === -1 || close === open + 1) return false;
  const body = text.slice(open + 1, close);
  return !body.includes("[") && BARE_ARABIC_GROUP.test(body);
}

function coalescePlain(segments: readonly TajweedSegment[]): readonly TajweedSegment[] {
  const out: TajweedSegment[] = [];
  for (const segment of segments) {
    const last = out[out.length - 1];
    if (segment.rule === null && last?.rule === null)
      out[out.length - 1] = { text: last.text + segment.text, rule: null };
    else out.push(segment);
  }
  return out;
}

function parseBody(
  text: string,
  cursor: ScanCursor,
  segments: TajweedSegment[],
  groupRule: TajweedRuleLetter | null,
): void {
  let plain = "";
  const flush = (): void => {
    if (plain !== "") {
      segments.push({ text: plain, rule: groupRule });
      plain = "";
    }
  };
  while (cursor.index < text.length) {
    const ch = text[cursor.index];
    if (ch !== "[" && ch !== "]") {
      plain += ch;
      cursor.index += 1;
      continue;
    }
    if (ch === "]") {
      if (groupRule === null) {
        plain += "]";
        cursor.index += 1;
        continue;
      }
      flush();
      cursor.index += 1;
      return;
    }
    const opener = takeOpener(text, cursor);
    if (opener === null) {
      const bareClose = text.indexOf("]", cursor.index + 1);
      if (isBareArabicGroup(text, cursor.index, bareClose)) {
        plain += text.slice(cursor.index + 1, bareClose);
        cursor.index = bareClose + 1;
        continue;
      }
      plain += "[";
      cursor.index += 1;
      continue;
    }
    if (opener.bodyStart >= text.length) {
      plain += text.slice(cursor.index, opener.bodyStart);
      cursor.index = opener.bodyStart;
      continue;
    }
    flush();
    cursor.index = opener.bodyStart;
    parseBody(text, cursor, segments, opener.rule);
  }
  flush();
}

export function parseTajweedSegments(text: string): readonly TajweedSegment[] {
  if (!text.includes("[")) return [{ text, rule: null }];
  const segments: TajweedSegment[] = [];
  parseBody(text, { index: 0 }, segments, null);
  return coalescePlain(segments);
}

export function stripTajweedMarkup(text: string): string {
  if (!text.includes("[")) return text;
  let out = "";
  for (const segment of parseTajweedSegments(text)) out += segment.text;
  return out;
}

export function isTajweedScript(script: QuranScriptValue): boolean {
  return script === QuranScript.Tajweed;
}
