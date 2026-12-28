# MX12 Chat Platform

**Web · iOS · Android** &nbsp; / &nbsp; Public engineering reference · v1

[Platform](https://mirrax12.world/) · [Documentation](https://mirrax12.world/documentation/en/) · [Русский](https://mirrax12.world/documentation/ru/) · [FAQ](https://mirrax12.world/documentation/en/faq/)

MX12 combines a messenger with optional tools for communication, travel and teamwork. A user can start with a conversation, join a call, schedule a meeting and organize work in a shared workspace. Each service has its own access boundary.

This repository contains selected protocol definitions, a runnable web client check, licensing records and source archives for covered third-party libraries. The application, deployment configuration and account data remain private.

[Review checklist and evidence boundaries](CHECKS.md) · [Reproduce the checks](#repeat-the-web-check)

## Rebuild the iOS and Android encryption module

[Mobile guide](NATIVE.md) · [Rust client + 10 tests](mobile.rs) · [Four target digests](NATIVE-SHA256SUMS) · [Verification on the site](https://mirrax12.world/documentation/en/verify/#native)

Verify the signed manifest first. Build two ARM64 static archives for iPhone and Simulator, plus Android ARM64 and x86-64 shared libraries. Compare each output before packaging. This check covers a standalone library. The mobile apps, signing credentials and server remain private.

## Rebuild the browser encryption module

[Build and compare](BUILD.md) · [Web bindings](web.rs) · [MLS adapter](mls.rs) · [Pinned dependencies](Cargo.lock) · [Expected output](WEB-SHA256SUMS)

The isolated Rust crate builds the two browser assets used by the MX12 web chat loader. The build reads local source and locked crates. Only the separate comparison step contacts the website. Verify the signed inputs and follow the toolchain instructions in BUILD.md first.

~~~sh
sh rebuild.sh
sh compare.sh
~~~

The comparison checks both files byte for byte and checks the public loader references. It covers this browser module only. The app, account services, delivery backend, storage integration and mobile projects remain private.

## Security and releases

[Report privately](SECURITY.md) · [Independent review status](AUDIT.md) · [Signed v1.0.0](https://github.com/MX12-Chat-Platform/mx12-protocol/releases/tag/v1.0.0) · [Verify the signature](RELEASES.md) · [Change history](CHANGELOG.md)

The first signed public reference covers documentation and the local test kit. Before running a downloaded script, [verify the release](https://mirrax12.world/documentation/en/releases/) using an independently confirmed fingerprint. The proposed [MX12 review](https://mirrax12.world/documentation/en/audit/) includes hybrid secret chats and cross-device behavior. No independent MX12 audit result is claimed.

## Follow a delivery

[Field guide with all 14 operations](DELIVERY.md) · [Request and response types](delivery.txt) · [Русская схема](https://mirrax12.world/documentation/ru/protocol/)

A **client message ID** identifies an outbound attempt within one group and sender device. A **delivery ID** identifies the stored record. The recipient’s phone and browser process their own inboxes. Neither server acceptance nor a device ACK tells you that a person read a message.

| Scenario | Start here | What to check |
| --- | --- | --- |
| Start a protected chat | [Group directory](https://mirrax12.world/documentation/en/protocol/#directory-op) | Group ID, suite, enrolled devices and outstanding membership changes |
| Response lost on send | [Retry handling](DELIVERY.md#conflict-handling) | Reconcile the original envelope and delivery ID |
| Phone ahead of web | [Device inbox](https://mirrax12.world/documentation/en/protocol/#inbox-op) | Local epoch, pending commits and per-device ACKs |
| Review a call | [Calls and media](https://mirrax12.world/documentation/en/messaging/#messaging-3) | Room symbols, microphone, routing and call lifecycle |

**Call boundary.** MX12 issues media room keys and access tokens. The four symbols help participants compare a room. A match alone cannot establish identity. The MLS web check covers message processing only.

## Start here

| Goal | Resource |
| --- | --- |
| Follow a message across devices | [Architecture](https://mirrax12.world/documentation/en/architecture/) |
| Inspect the delivery API | [Compact listing](delivery.txt) · [JSON Schema](schema.json) · [Field guide](https://mirrax12.world/documentation/en/protocol/) |
| Evaluate trust boundaries | [Security](https://mirrax12.world/documentation/en/security/) · [Verification script](verify.mjs) |
| Integrate a workspace service | [AI and API](https://mirrax12.world/documentation/en/partners/) · [OpenAPI](https://mirrax12.world/api/ai/v1/openapi.json) |
| Read the reference as text | [Index](https://mirrax12.world/llms.txt) · [Full text](https://mirrax12.world/llms-full.txt) |
| Reproduce the client check | [Verification guide](https://mirrax12.world/documentation/en/verify/) · [Test source](verify.mjs) |
| Check distribution terms | [Licenses and sources](https://mirrax12.world/documentation/en/licenses/) · [Dependency inventory](components.json) |

## Platform map

| Area | Services |
| --- | --- |
| Communication | Personal and group chats, channels, voice and video calls, screen sharing, live streams |
| Workspace | CRM, mail, cloud documents, shared folders, calendar and business notes |
| Discovery | Diaspora communities, people nearby, specialist directory, dating and random conversations |
| Travel and events | eSIM, virtual numbers, Event Space map, favorites and tickets where inventory is available |
| Account | Sessions, privacy, balance, subscription and support |

[Pro mode](https://mirrax12.world/documentation/en/extensions/) changes the visible tools. [Premium](https://mirrax12.world/documentation/en/premium/) changes entitlements and limits. Carrier services and partner inventory depend on the offer and region.

## How an MLS conversation works

~~~mermaid
sequenceDiagram
    participant A as Existing device
    participant R as Delivery service
    participant B as Joining device
    B->>R: Publish device KeyPackage
    A->>R: Claim KeyPackage
    A->>R: Commit and Welcome
    R->>B: Welcome via inbox
    A->>R: Application ciphertext for epoch n
    R->>B: Deliver envelope
    B->>B: Validate and decrypt locally
    B->>R: Acknowledge receipt
~~~

Each joined device maintains group state. A Commit advances the epoch. A newly authenticated session still needs valid group state. An acknowledgement records device receipt and cannot establish that a human read the text.

A timeout can leave the outcome unknown. Retry an identical envelope with the original client_message_id. For a stale epoch, process pending commits before creating a new envelope. Rejoining a group cannot guarantee recovery of historical messages.

### Cryptographic profiles

| Suite | Key establishment | AEAD | Hash | Signature |
| --- | --- | --- | --- | --- |
| 0x0001 | X25519 | AES-128-GCM | SHA-256 | Ed25519 |
| 0x004F | X-Wing (X25519 + ML-KEM-768) | AES-128-GCM | SHA-256 | Ed25519 |

The client reference uses OpenMLS 0.9.0. See [RFC 9420](https://www.rfc-editor.org/rfc/rfc9420) and the [hybrid MLS draft](https://datatracker.ietf.org/doc/draft-ietf-mls-pq-ciphersuites/). Hybrid mode changes key establishment. Signatures remain classical. Enabling Premium does not migrate existing groups.

### What each party can observe

- **Clients** handle plaintext and sensitive state. Compromised endpoints, modified web code or captures by recipients can expose content.
- **Delivery** processes ciphertext and routing information including identifiers, timing, sizes, epoch and packet kind. Device identity depends on registration and the directory.
- **Other services** have separate security models. MLS results do not establish end-to-end protection for WebRTC media, support submissions, external email or connected providers.
- **Integrations** act within granted permissions. Keep secrets on a backend, start with read-only scopes, restrict IP ranges and review logs. The AI v1 specification exposes no personal MLS chat read operation.

## Repeat the web check

Use a fresh checkout of this revision. Record the commit ID. The historical v1.0.0 tag contains the original test only. Follow [the review checklist](CHECKS.md) to confirm the publisher fingerprint through an independent trusted channel first. Review both scripts before running. Use Node.js 22+, OpenSSL 3, curl and shasum in a clean shell. Stop on any error.

~~~sh
set -eu
expected=66b494caab5b1870acd0126f2f8e90da735dd21d40b9dc0964e25b5f436a88de
actual=$(openssl pkey -pubin -in release.pem -outform DER | openssl dgst -sha256 -r | cut -d ' ' -f 1)
test "$actual" = "$expected"
openssl dgst -sha256 -verify release.pem -signature SHA256SUMS.sig SHA256SUMS
shasum -a 256 -c SHA256SUMS
for file in verify.mjs verify-state.mjs; do
  grep -Fx "$(shasum -a 256 "$file")" SHA256SUMS
done
work=$(mktemp -d)
cp verify.mjs verify-state.mjs "$work/"
cd "$work"
for file in mx12_mls_r1.js mx12_mls_r1_bg.wasm; do
  curl --proto '=https' --proto-redir '=https' -fsSLO "https://mirrax12.world/static/js/$file"
done
node verify.mjs
node verify-state.mjs
~~~

After **Verified OK** and the file checks, expect

~~~text
PASS 1 Welcome / Application / Restore / Commit / Reply
PASS 79 Welcome / Application / Restore / Commit / Reply
PASS 1 Cancel / Restart both / Bidirectional
PASS 79 Cancel / Restart both / Bidirectional
~~~

[verify-state.mjs](verify-state.mjs) restores a staged rotation, cancels it locally, checks the unchanged epoch, completes another rotation and restores both clients. Each client sends a fresh message to its peer. No production data or credentials are required.

Each script checks pinned asset digests before loading the module. It creates two ephemeral clients in memory. No production account or message is involved. Stop on a digest mismatch and verify the intended version. This functional check cannot attest to server behavior, native binary provenance or an independent security audit.

### What a passing result establishes

| Stage | Observable result | Outside this test |
| --- | --- | --- |
| Load | The downloaded JS and WebAssembly match digests pinned in the script | Independent source-to-binary provenance |
| Join | A second in-memory client processes Welcome and obtains the same group ID | Production identity checks and device enrollment |
| Exchange | The peer recovers a random application message | Network availability, push notifications and receipt timing |
| Restore | A pending rotation survives a snapshot round trip | Operating system storage protection |
| Commit | Both clients advance to the same next epoch and a reply decrypts | All possible group changes or an independent audit |

For a repeatable review, record the Git commit, Node.js version and the two PASS lines. The [initial snapshot](https://github.com/MX12-Chat-Platform/mx12-protocol/tree/6d6524a2118b239ca8ac43ed6c99cf55474d82e5) fixes the reference files. The public web assets may change independently. If a hash differs, stop and compare the release before running anything. Checksums from a single publisher are useful for detecting drift, not for independently authenticating that publisher.

## Reading the schema

Use the endpoint mapping in [schema.json](schema.json) to select a POST definition. Enable UUID format checking. The profile covers selected JSON request envelopes. Binary fields use unpadded base64url. Server authorization, group state transitions and cryptographic validity require additional checks. The [compact listing](delivery.txt) is explanatory notation, not a wire codec.

### Inspect a request locally

This example reads the delivery definition from disk using Node.js. It needs no credentials and makes no network requests.

~~~sh
node -e 'const s = require("./schema.json"); console.log(s.$defs.Delivery.required)'
~~~

The base fields are `sender_device_id`, `client_message_id`, `kind`, `epoch` and `payload`. A Commit also requires `new_epoch`. The server checks its relationship to the current epoch separately.

## Third-party software

[Inventory](components.json) · [Notices](notices.txt) · [MPL source archives](mpl-sources.zip) · [Checksums](SHA256SUMS)

The inventory covers Rust dependencies for the web, iOS and Android MLS client snapshot, including procedural macros. It is a partial application inventory. Unzip the archive and extract individual .crate files with tar -xzf. Third-party terms remain in effect. Public documentation does not confer rights to proprietary MX12 application code.

## Reporting problems

Use [MX12 support](https://mirrax12.world/support/) for private reports. Include a synthetic example, platform, version, expected behavior and observed result. Keep account identifiers, access tokens, recovery codes, private messages and MLS snapshots out of public issues.
