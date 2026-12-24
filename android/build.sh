#!/bin/bash
# Makes Hellrift.apk from the finished site: android/build.sh <site folder> <out.apk> <keystore>
# Needs the Android SDK (ANDROID_HOME) and a JDK; no Gradle. The keystore is made if it is not there.
set -euo pipefail
site=$(realpath "$1"); out=$(realpath -m "$2"); key=$(realpath -m "$3")
cd "$(dirname "$0")"
tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
jar=$(ls -d "$ANDROID_HOME"/platforms/android-[0-9]*/android.jar | sort -V | tail -1)
work=$(mktemp -d)
mkdir -p "$work/res/mipmap-xxxhdpi" "$work/assets/site" "$work/classes"
cp ../web/app/icon-192.png "$work/res/mipmap-xxxhdpi/icon.png"
cp -r "$site"/. "$work/assets/site/"
# The other programs stay on the web page.
rm -rf "$work/assets/site/download" "$work/assets/site/sw.js"
code=$(( $(date +%s) / 600 - 2900000 ))
"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/base.apk" -I "$jar" --manifest AndroidManifest.xml -A "$work/assets" --version-code "$code" --version-name "$(date +%Y.%m.%d)" "$work/res.zip"
javac -nowarn -source 8 -target 8 -bootclasspath "$jar" -d "$work/classes" $(find src -name '*.java') 2>&1 | grep -v "^warning\|^Note\|^[0-9]* warning" || true
"$tools/d8" --release --lib "$jar" --min-api 24 --output "$work" $(find "$work/classes" -name '*.class')
(cd "$work" && zip -q -u base.apk classes.dex)
"$tools/zipalign" -f -p 4 "$work/base.apk" "$work/aligned.apk"
if [ ! -s "$key" ]; then
  mkdir -p "$(dirname "$key")"
  keytool -genkeypair -keystore "$key" -storepass hellrift -alias hellrift -keyalg RSA -keysize 2048 -validity 12000 -dname "CN=Hellrift, O=257digital Games" 2>/dev/null
fi
mkdir -p "$(dirname "$out")"
"$tools/apksigner" sign --ks "$key" --ks-pass pass:hellrift --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify --min-sdk-version 24 "$out"
"$tools/aapt2" dump badging "$out" | grep -E "^package|sdkVersion|launchable|application-label:"
ls -l "$out"
