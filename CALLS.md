# MX12 private calls · media profile v1

This note covers new direct and group calls between compatible MX12 clients. It supersedes the historical call descriptions in the signed r1 README and CHECKS files. The r1 checksums cover the listed messaging artifacts only. They do not attest to this document, the call module, a complete client or a running server.

## What participants should do

Compare the participant list, displayed profile and all 16 emoji in order over an independent trusted channel. The five visible during a call are a preview. Cancel if any value differs or you cannot check it. Never share a key, ticket or access token.

## Protocol flow

1. The initiator starts a fresh call with a fixed roster of 2–16 accounts. Each participant accepts on one device. Changing membership requires a new call.
2. The application service checks account access, membership and a short-lived exchange ticket. It relays MLS KeyPackages, Welcome and tree data. The media key is derived on the participating clients.
3. The standard profile uses X25519. A Premium initiator selects the hybrid profile through the service policy (X25519 + ML-KEM-768). Ed25519 signatures remain classical. Verify the displayed mode.
4. Clients derive separate media and verification values through MLS exporters. Each user compares three rows of 5, 5 and 6 emoji. Software records confirmations but cannot tell whether a human actually compared them.
5. Once all confirmations arrive, the service issues short-lived LiveKit admission tokens. Clients encrypt media frames. A room token alone cannot decrypt audio, video or screen sharing. The token expiry controls initial admission, not call duration.

## Trust boundary

The service can manage room access, see membership and connection metadata, and interrupt calls. The normal exchange gives neither the application server nor the media forwarder the media key. This relies on authentic clients and independent verification. It does not prevent a participant recording a call, device compromise or delivery of modified web code. A matching account ID alone does not prove device identity. External phone calls, broadcasts and calendar meetings are outside this scope.

## Review with test accounts

- Confirm cancellation prevents media startup, including when one participant declines.
- Verify incompatible versions require an update with no plaintext fallback. Reload an older open browser tab before trying again.
- Compare every symbol across clients. Test directions separately and check audio and decoded frames after a network change.
- Report issues privately through [Security](https://github.com/MX12-Chat-Platform/mx12-protocol/security). Omit live credentials and user data.

[Call guide](https://mirrax12.world/documentation/en/security/#calls) · [Architecture](https://mirrax12.world/documentation/en/architecture/#call-design) · [Review scope](https://mirrax12.world/documentation/en/audit/#call-review) · [MLS specification](https://www.rfc-editor.org/rfc/rfc9420.html)
