#!/usr/bin/env bash
# Builds the browser game into dist/. It installs nothing.
# `OUT=<folder>` changes the output folder. `QUICK=1` builds faster, but the game runs slower: use it
# only to test. `SMALL=1` makes a smaller file, but it is very slow.
set -euo pipefail
cd "$(dirname "$0")/.."

target=wasm32-unknown-unknown
bindgen_version=$(sed -n 's/^wasm-bindgen = "=\(.*\)"$/\1/p' Cargo.toml)

missing() {
  echo "Missing: $1" >&2
  echo "Install it with: $2" >&2
  exit 1
}

command -v cargo >/dev/null || missing "cargo" "https://rustup.rs"
[ -d "$(rustc --print sysroot)/lib/rustlib/$target" ] || missing "$target" "rustup target add $target"
[ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen $bindgen_version" ] ||
  missing "wasm-bindgen $bindgen_version" "cargo install wasm-bindgen-cli --version $bindgen_version --locked"

out=${OUT:-dist}
profile=release
[ -z "${QUICK:-}" ] || profile=web

cargo build --profile "$profile" --target "$target" -p app

mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir "$out" --out-name leather \
  "${CARGO_TARGET_DIR:-target}/$target/$profile/app.wasm"
cp web/index.html "$out"/

wasm=$out/leather_bg.wasm
if [ -n "${SMALL:-}" ] && command -v wasm-opt >/dev/null; then
  wasm-opt -O3 --enable-simd --enable-bulk-memory --enable-bulk-memory-opt --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-multivalue \
    "$wasm" -o "$wasm.opt"
  mv "$wasm.opt" "$wasm"
else
  echo "Note: wasm-opt did not run. The program works, but it is larger."
fi

echo "Size of $wasm: $(wc -c <"$wasm") bytes"
