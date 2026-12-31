#!/bin/bash
# Builds the 3D prototype for the web into the folder given. Run from anywhere; needs a network.
set -euo pipefail
out=$(realpath -m "$1")
cd "$(dirname "$0")"
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
v=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
tools=$(mktemp -d)
curl -fsSL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$v/wasm-bindgen-$v-x86_64-unknown-linux-musl.tar.gz" | tar xz -C "$tools" --strip-components=1
mkdir -p "$out/assets/models/hd"
"$tools/wasm-bindgen" --target web --no-typescript --out-dir "$out" target/wasm32-unknown-unknown/release/hellrift3d.wasm
# Only what every phone browser of the last few years understands.
can="--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue --enable-simd"
# Smaller to download. The game runs without this step, so it may fail.
if (cd "$tools" && npm init -y >/dev/null && npm install --no-audit --no-fund --silent binaryen); then
  if "$tools/node_modules/.bin/wasm-opt" -Os $can "$out/hellrift3d_bg.wasm" -o "$tools/small.wasm"; then
    mv "$tools/small.wasm" "$out/hellrift3d_bg.wasm"
  fi
fi
for who in ravager stormcaller sunfist gravewright duskstalker aegisborn druid sorceress paladin hexer huntress assassin duce dea figre \
  hag riftbrute valkyrie furnace vharghul malachor chain skeleton; do
  python3 tools/feet.py "models/hd/$who.glb" "$out/assets/models/hd/$who.glb"
done
# These hang in the air or go on many legs, and have no feet to give them.
cp models/hd/maw.glb models/hd/broodmother.glb models/hd/priest.glb "$out/assets/models/hd/"
mkdir -p "$out/sound"
for what in $(sed -n 's/^ *var SOUNDS = "\(.*\)".*/\1/p' web/index.html); do cp "../assets/sound/$what.ogg" "$out/sound/"; done
cp web/index.html "$out/"
sed -i "s/var BYTES = 0/var BYTES = $(stat -c %s "$out/hellrift3d_bg.wasm")/" "$out/index.html"
gzip -9 -k -c "$out/hellrift3d_bg.wasm" | wc -c | sed 's/^/MEASURE 3d wasm gzipped bytes: /'
stat -c 'MEASURE 3d wasm bytes: %s' "$out/hellrift3d_bg.wasm"
