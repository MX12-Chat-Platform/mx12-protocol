# Reproduce the mobile MLS library · r1

[Русский](https://mirrax12.world/documentation/ru/verify/#native) · [English](https://mirrax12.world/documentation/en/verify/#native) · [Rust source and tests](mobile.rs) · [Expected bytes](NATIVE-SHA256SUMS)

This kit builds only the Rust MLS library with its UniFFI exports. It contains no Swift or Kotlin app, account service, transport, signing identity or deployment configuration. MX12 permits inspection, local compilation and verification of its module and reserves other rights. [Third-party terms](notices.txt) apply independently.

## Verify before running

Use a clean checkout of the exact commit listed on the verification page. Record the full ID. Use OpenSSL 3 and shasum. Confirm the publisher fingerprint independently using [release guidance](RELEASES.md). Stop on any difference. Review the scripts, Cargo inputs and source before executing them.

~~~sh
set -eu
git rev-parse HEAD
expected=66b494caab5b1870acd0126f2f8e90da735dd21d40b9dc0964e25b5f436a88de
actual=$(openssl pkey -pubin -in release.pem -outform DER | openssl dgst -sha256 -r | cut -d ' ' -f 1)
test "$actual" = "$expected"
openssl dgst -sha256 -verify release.pem -signature SHA256SUMS.sig SHA256SUMS
shasum -a 256 -c SHA256SUMS
for f in mobile.rs mobile-Cargo.toml mobile-Cargo.lock uniffi-bindgen.rs native.sh mobile-build.sh NATIVE-SHA256SUMS; do
  grep -Fx "$(shasum -a 256 "$f")" SHA256SUMS
done
~~~

## Build offline after fetching

Reference host is Apple Silicon macOS with Xcode 26.6 (17F113), iOS SDK 26.5, Android NDK r28c (28.2.13676358), Rust 1.98.1 and its bundled Cargo. Use the default rustup host and a clean Cargo configuration. Set ANDROID_NDK_HOME if the NDK is outside the standard macOS SDK directory. The Android linker targets API 26. The iOS library deployment target is 15.0, independent of the app minimum.

~~~sh
set -eu
rustup toolchain install 1.98.1 --profile minimal
export RUSTUP_TOOLCHAIN=1.98.1
rustup target add aarch64-apple-ios aarch64-apple-ios-sim aarch64-linux-android x86_64-linux-android
sh native.sh fetch
sh native.sh test
sh native.sh all
~~~

For one platform replace all with ios or android and install only its two targets. The helper stages a separate Cargo project under native-out so the web crate stays unchanged. Only fetch needs registry access after tool installation. The host tests exercise synthetic clients, both profiles (1 and 79), restart, device recovery and group operations. Expect ten tests to pass. No test contacts MX12 or needs a real device snapshot.

## Compare the right files

Expect four OK lines for all, two for a single platform. Compare bytes under native-out/dist with the paths in [NATIVE-SHA256SUMS](NATIVE-SHA256SUMS). Repeat in a second clean checkout. Report mismatches with commit, target, tool versions and hashes only.

| Target directory | Module input to packaging |
| --- | --- |
| aarch64-apple-ios | ios-arm64/libmx12_openmls.a inside the XCFramework |
| aarch64-apple-ios-sim | ios-arm64-simulator/libmx12_openmls.a inside the XCFramework |
| aarch64-linux-android | jniLibs/arm64-v8a/libmx12_openmls.so |
| x86_64-linux-android | jniLibs/x86_64/libmx12_openmls.so |

The signature binds the expected library hashes to the publisher. A matching rebuild confirms reproducibility for those inputs. It cannot establish which app version shipped. On iOS the linker incorporates selected objects into the executable. There is no standalone archive to extract from an installed app. A reviewer needs a build record tying the pre-link archive digest to that signed release.

For an Android APK containing the corresponding ABI, compare the uncompressed entry locally. Select the correct split if applicable.

~~~sh
set -eu
unzip -p "$APK" lib/arm64-v8a/libmx12_openmls.so > native-out/package-arm64.so
cmp native-out/package-arm64.so native-out/dist/aarch64-linux-android/libmx12_openmls.so
~~~

A missing entry or different bytes means the comparison did not pass. Packaging may strip symbols. Request the exact release and packaging record before drawing conclusions. No equivalence with a store build is asserted here. Neither the manifest nor the functional tests verify app storage, networks, account authorization, media or the toolchain itself.
