export interface Highlight {
  start: number;
  end: number;
}

export interface TextPiece {
  text: string;
  lit: boolean;
}

function utf8Length(codePoint: number): number {
  if (codePoint < 0x80) return 1;
  if (codePoint < 0x800) return 2;
  if (codePoint < 0x10000) return 3;
  return 4;
}

function byteIndexMap(text: string): Map<number, number> {
  const map = new Map<number, number>();
  let byte = 0;
  let index = 0;
  for (const char of text) {
    map.set(byte, index);
    byte += utf8Length(char.codePointAt(0) ?? 0);
    index += char.length;
  }
  map.set(byte, index);
  return map;
}

export function highlightPieces(text: string, highlights: readonly Highlight[]): TextPiece[] {
  if (highlights.length === 0) return [{ text, lit: false }];
  const toIndex = byteIndexMap(text);
  const pieces: TextPiece[] = [];
  let cursor = 0;
  const ordered = [...highlights].sort((a, b) => a.start - b.start);
  for (const span of ordered) {
    const start = toIndex.get(span.start);
    const end = toIndex.get(span.end);
    if (start === undefined || end === undefined || start < cursor || end <= start) continue;
    if (start > cursor) pieces.push({ text: text.slice(cursor, start), lit: false });
    pieces.push({ text: text.slice(start, end), lit: true });
    cursor = end;
  }
  if (cursor < text.length) pieces.push({ text: text.slice(cursor), lit: false });
  return pieces;
}
