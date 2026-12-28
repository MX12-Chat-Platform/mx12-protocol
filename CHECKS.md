# Reviewing MX12 from a clean checkout

[Run both checks](README.md#repeat-the-web-check) · [Signed snapshots](RELEASES.md) · [Private reporting](SECURITY.md) · [Review scope](AUDIT.md)

For iOS and Android follow [the mobile procedure](NATIVE.md). Separate host test results, target byte matches and app release evidence in your report. The Node.js instructions below cover the browser only.

## 1. Establish the input

Use a separate folder, no production credentials and a clean Node.js environment. Record the full commit ID with `git rev-parse HEAD`. Use the manifest, key and signature from that same checkout. A tag and the current branch may describe different tests. Keep the original tag intact.

Confirm the SHA-256 fingerprint of the DER public key with the publisher through a channel you already trust. The site and the repository are useful cross-checks, but their agreement alone cannot establish independent trust. Without that confirmation record **publisher unconfirmed**. Do not run downloaded code until the trust decision is resolved.

Inspect the manifest for the expected filenames, then follow the README commands. The detached signature authenticates the manifest under the selected key. The manifest binds the scripts to their bytes. Each script pins the browser assets before importing them. The assets are fetched from the live site and can change. A mismatch means stop and identify the matching release.

### Rebuild the module

[BUILD.md](BUILD.md) describes an additional source-to-artifact check for the browser module. Record the compiler, host target, wasm-bindgen version and both output digests. Report MATCH only after compare.sh completes. A byte match and a functional PASS answer different questions.

## 2. Match evidence to claims

| Question | Evidence available here | Remaining evidence |
| --- | --- | --- |
| Did both web fixtures exchange application messages? | verify.mjs compares recovered bytes for each profile | No live delivery or native client involved |
| Does state survive a lifecycle change? | verify-state.mjs compares public identities and epochs after in-memory restoration and checks both directions | Filesystem persistence, OS key storage and backup behavior require device tests |
| What does profile 79 demonstrate? | Successful exchange with the supplied suite selector | Exact implementation and draft revision require build provenance and review. Ed25519 remains classical |
| Does a phone ACK apply to a browser? | DELIVERY.md describes separate device queues | Reproduce in an isolated deployment with two devices and recorded server receipts |
| Who distributes call keys? | MX12 provides the room key and access token. Symbols compare the room | Media and signaling require separate review. Neither script places a call |
| Can a reviewer rebuild the app? | Rebuildable browser module, pinned JS/WASM digests, library inventory and covered MPL archives | No complete app source, reproducible build attestation or mapping to store binaries here |

## 3. Record results

Use PASS, FAIL or NOT RUN for each check. A missing prerequisite is NOT RUN. Keep the first failing step and stop there. Share only redacted output through the [private channel](SECURITY.md).

~~~text
Reference commit:
UTC timestamp / OS / Node / OpenSSL:
Independent fingerprint confirmation:
Manifest SHA-256 / signature / file checks:
Web asset digests:
Profile 1 exchange / lifecycle:
Profile 79 exchange / lifecycle:
First failure or missing prerequisite:
Excluded platforms and services:
~~~

Do not attach snapshots, private keys, tokens, production logs or messages. A successful run is a functional observation for the named files. No independent audit is claimed.
