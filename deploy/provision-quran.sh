#!/usr/bin/env bash
set -euo pipefail

DEST="${QURAN_DB_DIR:-/app/quran}"
BASE="${QURAN_ARTIFACT_BASE:-https://r2.easyquran.fyi}"
BASE="${BASE%/}"
MANIFEST="${QURAN_MANIFEST:-/app/manifest/translations.json}"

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
  local key="$1" out="$2"
  if [ -s "$out" ] && [ "${FORCE:-0}" != "1" ]; then
    return 0
  fi
  mkdir -p "$(dirname "$out")"
  if curl -fsSL --retry 3 --retry-connrefused -o "$out.part" "$BASE/$key"; then
    mv "$out.part" "$out"
    echo "  got $key"
    return 0
  fi
  rm -f "$out.part"
  echo "  skip $key (optional, download failed)"
  return 1
}

assert_sqlite() {
  if [ "$(head -c 15 "$1")" != "SQLite format 3" ]; then
    echo "✗ $1 is not a SQLite database" >&2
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

write_catalogue() {
  local out="$DEST/translations/index.min.json"
  mkdir -p "$(dirname "$out")"
  jq '[.[] | {
    id: .[0],
    language: .[1],
    languageCode: .[2],
    direction: .[3],
    name: .[4],
    translator: .[5],
    file: {path: .[6], sizeBytes: .[7]}
  }]' "$MANIFEST" > "$out.part"
  mv "$out.part" "$out"
}

echo "$BASE → $DEST"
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

while read -r file want; do
  [ -n "$file" ] || continue
  get "tanzil/translations/$file" "$DEST/translations/$file"
  assert_sqlite "$DEST/translations/$file"
  assert_size "$DEST/translations/$file" "$want"
done < <(jq -r '.[] | "\(.[6]) \(.[7])"' "$MANIFEST")
if get_optional "tanzil/footnotes/footnotes-2026-12.sqlite" "$DEST/footnotes/footnotes-2026-12.sqlite"; then
  assert_sqlite "$DEST/footnotes/footnotes-2026-12.sqlite"
  assert_size "$DEST/footnotes/footnotes-2026-12.sqlite" 123658240
fi
write_catalogue

echo "done"
