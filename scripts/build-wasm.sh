#!/usr/bin/env bash
# Build the WebAssembly package into pkg/ (needs the wasm32-unknown-unknown target and
# wasm-bindgen-cli matching the wasm-bindgen crate version; wasm-opt is used when installed).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=${1:-pkg}
# wasm-bindgen target: nodejs (the npm package, smoke test) or web (the playground)
TARGET=${WASM_TARGET:-nodejs}
cargo rustc --release --lib --crate-type cdylib --target wasm32-unknown-unknown --no-default-features
RAW=target/wasm32-unknown-unknown/release/eel.wasm
wasm-bindgen "$RAW" --target "$TARGET" --out-dir "$OUT" --out-name eel
echo "wasm-bindgen output: $(wc -c < "$OUT/eel_bg.wasm") bytes"
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals "$OUT/eel_bg.wasm" -o "$OUT/eel_bg.wasm"
  echo "after wasm-opt -Oz: $(wc -c < "$OUT/eel_bg.wasm") bytes"
fi
