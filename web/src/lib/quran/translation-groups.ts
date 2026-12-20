export interface TranslationAuthorEntry {
  readonly id: string;
  readonly languageCode: string;
  readonly translator: string | null;
}

export function normalizedTranslatorKey(translator: string | null): string {
  if (translator === null) return "";
  return translator.trim().toLowerCase().replace(/\s+/g, " ");
}

export function translationAuthorKey(entry: TranslationAuthorEntry): string {
  const translator = normalizedTranslatorKey(entry.translator);
  if (translator !== "") return `${entry.languageCode} ${translator}`;
  return `${entry.languageCode} #id:${entry.id}`;
}

export interface TranslationAuthorGroup<T extends TranslationAuthorEntry> {
  readonly key: string;
  readonly variants: T[];
}

export function groupTranslationAuthors<T extends TranslationAuthorEntry>(
  entries: readonly T[],
): TranslationAuthorGroup<T>[] {
  const groups = new Map<string, T[]>();
  for (const entry of entries) {
    const key = translationAuthorKey(entry);
    const existing = groups.get(key);
    if (existing) existing.push(entry);
    else groups.set(key, [entry]);
  }
  return [...groups].map(([key, variants]) => ({ key, variants }));
}

export function translationProvenanceRank(id: string): number {
  if (id.startsWith("qul.")) return 2;
  if (id.startsWith("quranenc.")) return 1;
  return 0;
}
