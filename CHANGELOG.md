# MX12 engineering reference changes

[Release verification](RELEASES.md) · [Web history](https://mirrax12.world/documentation/en/releases/) · [Security policy](SECURITY.md)

## Main · mobile module r1

Added the isolated Rust client, UniFFI exports, host tests, pinned Cargo inputs and pre-packaging hashes for four targets. [Mobile verification](NATIVE.md) explains the limits of the comparison. The [web-only revision](https://github.com/MX12-Chat-Platform/mx12-protocol/tree/66c957e24b87957e9b5b2f8b2894b37665c9cbac) remains available.

## Main · browser module r1

Added the standalone browser encryption crate, locked dependencies, build instructions and byte comparison. Web tests now pin the r1 JS and WASM assets. The public source excludes mobile bindings, desktop and web application code, services and deployment files. The previous verification snapshot remains at 3ebc45538810b5ffada255451ace707b546b3b2f.

## Earlier verification update

Added CHECKS.md and verify-state.mjs. The README now checks the signed manifest and both scripts before loading the pinned assets. The release tag v1.0.0 is unchanged.

## Earlier documentation update

Added DELIVERY.md, expanded delivery.txt with response projections, optional fields and synthetic requests, and linked phone and browser delivery states from the README. The main branch has its own signed manifest. The tagged v1.0.0 snapshot remains unchanged.

## v1.0.0 · 2026-12-28

First signed snapshot of the public reference. Adds a reporting policy, review scope for both MLS profiles, a release public key and a detached signature over the SHA-256 manifest. This release documents existing interfaces. It makes no change to chat ciphersuites, client binaries or production key material.

## Prior snapshots · 2026-12-28

- [0b623a9](https://github.com/MX12-Chat-Platform/mx12-protocol/commit/0b623a93ee1e2dbfa1554cdc7880a95232542b08) — documented test boundaries and local schema inspection.
- [6d6524a](https://github.com/MX12-Chat-Platform/mx12-protocol/commit/6d6524a2118b239ca8ac43ed6c99cf55474d82e5) — initial delivery schema, verification script, component inventory, notices and MPL sources.

The new detached signature covers the manifest in v1.0.0 only. Earlier commits have no such MX12 release signature.
