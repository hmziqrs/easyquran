import { normalizeArabic } from "#lib/quran/search/normalize.js";

export interface ParsedQuery {
  text: string;
  lower: string;
  keyword: string | null;
  afterKeyword: string;
  numbers: readonly number[];
  arabic: string;
  isEmpty: boolean;
}

const LEADING_WORD = /^([\p{L}][\p{L}'’-]*)/u;

const DIGIT = "0-9٠-٩۰-۹";
const TRAILING_REF = new RegExp(
  `([${DIGIT}]{1,4})(?:\\s*[:.\\-\\s]\\s*([${DIGIT}]{1,4}))?` +
    `(?:\\s*-\\s*([${DIGIT}]{1,4})(?:\\s*:\\s*([${DIGIT}]{1,4}))?)?\\s*$`,
);
const BARE_NUMBER = new RegExp(`^[${DIGIT}]{1,4}$`);

export function foldDigits(text: string): string {
  return text.replace(/[٠-٩۰-۹]/g, (d) => {
    const code = d.codePointAt(0) ?? 0;
    const base = code >= 0x06f0 ? 0x06f0 : 0x0660;
    return String(code - base);
  });
}

export function parseQuery(raw: string): ParsedQuery {
  const text = raw.trim().replace(/\s+/g, " ");
  const lower = text.toLowerCase();
  const word = LEADING_WORD.exec(text)?.[1];
  const keyword = word ? word.toLowerCase() : null;
  const afterKeyword = word ? text.slice(word.length).trim() : text;

  const ref = TRAILING_REF.exec(text);
  const numbers: number[] = [];
  if (ref) {
    for (const group of ref.slice(1)) {
      if (group !== undefined) numbers.push(Number(foldDigits(group)));
    }
  }

  return {
    text,
    lower,
    keyword,
    afterKeyword,
    numbers: Object.freeze(numbers),
    arabic: normalizeArabic(text),
    isEmpty: text.length === 0,
  };
}

export function hasKeyword(parsed: ParsedQuery, aliases: readonly string[]): boolean {
  return parsed.keyword !== null && aliases.includes(parsed.keyword);
}

export function termsFor(parsed: ParsedQuery, aliases: readonly string[]): string {
  return hasKeyword(parsed, aliases) ? parsed.afterKeyword : parsed.text;
}

export function arabicTermsFor(parsed: ParsedQuery, aliases: readonly string[]): string {
  return hasKeyword(parsed, aliases) ? normalizeArabic(parsed.afterKeyword) : parsed.arabic;
}

export function stripTrailingRef(text: string): string {
  return text.replace(TRAILING_REF, "").trim();
}

export function referenceNumbers(parsed: ParsedQuery): { primary: number; secondary?: number } | null {
  const [primary, secondary] = parsed.numbers;
  if (primary === undefined) return null;
  return secondary === undefined ? { primary } : { primary, secondary };
}

export interface AyahRange {
  readonly startSurah: number;
  readonly startAyah: number;
  readonly endSurah: number;
  readonly endAyah: number;
}

export function rangeNumbers(parsed: ParsedQuery): AyahRange | null {
  const [startSurah, startAyah, end, endSecond] = parsed.numbers;
  if (startSurah === undefined || startAyah === undefined || end === undefined) return null;
  if (endSecond === undefined) {
    return { startSurah, startAyah, endSurah: startSurah, endAyah: end };
  }
  return { startSurah, startAyah, endSurah: end, endAyah: endSecond };
}

export function isBareNumber(parsed: ParsedQuery): boolean {
  return BARE_NUMBER.test(parsed.text);
}

export function residualText(parsed: ParsedQuery, aliases: readonly string[]): string {
  return stripTrailingRef(termsFor(parsed, aliases));
}
