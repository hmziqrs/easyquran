#!/usr/bin/env bash
# One-time: hand the Android release key to the `android` workflow
# (.github/workflows/android.yml). Run by the owner; keep the .jks and its
# password backed up: losing them means phones must uninstall to update.
set -euo pipefail
K="${1:-$HOME/.android/easyquran-release.jks}"
P="${2:-$HOME/.android/easyquran-release.pass}"
base64 < "$K" | tr -d '\n' | gh secret set ANDROID_KEYSTORE_B64
gh secret set ANDROID_KEYSTORE_PASSWORD < "$P"
printf easyquran | gh secret set ANDROID_KEY_ALIAS
echo "secrets set; run: gh workflow run android"
