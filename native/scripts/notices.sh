#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
out="${1:-THIRD_PARTY_NOTICES.md}"

want="0.9.3"
about="${CARGO_ABOUT:-cargo-about}"
if ! command -v "$about" >/dev/null 2>&1; then
  echo "cargo-about not found: cargo install cargo-about --version $want --locked --features cli" >&2
  exit 1
fi
have="$("$about" --version | awk '{print $2}')"
if [ "$have" != "$want" ]; then
  echo "need cargo-about $want, found $have: cargo install cargo-about --version $want --locked --features cli --force" >&2
  exit 1
fi
command -v jq >/dev/null 2>&1 || { echo "jq not found" >&2; exit 1; }

app=$(tr -d '\r' < nsh.json | sed -n 's/^  "name": *"\([^"]*\)".*/\1/p')
config="$(pwd)/about.toml"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

manifests=(Cargo.toml)
for extra in ext/*/Cargo.toml; do
  [ -f "$extra" ] && manifests+=("$extra")
done
i=0
for manifest in "${manifests[@]}"; do
  "$about" generate --locked --fail --format json -c "$config" --manifest-path "$manifest" > "$tmp/about-$i.json"
  i=$((i + 1))
done

# shellcheck disable=SC2016
crates_md='
  [.[].licenses[]]
  | group_by([.id, (.text // "")])
  | map({
      id: .[0].id,
      name: .[0].name,
      text: ((.[0].text // "") | gsub("^\\s+|\\s+$"; "")),
      crates: ([.[].used_by[].crate | {k: "\(.name) \(.version)", repo: (.repository // "")}] | unique_by(.k))
    })
  | map(select(.crates | length > 0)) as $groups
  | ([$groups[].crates[].k] | unique | length) as $total
  | "## Rust crates",
    "",
    "\($total) crates from the `Cargo.lock` files of `native/` and `native/ext/*`, for every target the app ships on, listed by license by cargo-about (`native/about.toml`). A crate offered under a choice of licenses is listed under each.",
    "",
    ($groups | group_by(.id) | map({id: .[0].id, n: (map(.crates | length) | add)}) | sort_by(-.n)[] | "- \(.id): \(.n) crates"),
    "",
    ($groups[]
      | ([.text | scan("`+") | length] + [2] | max + 1) as $width
      | ("`" * $width) as $fence
      | "### \(.name) (\(.id))",
        "",
        "Used by:",
        "",
        (.crates | sort_by(.k)[] | if .repo != "" then "- \(.k) (\(.repo))" else "- \(.k)" end),
        "",
        "\($fence)text",
        .text,
        $fence,
        "")
'

fence_block() {
  printf '\n```text\n'
  tr -d '\r' < "$1"
  printf '\n```\n'
}

# shellcheck disable=SC2016
{
  printf '# Third-party notices for %s\n\n' "$app"
  printf 'The app itself is under its own license. It includes the software and fonts below, under their own licenses.\n'
  printf 'Regenerate this file with `native/scripts/notices.sh`.\n\n'
  jq -s -r "$crates_md" "$tmp"/about-*.json
  printf '\n## Fonts\n\n'
  kfgqpc=()
  shopt -s nullglob
  for font in assets/fonts/*.ttf assets/fonts/*.otf; do
    file="$(basename "$font")"
    stem="${file%.*}"
    license=""
    for candidate in "assets/fonts/$stem.LICENSE.txt" "assets/fonts/$stem-OFL.txt" "assets/fonts/$stem.OFL.txt"; do
      if [ -f "$candidate" ]; then license="$candidate"; fi
    done
    if [ -n "$license" ]; then
      case "$license" in
        *OFL.txt) kind="OFL-1.1" ;;
        *) kind="see license" ;;
      esac
      printf '### %s (%s)\n\nUsed by: `native/assets/fonts/%s`\n' "$stem" "$kind" "$file"
      fence_block "$license"
      if [ -f "assets/fonts/$stem.FONTLOG.txt" ]; then
        printf '\nFONTLOG:\n'
        fence_block "assets/fonts/$stem.FONTLOG.txt"
      fi
      printf '\n'
      continue
    fi
    case "$stem" in
      uthman*)
        kfgqpc+=("$file")
        continue
        ;;
    esac
    echo "native/assets/fonts/$file has no license file ($stem.OFL.txt, $stem-OFL.txt or $stem.LICENSE.txt)" >&2
    exit 1
  done
  if [ ${#kfgqpc[@]} -gt 0 ]; then
    printf '### KFGQPC Uthmanic fonts\n\nUsed by:\n\n'
    for file in "${kfgqpc[@]}"; do
      printf -- '- `native/assets/fonts/%s`\n' "$file"
    done
    printf '\nCopyright King Fahd Glorious Quran Printing Complex (KFGQPC), Madinah, https://qurancomplex.gov.sa. Published by KFGQPC free of charge for reading the Quran and included here unmodified.\n\n'
  fi
} > "$out"

echo "wrote $out"
