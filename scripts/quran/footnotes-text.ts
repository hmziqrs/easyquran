export interface Note {
  readonly marker: string;
  readonly text: string;
}

const NAMED_ENTITIES: Readonly<Record<string, string>> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: " ",
  ndash: "–",
  mdash: "—",
  lsquo: "‘",
  rsquo: "’",
  sbquo: "‚",
  ldquo: "“",
  rdquo: "”",
  bdquo: "„",
  laquo: "«",
  raquo: "»",
  hellip: "…",
  shy: "",
  zwj: "\u200D",
  zwnj: "\u200C",
  lrm: "\u200E",
  rlm: "\u200F",
};

function decodeEntity(entity: string, name: string): string {
  if (!name.startsWith("#")) return NAMED_ENTITIES[name] ?? entity;
  const hex = name[1] === "x" || name[1] === "X";
  const code = Number.parseInt(name.slice(hex ? 2 : 1), hex ? 16 : 10);
  if (!Number.isInteger(code) || code > 0x10ffff) return entity;
  return String.fromCodePoint(code);
}

export function plainText(source: string): string {
  return source
    .replace(/\r\n?/g, "\n")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<\s*br\s*\/?\s*>|<\s*\/\s*(?:p|div|li|h[1-6])\s*>/gi, "\n")
    .replace(/<\/?[a-zA-Z][^<>]*>/g, "")
    .replace(/&(#[xX]?[0-9a-fA-F]+|[a-zA-Z]+);/g, decodeEntity)
    .replace(/[^\S\n]*\n\s*/g, "\n")
    .replace(/[^\S\n]+/g, " ")
    .trim();
}

export function hasWords(text: string): boolean {
  return /[\p{L}\p{N}]/u.test(text);
}

export function qulMarkers(verse: string): readonly string[] {
  return Array.from(verse.matchAll(/foot_note\s*=\s*["']?(\d+)/g), (match) => match[1] as string);
}

const DIGIT = "[0-9٠-٩۰-۹]";
const NUMBER = `(${DIGIT}{1,4})`;

export function asciiDigits(value: string): string {
  return value.replace(/[٠-٩۰-۹]/g, (digit) => String(digit.charCodeAt(0) & 0xf));
}

export function bracketMarkers(verse: string): readonly string[] {
  const found = verse.matchAll(new RegExp(`\\[\\s*(${DIGIT}+)\\s*\\]`, "g"));
  return [...new Set(Array.from(found, (match) => asciiDigits(match[1] as string)))];
}

interface Boundary {
  readonly marker: string;
  readonly start: number;
  readonly body: number;
  readonly lineStart: boolean;
}

function boundaries(footnotes: string, pattern: string): readonly Boundary[] {
  return Array.from(footnotes.matchAll(new RegExp(pattern, "g")), (match) => ({
    marker: asciiDigits(match[1] as string),
    start: match.index,
    body: match.index + match[0].length,
    lineStart: /(?:^|\n)[\s*]*$/.test(footnotes.slice(0, match.index)),
  }));
}

const BRACKET = `\\*?\\[\\s*${NUMBER}\\s*\\][\\s\\-–.:)]*`;

function chooseBracketed(
  markers: readonly string[],
  candidates: readonly Boundary[],
): readonly Boundary[] {
  const chosen: Boundary[] = [];
  let after = 0;
  for (const marker of markers) {
    const own = candidates.filter((candidate) => candidate.marker === marker);
    const pick =
      own.find((candidate) => candidate.lineStart) ??
      own.find((candidate) => candidate.start >= after);
    if (!pick) continue;
    chosen.push(pick);
    after = pick.body;
  }
  const extras = candidates.filter(
    (candidate) => candidate.lineStart && !markers.includes(candidate.marker),
  );
  return [...chosen, ...extras].sort((left, right) => left.start - right.start);
}

interface NumberStyle {
  readonly pattern: string;
  readonly bare: boolean;
}

const NUMBER_STYLES: readonly NumberStyle[] = [
  { pattern: `\\{\\s*${NUMBER}\\s*\\}\\s*`, bare: false },
  { pattern: `\\(\\s*${NUMBER}\\s*\\)\\s*`, bare: false },
  { pattern: `\\*?(?<!${DIGIT})${NUMBER}\\s*\\)\\s*`, bare: false },
  { pattern: `\\*?(?<!${DIGIT})${NUMBER}\\s*[.\\-–:](?!${DIGIT})\\s*`, bare: false },
  { pattern: `(?<!${DIGIT})${NUMBER}\\s+`, bare: true },
];

function numberedBoundaries(verse: string, footnotes: string): readonly Boundary[] {
  const inVerse = new Set(
    Array.from(verse.matchAll(new RegExp(`${DIGIT}+`, "g")), (match) => asciiDigits(match[0])),
  );
  for (const style of NUMBER_STYLES) {
    const [first, ...rest] = boundaries(footnotes, style.pattern);
    if (!first || !/^[\s*]*$/.test(footnotes.slice(0, first.start))) continue;
    if (style.bare && !inVerse.has(first.marker)) continue;
    const chosen = [first];
    let previous = Number(first.marker);
    for (const candidate of rest) {
      const before = footnotes.slice(0, candidate.start);
      const separated = style.bare ? /[.!?۔।。)]\s+$/.test(before) : /\s$/.test(before);
      const follows = Number(candidate.marker) > previous && inVerse.has(candidate.marker);
      if (!follows || !(candidate.lineStart || separated)) continue;
      chosen.push(candidate);
      previous = Number(candidate.marker);
    }
    return chosen;
  }
  return [];
}

function sliceNotes(footnotes: string, chosen: readonly Boundary[]): readonly Note[] {
  const preamble = { marker: "", text: plainText(footnotes.slice(0, chosen[0]?.start)) };
  const numbered = chosen.map((boundary, index) => ({
    marker: boundary.marker,
    text: plainText(footnotes.slice(boundary.body, chosen[index + 1]?.start)),
  }));
  return [preamble, ...numbered];
}

function mergeByMarker(notes: readonly Note[]): readonly Note[] {
  const merged = new Map<string, string>();
  for (const { marker, text } of notes) {
    if (!hasWords(text)) continue;
    const earlier = merged.get(marker);
    merged.set(marker, earlier ? `${earlier}\n${text}` : text);
  }
  return Array.from(merged, ([marker, text]) => ({ marker, text }));
}

export function quranEncNotes(verse: string, footnotes: string): readonly Note[] {
  const source = footnotes.trim();
  if (source === "") return [];
  const markers = bracketMarkers(verse);
  let chosen = chooseBracketed(markers, boundaries(source, BRACKET));
  if (chosen.length === 0) chosen = numberedBoundaries(verse, source);
  if (chosen.length > 0) return mergeByMarker(sliceNotes(source, chosen));
  const [only = ""] = markers.length === 1 ? markers : [];
  return mergeByMarker([{ marker: only, text: plainText(source) }]);
}
