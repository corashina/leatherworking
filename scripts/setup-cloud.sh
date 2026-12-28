#!/usr/bin/env bash
# Prepares a new cloud machine (Debian or Ubuntu, root) to build and test the game.
# You can run it again: it installs only what is missing. The machine must have rustup and Node.js.
set -euo pipefail
cd "$(dirname "$0")/.."

# For the sound, and for pictures without a graphics card.
packages=()
for package in libasound2-dev mesa-vulkan-drivers; do
  dpkg -s "$package" >/dev/null 2>&1 || packages+=("$package")
done
if [ "${#packages[@]}" -gt 0 ]; then
  apt-get update -qq
  apt-get install -y -qq "${packages[@]}"
fi

# Installs the version and the parts in `rust-toolchain.toml`.
rustup show active-toolchain >/dev/null 2>&1 || rustup toolchain install
rustup target add wasm32-unknown-unknown

version=$(sed -n 's/^wasm-bindgen = "=\(.*\)"$/\1/p' Cargo.toml)
[ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen $version" ] ||
  cargo install wasm-bindgen-cli --version "$version" --locked

echo "Ready. Test: cargo test --workspace. Build: bash scripts/build-web.sh. Play: node scripts/serve.mjs"
