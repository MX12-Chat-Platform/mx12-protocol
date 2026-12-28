#!/bin/sh
# Run after verifying SHA256SUMS and building from a clean checkout.
set -eu
cd "$(dirname "$0")"
base=https://mirrax12.world/static/js
tmp=$(mktemp -d)
trap 'rm -f "$tmp/loader.js" "$tmp/mx12_mls_r1.js" "$tmp/mx12_mls_r1_bg.wasm"; rmdir "$tmp"' EXIT
get() {
  curl --proto '=https' --fail --silent --show-error --retry 2 --connect-timeout 10 --max-time 120 \
    -H 'Cache-Control: no-cache' "$base/$1" -o "$2"
}
(cd dist && shasum -a 256 -c ../WEB-SHA256SUMS)
get 'mx12_web_mls.js?v=mls-r1' "$tmp/loader.js"
grep -Fq "import initWasm, { WasmMlsClient } from '/static/js/mx12_mls_r1.js'" "$tmp/loader.js" || { echo 'Loader import changed' >&2; exit 1; }
grep -Fq "await initWasm({ module_or_path: '/static/js/mx12_mls_r1_bg.wasm' })" "$tmp/loader.js" || { echo 'Loader WASM reference changed' >&2; exit 1; }
for file in mx12_mls_r1.js mx12_mls_r1_bg.wasm; do
  get "$file" "$tmp/$file"
  cmp "dist/$file" "$tmp/$file"
  printf 'MATCH %s\n' "$file"
done
