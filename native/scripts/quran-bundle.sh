#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
root="${EQ_QURAN_DIR:-../db/quran}"

# why: the list stays in the justfile, which eq-core's bundle_matches_catalogue_and_justfile test checks against BUNDLED_IDS.
entries=()
while IFS= read -r line; do
  entries+=("$line")
done < <(tr -d '\r' < justfile | sed -n 's/^[[:space:]]*\([A-Za-z0-9/._-]*\.sqlite\):\([0-9][0-9]*\)[[:space:]]*$/\1:\2/p')
[ ${#entries[@]} -gt 0 ] || { echo "justfile quran-bundle lists no <path>:<bytes> entries" >&2; exit 1; }

mkdir -p assets/quran ext/eq-native/assets/quran
total=0
for entry in "${entries[@]}"; do
  rel="${entry%%:*}"
  expected="${entry##*:}"
  src="$root/$rel"
  if [ ! -f "$src" ]; then
    echo "missing $src (provision db/quran from R2 first: deploy/fetch-quran-db.sh)" >&2
    exit 1
  fi
  size=$(wc -c < "$src" | tr -d ' \r')
  if [ "$size" != "$expected" ]; then
    echo "$src is $size bytes, expected $expected" >&2
    exit 1
  fi
  base="$(basename "$rel")"
  cp "$src" "assets/quran/$base"
  cp "$src" "ext/eq-native/assets/quran/$base"
  total=$((total + size))
  echo "bundled assets/quran/$base ($size bytes)"
done
echo "bundled ${#entries[@]} files, $total bytes"
