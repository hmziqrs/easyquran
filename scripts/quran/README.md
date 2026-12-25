# Quran artifact publisher

`upload.ts` is the single Cloudflare R2 publisher for every production Quran artifact:

- Arabic SQLite databases from `db/quran/arabic/`
- Tanzil translation SQLite databases from `db/quran/translations/sqlite/`
- QuranEnc translation SQLite databases from `db/quran/translations/quranenc/sqlite/`
- QUL translation SQLite databases from `db/quran/translations/qul/sqlite/`
- `db/quran/quran-data.xml`
- merged catalogue generated deterministically from tracked translation map

`build-uthmani-annotated.ts` (same folder) builds the fully annotated Uthmani
artifact `db/quran/arabic/quran-uthmani-annotated.sqlite` (small-meem pausals,
waqf stop marks, sajdah signs) from quran.com's public API v4 word-level
`text_uthmani` — the lineage their reader pages render; the verse-level API
field is the stripped Tanzil text our default DB already carries. Deterministic
one-shot build; identity = plain id string + byte size, never a hash. Run:

```bash
bun scripts/quran/build-uthmani-annotated.ts
```

## Translation footnotes

Footnotes live in one immutable sidecar, `db/quran/footnotes/footnotes-2026-12.sqlite`
(R2 `tanzil/footnotes/`). The translation databases are never touched.

```bash
bun scripts/quran/mirror-footnotes.ts
bun scripts/quran/build-footnotes.ts
bun test scripts/quran/footnotes.test.ts
```

The mirror step is resumable and caches one raw `qul.tarteel.ai/foot_notes/{id}` page per QUL
note under `db/quran/footnotes/mirror` (about 100,000 requests, a few hours at concurrency 3). A
QUL note is served only when fetched by its exact id; the build refuses to run until every id has
been asked for. QuranEnc notes come from the local QuranEnc mirrors. A note keeps the source's
number as its marker, or `""` when it has none; the reader lists notes whose marker is not in the
verse under a Notes button. The build also writes `web/src/lib/data/footnotes.json` and a
per-translation coverage report, `db/quran/footnotes/coverage.json`. The sidecar is optional at
provisioning; without it the API answers with empty notes.

Paths, expected byte sizes, and catalogue come from tracked baked maps/constants. Publisher
validates each local file and checks SQLite headers before contacting R2. It never hashes or
modifies Quran data.

```bash
bun install --frozen-lockfile
just quran-fetch all
bun run quran:check
just upload-sqlite --dry-run
just upload-sqlite
```

Immutable objects already present at expected size are skipped and can never be overwritten
by this script. New immutable writes use a create-only condition, closing concurrent-publisher
races. Remote size mismatch fails before any write. Catalogue is mutable and uploads last,
only after every immutable artifact succeeds.

`just quran-fetch all` creates the canonical local layout under ignored
`db/quran/translations/`, including QuranEnc and QUL. The publisher generates the full runtime
catalogue from `web/src/lib/data/translations.json`; a downloaded catalogue is never its input.

Required environment variables: `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, plus
`CLOUDFLARE_ACCOUNT_ID` (or legacy `R2_ACCOUNT_ID`) or `R2_ENDPOINT`. Optional: `R2_BUCKET`
(default `easyquran`) and `R2_PUBLIC_BASE`.

## Translations status & blocklist

For what's done, what's left, missing sources, WBW/tafsir pipelines, permission contacts, and the permanent Qadiani/Lahori Ahmadiyya blocklist, see [translations.md](./translations.md).
