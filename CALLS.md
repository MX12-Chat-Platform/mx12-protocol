# MX12 private calls · media profile v1

This note covers new direct and group calls between compatible MX12 clients. It supersedes the historical call descriptions in the signed r1 README and CHECKS files. The r1 checksums cover the listed messaging artifacts only. They do not attest to this document, the call module, a complete client or a running server.

## What participants should do

Answer normally. Encryption starts automatically once all devices are ready. Tap the five emoji to view all 16 in a single grid. You can read them aloud row by row. For independent verification compare the roster and all symbols over a separate trusted channel. End the call if they differ. Never share a key, ticket or access token.

## Direct and group calls

A direct call has two accounts. A group uses the same encrypted media flow with a fixed roster of up to 16 accounts, one device per account. Every invitee must answer. If someone cannot join, start another call with the available participants. A departure ends the session. A new roster requires a new call and a fresh key.

| Stage | Client behavior |
| --- | --- |
| Ringing | No conversation timer. |
| Connecting | A small lock and moving arc indicate setup. The client checks membership, call ID and profile and derives its keys locally. |
| Ready | All devices have signaled key readiness. This allows room admission without manual comparison. |
| Connected | The local timer starts when the encrypted room is joined and at least one remote participant is present. Tap the emoji for optional comparison. |

The clock measures connection time. It cannot establish microphone activity, intelligibility or identity. A reconnect within the same session preserves the original start. History counts from server-side key readiness and can include additional room admission time.

## Protocol flow

1. The initiator starts a fresh call with a fixed roster of 2–16 accounts. Each participant accepts on one device. Changing membership requires a new call.
2. The application service checks account access, membership and a short-lived exchange ticket. It relays MLS KeyPackages, Welcome and tree data. The media key is derived on the participating clients.
3. The standard profile uses X25519. A Premium initiator selects the hybrid profile through the service policy (X25519 + ML-KEM-768). Ed25519 signatures remain classical.
4. Clients derive separate media and verification values through MLS exporters. After local checks, each client signals key readiness automatically. This signal does not attest to human comparison or authenticate the peer independently.
5. Once all clients signal readiness, the service issues short-lived LiveKit admission tokens. Clients encrypt media frames. A room token alone cannot decrypt audio, video or screen sharing. The token expiry controls initial admission, not call duration.

## Trust boundary

The service can manage room access, see membership and connection metadata, and interrupt calls. The normal exchange gives neither the application server nor the media forwarder the media key. This assumes authentic clients. Without independent comparison, peer identity remains unconfirmed. It does not prevent a participant recording a call, device compromise or delivery of modified web code. A matching account ID alone does not prove device identity. External phone calls, broadcasts and calendar meetings are outside this scope.

## Review with test accounts

- Test a direct call and a group. Delay one participant and check that no timer runs during setup. Confirm the timer starts once and survives a duplicate connection event.
- Confirm cancellation prevents media startup, including when one participant declines.
- Verify incompatible versions require an update with no plaintext fallback. Reload an older open browser tab before trying again.
- Compare every symbol across clients. Test directions separately and check audio and decoded frames after a network change.
- Report issues privately through [Security](https://github.com/MX12-Chat-Platform/mx12-protocol/security). Omit live credentials and user data.

[Call guide](https://mirrax12.world/documentation/en/security/#calls) · [Architecture](https://mirrax12.world/documentation/en/architecture/#call-design) · [Review scope](https://mirrax12.world/documentation/en/audit/#call-review) · [MLS specification](https://www.rfc-editor.org/rfc/rfc9420.html)
