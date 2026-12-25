import { SITE } from "#lib/config/site.js";
import type { RangePageData, SurahLocalPageData, SurahLink, SurahNormalization } from "#lib/data/quran-types.js";
import { surahMeta, QuranScript } from "#lib/data/quran.js";
import { TRANSLATION_BY_ID } from "#lib/data/translations.js";
import { plainTranslationText } from "#lib/quran/text-marks.js";
import { groupRangeAyahs, headerText } from "#lib/quran/view/presentation.js";
import { bodyText } from "#lib/quran/view/source-view.js";

function attributionLines(sourceId: string): string[] {
  const lines = [`Source: Tanzil — ${SITE.tanzilUrl}`];
  if (sourceId !== "uthmani") {
    const metadata = TRANSLATION_BY_ID.get(sourceId);
    if (metadata) lines.unshift(`Translation: ${metadata.name} (${metadata.language}) — ${sourceId}`);
  }
  return lines;
}

function plainBody(text: string, ayah: number, normalization: SurahNormalization): string {
  return plainTranslationText(bodyText(text, ayah, normalization), normalization.sourceId);
}

function footer(canonicalPublicPath: string, sourceId: string): string[] {
  return ["---", "", `HTML: ${SITE.url}${canonicalPublicPath}`, ...attributionLines(sourceId)];
}

function pendingTranslation(normalization: SurahNormalization): boolean {
  return normalization.script === QuranScript.Translation && normalization.sourceProfile === "";
}

export function renderSurahPageMarkdown(pageData: SurahLocalPageData, canonicalPublicPath: string): string {
  const { surah, page, pageCount, ayahs, normalization } = pageData;
  const lines: string[] = [
    `# ${surah.name} (${surah.num})`,
    "",
    `${surahMeta(surah)} · page ${page.localPage} of ${pageCount} · source: ${normalization.sourceId}`,
    "",
  ];
  const opener = headerText(normalization);
  if (opener && page.startAyah === 1) lines.push(`> ${opener}`, "");
  if (pendingTranslation(normalization)) {
    lines.push("(translation temporarily unavailable)", "");
  }
  for (const ayah of ayahs) {
    lines.push(`${ayah.ayah}. ${plainBody(ayah.text, ayah.ayah, normalization)}`);
  }
  if (ayahs.length > 0) lines.push("");
  lines.push(...footer(canonicalPublicPath, normalization.sourceId));
  return `${lines.join("\n")}\n`;
}

export function renderRangePageMarkdown(
  range: RangePageData,
  canonicalPublicPath: string,
  fallbackSourceId?: string,
): string {
  const sourceId = range.normalizations[0]?.sourceId ?? fallbackSourceId ?? "uthmani";
  const family = range.label.slice(0, range.label.lastIndexOf(" "));
  const lines: string[] = [
    `# ${family} ${range.index}`,
    "",
    `${range.label} · verses ${range.first} – ${range.last} · source: ${sourceId}`,
    "",
  ];
  const surahByNum = new Map<number, SurahLink>(range.surahs.map((surah) => [surah.num, surah]));
  const firstNormalization = range.normalizations[0];
  const sourceProfilePending = firstNormalization === undefined || pendingTranslation(firstNormalization);
  if (range.ayahs.length === 0) {
    lines.push(sourceProfilePending ? "(translation temporarily unavailable)" : "(no verses)", "");
  }
  for (const group of groupRangeAyahs(range.ayahs, range.normalizations)) {
    const surah = surahByNum.get(group.surah);
    const heading = surah ? `${surah.name} (${surah.num})` : `Surah ${group.surah}`;
    lines.push(`## ${heading}`, "");
    if (group.opener) lines.push(`> ${group.opener}`, "");
    for (const ayah of group.ayahs) {
      lines.push(`${ayah.ayah}. ${plainBody(ayah.text, ayah.ayah, group.normalization)}`);
    }
    lines.push("");
  }
  lines.push(...footer(canonicalPublicPath, sourceId));
  return `${lines.join("\n")}\n`;
}
