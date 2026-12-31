#!/bin/sh
# Build the live waterfall for the web app: plain wasm, no wasm-pack needed.
# Run after wasm-pack, which owns the folder.
set -eu
cd "$(dirname "$0")/../.."
target=${CARGO_TARGET_DIR:-target}
cargo build --release --locked -p cascade-sound-wasm --target wasm32-unknown-unknown
mkdir -p apps/web/src/wasm
cp "$target/wasm32-unknown-unknown/release/cascade_sound_wasm.wasm" apps/web/src/wasm/
