import { translitKey, type TranslitKey } from "#lib/quran/search/translit.js";

export { JUZ_KEYWORDS, JUZ_KEYWORD_BY_KEY, juzKeywordFor } from "#lib/search/nav/juz-nicknames.js";

export const SURAH_KEYWORDS: readonly (readonly [alias: string, surahNum: number])[] = [
  ["tabarak", 67],
  ["tbarak", 67],
  ["yaroiatak", 75],
];

function buildSurahKeywordMap(): ReadonlyMap<string, number> {
  const map = new Map<string, number>();
  for (const [alias, surahNum] of SURAH_KEYWORDS) {
    const key = translitKey(alias);
    const existing = map.get(key);
    if (existing !== undefined && existing !== surahNum) {
      throw new Error(
        `SURAH_KEYWORDS alias "${alias}" folds to "${key}", already claimed by ${existing} (wanted ${surahNum})`,
      );
    }
    map.set(key, surahNum);
  }
  return map;
}

export const SURAH_KEYWORD_BY_KEY: ReadonlyMap<string, number> = buildSurahKeywordMap();

const NO_KEYS: readonly TranslitKey[] = [];
const surahAliasesByNum = new Map<number, TranslitKey[]>();
for (const [alias, surahNum] of SURAH_KEYWORDS) {
  const keys = surahAliasesByNum.get(surahNum) ?? [];
  keys.push({ key: translitKey(alias), kind: "alias" });
  surahAliasesByNum.set(surahNum, keys);
}
for (const keys of surahAliasesByNum.values()) Object.freeze(keys);

export function surahAliasKeys(surahNum: number): readonly TranslitKey[] {
  return surahAliasesByNum.get(surahNum) ?? NO_KEYS;
}
