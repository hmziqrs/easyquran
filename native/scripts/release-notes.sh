#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
version="${1:?usage: $0 <version>}"

notes="$(awk -v v="$version" '
  /^## \[/ { if (found) exit; if (index($0, "## [" v "]") == 1) { found = 1; next } }
  found { print }
' CHANGELOG.md | sed -e '/./,$!d')"

if [ -n "$notes" ]; then
  printf '%s\n' "$notes"
else
  echo "native/CHANGELOG.md has no section for $version" >&2
  printf 'Version %s.\n' "$version"
fi
