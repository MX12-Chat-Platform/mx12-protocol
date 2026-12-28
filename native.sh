#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "${1:-all}" in ios|android|all|test|fetch) ;; *) exit 2;; esac
mkdir -p native-out
cd native-out
cp ../mobile-Cargo.toml Cargo.toml
cp ../mobile-Cargo.lock Cargo.lock
cp ../mobile.rs mls.rs
cp ../uniffi-bindgen.rs ../mobile-build.sh .
case "${1:-all}" in
 fetch) cargo fetch --locked; exit;;
 test) cargo test --offline --release --locked --lib; exit;;
esac
export CARGO_NET_OFFLINE=true
sh mobile-build.sh "${1:-all}"
cd dist
case "${1:-all}" in
 ios) grep '  aarch64-apple-' ../../NATIVE-SHA256SUMS > ../selection;;
 android) grep 'linux-android/' ../../NATIVE-SHA256SUMS > ../selection;;
 all) cp ../../NATIVE-SHA256SUMS ../selection;;
esac
shasum -a 256 -c ../selection
