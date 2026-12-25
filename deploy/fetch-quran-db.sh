#!/usr/bin/env bash
set -euo pipefail

MODE="${1:-arabic}"
case "$MODE" in
arabic | catalogue | all) ;;
*)
  echo "mode must be 'arabic', 'catalogue' or 'all' (received: $MODE)" >&2
  exit 2
  ;;
esac

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="${QURAN_DB_DIR:-$REPO_ROOT/db/quran}"
BASE="${QURAN_ARTIFACT_BASE:-https://r2.easyquran.fyi}"
BASE="${BASE%/}"

get() {
  local key="$1" out="$2"
  if [ -s "$out" ] && [ "${FORCE:-0}" != "1" ]; then
    return
  fi
  mkdir -p "$(dirname "$out")"
  curl -fsSL --retry 3 --retry-connrefused -o "$out.part" "$BASE/$key"
  mv "$out.part" "$out"
  echo "  got $key"
}

get_optional() {
  local key="$1" out="$2" code=0
  if [ -s "$out" ] && [ "${FORCE:-0}" != "1" ]; then
    return 0
  fi
  mkdir -p "$(dirname "$out")"
  curl -fsSL --retry 3 --retry-connrefused -o "$out.part" "$BASE/$key" || code=$?
  if [ "$code" -eq 0 ]; then
    mv "$out.part" "$out"
    echo "  got $key"
    return 0
  fi
  rm -f "$out.part"
  echo "  ⚠ $key unavailable (curl exit $code) — skipping; publish it with \`just upload-sqlite\`" >&2
  return 1
}

translation_files() {
  local json="$REPO_ROOT/web/src/lib/data/translations.json"
  if command -v node >/dev/null; then
    node --input-type=module -e "
      import { readFileSync } from 'node:fs';
      for (const row of JSON.parse(readFileSync('$json', 'utf8'))) console.log(row[6] + ' ' + row[7]);
    "
    return
  fi
  if command -v python3 >/dev/null; then
    python3 -c "
import json
for row in json.load(open('$json')): print(row[6], row[7])
"
    return
  fi
  echo "need node or python3 to read translations.json" >&2
  exit 127
}

write_catalogue() {
  local json="$REPO_ROOT/web/src/lib/data/translations.json"
  local out="$DEST/translations/index.min.json"
  mkdir -p "$(dirname "$out")"
  if command -v node >/dev/null; then
    node --input-type=module -e "
      import { readFileSync } from 'node:fs';
      const rows = JSON.parse(readFileSync('$json', 'utf8'));
      const catalogue = rows.map((row) => ({
        id: row[0], language: row[1], languageCode: row[2], direction: row[3],
        name: row[4], translator: row[5], file: { path: row[6], sizeBytes: row[7] },
      }));
      process.stdout.write(JSON.stringify(catalogue, null, 2) + '\\n');
    " > "$out.part"
    mv "$out.part" "$out"
    return
  fi
  if command -v python3 >/dev/null; then
    python3 -c "
import json
rows = json.load(open('$json'))
catalogue = [dict(id=r[0], language=r[1], languageCode=r[2], direction=r[3], name=r[4], translator=r[5], file=dict(path=r[6], sizeBytes=r[7])) for r in rows]
print(json.dumps(catalogue, indent=2, ensure_ascii=False))
" > "$out.part"
    mv "$out.part" "$out"
    return
  fi
  echo "need node or python3 to write the translation catalogue" >&2
  exit 127
}

assert_sqlite() {
  local file="$1"
  if [ "$(head -c 15 "$file")" != "SQLite format 3" ]; then
    echo "✗ $file is not a SQLite database" >&2
    exit 1
  fi
}

assert_size() {
  local file="$1" want="$2" got
  got=$(wc -c < "$file" | tr -d ' ')
  if [ "$got" != "$want" ]; then
    echo "✗ $file is $got bytes, expected $want (catalogue mismatch — remove the file and re-run)" >&2
    exit 1
  fi
}

echo "$BASE → $DEST (mode: $MODE)"

if [ "$MODE" = "catalogue" ]; then
  write_catalogue
  echo "done"
  exit 0
fi

get "tanzil/arabic/quran-uthmani.sqlite" "$DEST/arabic/quran-uthmani.sqlite"
if get_optional "tanzil/arabic/quran-uthmani-annotated.sqlite" "$DEST/arabic/quran-uthmani-annotated.sqlite"; then
  assert_sqlite "$DEST/arabic/quran-uthmani-annotated.sqlite"
  assert_size "$DEST/arabic/quran-uthmani-annotated.sqlite" 1605632
fi
get "tanzil/arabic/quran-simple-clean.sqlite" "$DEST/arabic/quran-simple-clean.sqlite"
get "tanzil/arabic/quran-indopak.sqlite" "$DEST/arabic/quran-indopak.sqlite"
get "tanzil/arabic/quran-tajweed.sqlite" "$DEST/arabic/quran-tajweed.sqlite"
get "tanzil/quran-data.xml" "$DEST/quran-data.xml"
assert_sqlite "$DEST/arabic/quran-uthmani.sqlite"
assert_size "$DEST/arabic/quran-uthmani.sqlite" 1593344
assert_sqlite "$DEST/arabic/quran-simple-clean.sqlite"
assert_size "$DEST/arabic/quran-simple-clean.sqlite" 929792
assert_sqlite "$DEST/arabic/quran-indopak.sqlite"
assert_size "$DEST/arabic/quran-indopak.sqlite" 1634304
assert_sqlite "$DEST/arabic/quran-tajweed.sqlite"
assert_size "$DEST/arabic/quran-tajweed.sqlite" 2015232
assert_size "$DEST/quran-data.xml" 77234

if [ "$MODE" = "all" ]; then
  while read -r file want; do
    [ -n "$file" ] || continue
    get "tanzil/translations/$file" "$DEST/translations/$file"
    assert_sqlite "$DEST/translations/$file"
    assert_size "$DEST/translations/$file" "$want"
  done < <(translation_files)
  if get_optional "tanzil/footnotes/footnotes-2026-12.sqlite" "$DEST/footnotes/footnotes-2026-12.sqlite"; then
    assert_sqlite "$DEST/footnotes/footnotes-2026-12.sqlite"
    assert_size "$DEST/footnotes/footnotes-2026-12.sqlite" 123658240
  fi
  write_catalogue
fi

echo "done"
