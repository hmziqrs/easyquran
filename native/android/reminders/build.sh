#!/bin/sh
set -eu
cd "$(dirname "$0")"
sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
platform="${ANDROID_PLATFORM:-android-36}"
jdk="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
"$jdk/bin/javac" -Xlint:all,-options -source 8 -target 8 \
  -bootclasspath "$sdk/platforms/$platform/android.jar" -d "$out" \
  java/fyi/easyquran/reminders/*.java
"$jdk/bin/jar" --create --no-manifest --date=2020-01-01T00:00:00Z \
  --file reminders.jar -C "$out" fyi
