export interface TranslationSearchFields {
  readonly name: string;
  readonly translator: string | null;
  readonly language: string;
  readonly languageCode: string;
  readonly country: string;
  readonly autonym: string | null;
}

function normalize(value: string): string {
  return value
    .toLowerCase()
    .normalize("NFD")
    .replace(/\p{Mark}/gu, "");
}

function words(value: string): string[] {
  return normalize(value)
    .split(/[\s'’-]+/)
    .filter(Boolean);
}

const SPELLING_ALIASES: ReadonlyArray<readonly [string, string]> = [
  ["sahih", "saheeh"],
  ["pickthall", "pickthal"],
];

function isAliasOf(token: string, word: string): boolean {
  return SPELLING_ALIASES.some(([a, b]) => (token === a && word === b) || (token === b && word === a));
}

function editDistance(a: string, b: string): number {
  if (Math.abs(a.length - b.length) > 1) return 2;
  let prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i += 1) {
    const curr = [i];
    for (let j = 1; j <= b.length; j += 1) {
      const diag = prev[j - 1] ?? i;
      const up = prev[j] ?? i;
      const left = curr[j - 1] ?? i;
      const substitution = diag + (a[i - 1] === b[j - 1] ? 0 : 1);
      curr[j] = Math.min(up + 1, left + 1, substitution);
    }
    prev = curr;
  }
  return prev[b.length] ?? 2;
}

function tokenHitsWord(token: string, word: string): boolean {
  if (word.includes(token)) return true;
  if (isAliasOf(token, word)) return true;
  if (token.length < 4) return false;
  return editDistance(token, word) <= 1;
}

function tokenHitsField(token: string, fieldWords: string[]): boolean {
  return fieldWords.some((word) => tokenHitsWord(token, word));
}

export function translationTokenMatches(token: string, fields: TranslationSearchFields): boolean {
  const t = normalize(token);
  if (!t) return true;
  const fieldWords = [
    words(fields.name),
    fields.translator === null ? [] : words(fields.translator),
    words(fields.language),
    words(fields.languageCode),
    fields.country === "" ? [] : words(fields.country),
    fields.autonym === null ? [] : words(fields.autonym),
  ];
  return fieldWords.some((fw) => tokenHitsField(t, fw));
}

export function translationMatchesQuery(query: string, fields: TranslationSearchFields): boolean {
  const tokens = normalize(query).split(/\s+/).filter(Boolean);
  return tokens.every((token) => translationTokenMatches(token, fields));
}
