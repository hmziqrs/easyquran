#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

target="${1:?usage: $0 <target> [dist] [-- nsh package flags]}"
shift
dist=".nsh/release"
if [ $# -gt 0 ] && [ "$1" != "--" ]; then dist="$1"; shift; fi
if [ "${1:-}" = "--" ]; then shift; fi

version="$(scripts/release-version.sh)"
name=$(tr -d '\r' < nsh.json | sed -n 's/^  "name": *"\([^"]*\)".*/\1/p')
base="$(printf '%s' "$name" | LC_ALL=C sed 's/[^A-Za-z0-9]/-/g')-$version"

arch() {
  case "${RUNNER_ARCH:-}" in
    X64) echo x86_64; return ;;
    ARM64) echo aarch64; return ;;
  esac
  case "$(uname -m)" in
    arm64 | aarch64) echo aarch64 ;;
    x86_64 | amd64) echo x86_64 ;;
    *) uname -m ;;
  esac
}

work=".nsh/package/$target"
rm -rf "$work"
mkdir -p "$work" "$dist"
dist="$(cd "$dist" && pwd)"

args=(--target "$target" --out "$work")
[ -n "${BUILD:-}" ] && args+=(--build "$BUILD")
# why: FAST=1 (pull request builds) packages one Android ABI, which halves the Rust compile.
[ "${FAST:-}" = 1 ] && [ "$target" = android ] && args+=(--abi arm64-v8a)
nsh package "${args[@]}" "$@"

shopt -s nullglob
updates=("$work/$base"-*.tar.gz "$work/$base"-*.zip)
first() {
  local f
  for f in "$@"; do
    case "$f" in "$work/$base"-*) continue ;; esac
    echo "$f"
    return
  done
}
need() { [ -n "$1" ] || { echo "nsh package left no $2 in $work" >&2; ls -la "$work" >&2; exit 1; }; }
zip_app() { ditto -c -k --keepParent "$1" "$2"; }

case "$target" in
  macos)
    app="$(first "$work"/*.app)"; need "$app" ".app"
    zip_app "$app" "$dist/$base-macos-$(arch).zip"
    ;;
  linux)
    tarball="$(first "$work"/*.tar.gz)"; need "$tarball" ".tar.gz"
    cp "$tarball" "$dist/$base-linux-$(arch).tar.gz"
    for image in "$work"/*.AppImage; do cp "$image" "$dist/$base-linux-$(arch).AppImage"; done
    for bundle in "$work"/*.flatpak; do cp "$bundle" "$dist/$base-linux-$(arch).flatpak"; done
    ;;
  windows)
    zip="$(first "$work"/*.zip)"; need "$zip" ".zip"
    cp "$zip" "$dist/$base-windows-$(arch).zip"
    for setup in "$work"/*-setup.exe; do cp "$setup" "$dist/$base-windows-$(arch)-setup.exe"; done
    for msix in "$work"/*.msix; do cp "$msix" "$dist/$base-windows-$(arch).msix"; done
    ;;
  android)
    found=""
    for apk in "$work"/*.apk; do cp "$apk" "$dist/$base-android.apk"; found=1; done
    for aab in "$work"/*.aab; do cp "$aab" "$dist/$base-android.aab"; found=1; done
    need "$found" ".apk or .aab"
    ;;
  ios)
    ipa="$(first "$work"/*.ipa)"
    if [ -n "$ipa" ]; then
      cp "$ipa" "$dist/$base-ios.ipa"
    else
      app="$(first "$work"/*.app)"; need "$app" ".ipa or .app"
      zip_app "$app" "$dist/$base-ios-unsigned.zip"
    fi
    ;;
  ios-simulator)
    app="$(first "$work"/*.app)"; need "$app" ".app"
    zip_app "$app" "$dist/$base-ios-simulator.zip"
    ;;
  *)
    echo "unknown target '$target': macos linux windows android ios ios-simulator" >&2
    exit 2
    ;;
esac

if [ ${#updates[@]} -gt 0 ]; then cp "${updates[@]}" "$dist/"; fi
echo "packaged $target $version into $dist:"
ls -la "$dist"
