# Rebuild MX12 browser MLS · r1

[Verification page](https://mirrax12.world/documentation/en/verify/) · [Русский](https://mirrax12.world/documentation/ru/verify/) · [Publisher key](RELEASES.md) · [Check results](CHECKS.md)

## Scope and permissions

The MX12 source files in this kit are provided for inspection, local compilation and verification of the browser encryption module. MX12 reserves other rights in its code. Third-party packages retain their own licenses. See [notices](notices.txt) and [covered sources](mpl-sources.zip).

The crate exposes WasmMlsClient. It handles MLS groups, KeyPackages, Welcome, application messages, staged rotation and in-memory snapshot serialization. The caller is responsible for protecting snapshots, which can contain private key material. Use synthetic fixtures only. Never send snapshots to a reviewer.

This is a standalone library. It cannot build or run MX12 Chat. No UI, account credentials, server, media stack, native bindings, signing secrets or deployment configuration are included.

## 1. Verify the inputs

Start in a clean checkout of the revision linked on the verification page. Record its full commit ID. Inspect the manifest and independently confirm the publisher key fingerprint before running repository scripts. The following commands use a POSIX shell, OpenSSL 3 and shasum. Stop at any mismatch. The historical v1.0.0 tag predates this kit.

~~~sh
set -eu
git rev-parse HEAD
expected=66b494caab5b1870acd0126f2f8e90da735dd21d40b9dc0964e25b5f436a88de
actual=$(openssl pkey -pubin -in release.pem -outform DER | openssl dgst -sha256 -r | cut -d ' ' -f 1)
test "$actual" = "$expected"
openssl dgst -sha256 -verify release.pem -signature SHA256SUMS.sig SHA256SUMS
shasum -a 256 -c SHA256SUMS
for file in web.rs mls.rs Cargo.toml Cargo.lock rebuild.sh compare.sh WEB-SHA256SUMS verify.mjs verify-state.mjs; do
  grep -Fx "$(shasum -a 256 "$file")" SHA256SUMS
done
~~~

Expect Verified OK and OK for every file. Both input and output manifests belong to the same revision. Review the Rust and shell files before running them.

## 2. Pin the tools

Reference host: macOS arm64. Target: wasm32-unknown-unknown. Rust 1.98.1 (48a229ceaefd4985c50990b14116b6d856af0985), LLVM 22.1.8, wasm-bindgen CLI 0.2.128. Use rustup and a clean Cargo environment without build overrides. Run the following in the same shell. If these exact tools are already available, verify the versions and skip installation. No wasm-pack or wasm-opt is used.

~~~sh
rustup toolchain install 1.98.1 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.98.1
cargo install wasm-bindgen-cli --version '=0.2.128' --locked
rustc -Vv
wasm-bindgen --version
~~~

## 3. Build without downloading a prebuilt module

Cargo fetch downloads the locked crates. The build can then run offline. The script remaps source paths and sets the target directory inside the checkout. Use a fresh directory without previous target or dist files.

~~~sh
set -eu
cargo fetch --locked --target wasm32-unknown-unknown
CARGO_NET_OFFLINE=true sh rebuild.sh
(cd dist && shasum -a 256 -c ../WEB-SHA256SUMS)
~~~

[WEB-SHA256SUMS](WEB-SHA256SUMS) pins the exact JS glue and WASM bytes. If output differs, preserve both digests and the tool versions. Check host, Rust commit, registry source and build overrides. Do not edit expected digests or substitute downloaded files. Cross-host equality is not assumed.

## 4. Compare with the website

~~~sh
sh compare.sh
~~~

The script checks the local outputs first. It then reads the [web chat loader](https://mirrax12.world/static/js/mx12_web_mls.js?v=mls-r1), checks the import and initialization paths, downloads the two public files into a separate temporary directory and compares their bytes with cmp. It never executes website code. A changed loader, a download failure or different bytes stops comparison. Both MATCH lines are required.

~~~text
MATCH mx12_mls_r1.js
MATCH mx12_mls_r1_bg.wasm
~~~

For a session-specific check, open the Network panel in your own browser, disable caching, reload MX12 Chat and open a protected chat. Check the initiator and URLs for the loader and both module requests. Save only the two decoded module response bodies in a separate directory under their exact filenames and compare them with WEB-SHA256SUMS. Do not export an authenticated HAR or share account data. The public URL check alone cannot attest to every session, the surrounding JavaScript, the toolchain or a native app.

## 5. Exercise the local build

With Node.js 22+ run both tests against the files you built.

~~~sh
set -eu
cp verify.mjs verify-state.mjs dist/
node dist/verify.mjs
node dist/verify-state.mjs
~~~

Expect four PASS lines covering both 1 and 79. Record functional results separately from byte equality. See [CHECKS.md](CHECKS.md) for scope and reporting.
