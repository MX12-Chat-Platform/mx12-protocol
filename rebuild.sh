#!/bin/sh
set -eu
cd "$(dirname "$0")"
test "$(rustc --version | cut -d ' ' -f2)" = 1.98.1
test "$(wasm-bindgen --version)" = "wasm-bindgen 0.2.128"
export LC_ALL=C TZ=UTC CARGO_INCREMENTAL=0 SOURCE_DATE_EPOCH=0
unset RUSTFLAGS RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/mx12$(printf '\037')--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
export CARGO_TARGET_DIR="$(pwd -P)/target"
cargo build --release --locked --target wasm32-unknown-unknown --lib
mkdir -p dist
wasm-bindgen --target web --no-typescript --out-name mx12_mls_r1 --out-dir dist target/wasm32-unknown-unknown/release/mx12_openmls_client.wasm
