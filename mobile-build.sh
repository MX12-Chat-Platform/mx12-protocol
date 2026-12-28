#!/bin/sh
set -eu
cd "$(dirname "$0")"
test "$(rustc --version | cut -d ' ' -f2)" = 1.98.1
export LC_ALL=C TZ=UTC CARGO_INCREMENTAL=0 SOURCE_DATE_EPOCH=0 ZERO_AR_DATE=1
unset RUSTFLAGS RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/module$(printf '\037')--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
export CARGO_TARGET_DIR="$(pwd -P)/target"
build(){
  cargo build --locked --release --lib --target "$1"
  mkdir -p "dist/$1"
  cp "target/$1/release/libmx12_openmls.$2" "dist/$1/"
}
case "${1:-all}" in ios|android|all) ;; *) exit 2;; esac
if [ "${1:-all}" != android ]; then
  test "$(xcrun --sdk iphoneos --show-sdk-version)" = 26.5
  export IPHONEOS_DEPLOYMENT_TARGET=15.0
  build aarch64-apple-ios a
  build aarch64-apple-ios-sim a
fi
if [ "${1:-all}" != ios ]; then
  ndk="${ANDROID_NDK_HOME:-$HOME/Library/Android/sdk/ndk/28.2.13676358}"
  grep -Fq 'Pkg.Revision = 28.2.13676358' "$ndk/source.properties"
  bin="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android26-clang"
  export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$bin/x86_64-linux-android26-clang"
  build aarch64-linux-android so
  build x86_64-linux-android so
fi
