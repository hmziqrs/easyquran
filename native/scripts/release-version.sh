#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
manifest_version=$(tr -d '\r' < nsh.json | sed -n 's/^  "version": *"\([^"]*\)".*/\1/p')
[ -n "$manifest_version" ] || { echo "nsh.json has no top-level \"version\"" >&2; exit 1; }

raw="${1:-$manifest_version}"
raw="${raw#refs/tags/}"
version="${raw#v}"

if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "'$raw' is not a version like v1.2.3" >&2
  exit 1
fi
if [ "$version" != "$manifest_version" ]; then
  echo "releasing $version but native/nsh.json says $manifest_version: raise \"version\" in native/nsh.json first" >&2
  exit 1
fi
echo "$version"
