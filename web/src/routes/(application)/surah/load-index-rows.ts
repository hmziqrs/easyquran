import { loadQuranData } from "#lib/data/quran-data-client.js";
import type { QuranData } from "#lib/data/quran-data.js";

export async function loadIndexRows<Row>(
  fetcher: (url: string) => Promise<Response>,
  url: string,
  build: (quran: QuranData) => Row[],
): Promise<Row[]> {
  try {
    const response = await fetcher(url);
    if (response.ok) return (await response.json()) as Row[];
  } catch {}
  return build(await loadQuranData());
}
