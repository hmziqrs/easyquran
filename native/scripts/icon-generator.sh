#!/usr/bin/env bash
# Runs a pinned supernsh-icon-generator (https://github.com/SuperNSH/icon-generator):
# downloads the release binary once, checks its .sha256, then runs it with the given
# arguments. vp staged appends file names; they are dropped (the tool reads its config).
set -euo pipefail

VERSION=0.2.0
repo=SuperNSH/icon-generator

case "$(uname -s)" in
  Darwin) os=darwin ;;
  Linux) os=linux ;;
  MINGW* | MSYS* | CYGWIN*) os=windows ;;
  *) echo "icon-generator: unsupported OS $(uname -s)" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  arm64 | aarch64) arch=arm64 ;;
  x86_64 | amd64) arch=x64 ;;
  *) echo "icon-generator: unsupported CPU $(uname -m)" >&2; exit 1 ;;
esac
name="supernsh-icon-generator-$os-$arch"
[ "$os" = windows ] && name="$name.exe"

dir="${XDG_CACHE_HOME:-$HOME/.cache}/supernsh-icon-generator/$VERSION"
bin="$dir/$name"
if [ ! -x "$bin" ]; then
  mkdir -p "$dir"
  base="https://github.com/$repo/releases/download/v$VERSION"
  if ! curl -fsSL --retry 3 -o "$bin.part" "$base/$name" ||
    ! curl -fsSL --retry 3 -o "$bin.sha256" "$base/$name.sha256"; then
    rm -f "$bin.part" "$bin.sha256"
    if [ "${CI:-}" = true ]; then
      echo "icon-generator: could not download $name v$VERSION" >&2
      exit 1
    fi
    echo "icon-generator: not cached and offline; skipped" >&2
    exit 0
  fi
  want=$(cut -d' ' -f1 "$bin.sha256")
  if command -v sha256sum >/dev/null; then
    got=$(sha256sum "$bin.part" | cut -d' ' -f1)
  else
    got=$(shasum -a 256 "$bin.part" | cut -d' ' -f1)
  fi
  if [ "$want" != "$got" ]; then
    rm -f "$bin.part" "$bin.sha256"
    echo "icon-generator: checksum mismatch for $name v$VERSION" >&2
    exit 1
  fi
  chmod +x "$bin.part"
  mv "$bin.part" "$bin"
fi

args=()
for a in "$@"; do
  [ -f "$a" ] && continue
  args+=("$a")
done
exec "$bin" "${args[@]}"
