import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

import type { QuranSourceId } from "#lib/data/quran-types.js";
import { buildCanonicalSearchCorpus, searchCanonicalCorpus } from "#lib/quran/search/corpus.js";
import { DEFAULT_LIMIT, normalizeArabic, scalarLength } from "#lib/quran/search/normalize.js";
import { SearchHitKind } from "#lib/quran/search/types.js";
import { DEFAULT_QURAN_SOURCE_PLAN } from "#lib/quran/source-plan.js";
import { registeredSourceProfiles, sourceProfile } from "#lib/quran/view/source-profiles.js";
import { loadQuranSource, readAllSourceRows } from "#lib/quran/view/source-runtime.js";
import { scalarSlice } from "#lib/quran/view/source-view.js";
import { QURAN_DATA } from "#lib/server/quran-data.js";
import { createNodeQueryRunner } from "#lib/server/quran-node-query-runner.js";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const WEB = path.resolve(scriptDir, "..");
const SEARCH_OUT = path.join(WEB, "src/lib/quran/search/__fixtures__/queries.json");
const VIEW_OUT = path.join(WEB, "src/lib/quran/view/__fixtures__/prefix-cuts.json");

function load(sourceId: QuranSourceId) {
  const profile = sourceProfile(sourceId);
  const database = new DatabaseSync(path.join(WEB, "..", profile.artifact.repositoryPath));
  database.exec("PRAGMA query_only = ON");
  const runner = createNodeQueryRunner(database);
  const source = loadQuranSource(runner, profile, QURAN_DATA.coordinates);
  const rows = readAllSourceRows(runner, source);
  database.close();
  return { profile, rows, view: source.view };
}

const loadedSources = new Map(registeredSourceProfiles().map((profile) => [profile.sourceId, load(profile.sourceId)]));
const match = loadedSources.get(DEFAULT_QURAN_SOURCE_PLAN.search.match);
const display = loadedSources.get(DEFAULT_QURAN_SOURCE_PLAN.search.display);
if (!match || !display) {
  throw new Error("[search-fixtures] required match/display source missing");
}
const corpus = buildCanonicalSearchCorpus({
  matchRows: match.rows,
  displayRows: display.rows,
  matchView: match.view,
  displayView: display.view,
});

const fullDisplayBasmala = display.view.opener(1).text;
if (fullDisplayBasmala === undefined) {
  throw new Error("[search-fixtures] display basmala opener missing");
}
const QUERIES = ["بسم الله", "الحمد لله", "إن الله", "جنة", "الناس", fullDisplayBasmala];

const fixtures = QUERIES.map((query) => {
  const normalized = normalizeArabic(query);
  const result = searchCanonicalCorpus(corpus, query, { limit: DEFAULT_LIMIT });
  return {
    query,
    normalized,
    normalizedScalarLength: scalarLength(normalized),
    total: result.total,
    first: result.results.map((hit) =>
      hit.kind === SearchHitKind.Opener
        ? {
            kind: hit.kind,
            key: hit.key,
            surah: hit.surah,
            anchorAyah: hit.anchorAyah,
          }
        : {
            kind: hit.kind,
            key: hit.ayah.key,
            surah: hit.ayah.surah,
            ayah: hit.ayah.ayah,
            globalIndex: hit.ayah.globalIndex,
          },
    ),
  };
});

const sourceViews = [...loadedSources.values()].map((source) => {
  const firstBySurah = new Map(source.rows.filter((row) => row.ayah === 1).map((row) => [row.surah, row.text]));
  return {
    sourceId: source.profile.sourceId,
    sourceProfile: source.profile.id,
    surahs: source.view.normalizations().map((normalization) => {
      const raw = firstBySurah.get(normalization.surah);
      if (raw === undefined) {
        throw new Error(`[search-fixtures] missing first ayah for surah ${normalization.surah}`);
      }
      const body = source.view.body(normalization.surah, 1, raw);
      return {
        surah: normalization.surah,
        openerKind: normalization.openerKind,
        packaging: normalization.packaging,
        openerEndScalar: normalization.openerEndScalar,
        bodyStartScalar: normalization.bodyStartScalar,
        openerText: normalization.openerText,
        separator: scalarSlice(raw, normalization.openerEndScalar, normalization.bodyStartScalar),
        bodyPrefix20: Array.from(body).slice(0, 20).join(""),
      };
    }),
  };
});

mkdirSync(path.dirname(SEARCH_OUT), { recursive: true });
mkdirSync(path.dirname(VIEW_OUT), { recursive: true });
writeFileSync(SEARCH_OUT, JSON.stringify({ fixtures }, null, 2) + "\n");
writeFileSync(VIEW_OUT, JSON.stringify({ sources: sourceViews }, null, 2) + "\n");
console.log(
  `wrote ${SEARCH_OUT}\nwrote ${VIEW_OUT}\n  ` +
    fixtures.map((fixture) => `"${fixture.query}" → ${fixture.total}`).join("\n  "),
);
