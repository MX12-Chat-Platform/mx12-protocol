# MX12 independent review

**Status for v1.0.0 — scope proposed. No independent report for MX12 is published here.** Version numbers in this repository identify the engineering reference. They do not identify app releases.

[Web scope](https://mirrax12.world/documentation/en/audit/) · [Private reporting](SECURITY.md) · [Releases](CHANGELOG.md)

## What can be reproduced today

Use [CHECKS.md](CHECKS.md) for the evidence matrix, stop conditions and result record on the current branch. The original tag has only the first test.

The [web check](verify.mjs) runs two temporary clients with the pinned browser module. It covers Welcome, application messages, snapshot restore, a membership epoch update and a reply. A passing test does not audit code, attest to deployed server behavior or certify mobile builds. An upstream OpenMLS review covers the upstream scope only.

### Rebuild evidence

Run the [isolated build](BUILD.md) from a verified checkout and record the comparison timestamp and host. Capture the actual asset URLs loaded by your own browser. Coverage ends at the exported WASM interface. Review of application storage, device enrollment, delivery and media still requires separate evidence.

## Proposed independent engagement

| Area | Evidence requested |
| --- | --- |
| Identity and permissions | Confirm device enrollment, account binding, participant checks, revocation and channel permissions using isolated fixtures. |
| MLS integration | Trace KeyPackage issuance and claims, Welcome processing, epoch transitions, retries and recovery. Confirm removal semantics and limits on access to historical messages. |
| Hybrid secret chats | Confirm suite selection at group creation and persistence on web, iOS and Android. Document the exact X-Wing and MLS draft revisions. Check unsupported-client handling, explicit failure without silent fallback, and Premium entitlement changes. |
| Local state and attachments | Review snapshot handling, storage APIs, backup boundaries, file access, expiry, forwarding and deletion semantics. |
| Release evidence | Map immutable source revisions to JS/WASM, native libraries and signed builds. Record exclusions and dependencies for every platform. |

The base profile is 0x0001. The optional hybrid profile 0x004F combines X25519 and ML-KEM-768 for key establishment. Both use Ed25519 signatures. The release signature in this repository uses ECDSA P-256 and is independent of chat encryption. No claim of complete post-quantum protection is made. [RFC 9420](https://www.rfc-editor.org/rfc/rfc9420) · [IETF hybrid MLS draft](https://datatracker.ietf.org/doc/draft-ietf-mls-pq-ciphersuites/)

## Publication criteria

A future report should name the reviewer, review dates, tested commits and build hashes, scope, exclusions, severity model, remediation and retest status. Link to reviewer-hosted evidence where permitted. Separate unresolved findings from independently retested fixes. Redact operational details and personal information. This scope does not authorize testing of any live service.
