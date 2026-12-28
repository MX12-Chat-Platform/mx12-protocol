# MX12 delivery field guide

[Русский](https://mirrax12.world/documentation/ru/protocol/) · [All types](delivery.txt) · [Strict core requests](schema.json) · [Working client](verify.mjs)

The wire protocol inside the payload follows MLS. The HTTP operations and envelopes below belong to MX12. They require an authorized account and applicable device and context permissions. This is a review reference for MX12 clients. It does not issue third-party API access.

## Reading a trace

1. Resolve the context, then compare the group ID, suite and current epoch. Epoch numbers are meaningful only inside a group.

2. Associate a client message ID with the original immutable outbound bytes. The service assigns a separate delivery ID. If the reply is lost, resend the same envelope. The service compares kind, epoch and payload digest for this group, sender device and client ID.

3. Process incoming membership changes before messages that use the new epoch. A Commit advances the epoch by one. An invitation carries a Welcome for the target device.

4. Acknowledge processed delivery IDs on each device. A phone ACK cannot advance the browser’s local group state or prove a human read the text.

## Operations

Response records show selected fields. All UUIDs and bytes below are synthetic. They illustrate serialization only and cannot be used as MLS messages or key material. See [the local two-client test](README.md#repeat-the-web-check) for an executable exchange.

### 01 · devices

Lists active devices on your account. Check the package count for the group suite.

~~~text
GET /secure/api/mls/devices/
  in   —
  out  200 { protocol: string, devices: DeviceInfo[] }
~~~

### 02 · register

Register the signing public key. Repeating the same binding returns 200. A different key on the same ID returns 409.

~~~text
POST /secure/api/mls/devices/
  in   Device
  out  201 | 200 { device: DeviceInfo }
~~~

Request

~~~json
{
  "device_id": "00000000-0000-4000-8000-000000000001",
  "signature_public_key": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8",
  "display_name": "Test A"
}
~~~

### 03 · packages

Supply public material for enrolment. Publishing a previously accepted package returns 409.

~~~text
POST /secure/api/mls/devices/{device_id}/key-packages/
  in   Packages
  out  201 { published: integer, expires_at: timestamp }
~~~

Request

~~~json
{
  "key_packages": [
    {
      "ciphersuite": 1,
      "key_package": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3BxcnN0dXZ3eHl6e3x9fn8",
      "proof": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw"
    }
  ]
}
~~~

### 04 · directory

With optional=1 an absent group returns null. Compare eligible devices against current membership.

~~~text
GET /secure/api/mls/contexts/{kind}/{context_id}/group/
  in   query optional=1
  out  200 { group: GroupInfo, directory: Directory } | { group: null }
~~~

Response

~~~json
{
  "group": null
}
~~~

### 05 · create

The creator selects the suite. On a creation conflict, fetch the group again and check its ID and suite.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/group/
  in   Group
  out  201 { group: GroupInfo }
~~~

Request

~~~json
{
  "creator_device_id": "00000000-0000-4000-8000-000000000001",
  "group_id": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYX",
  "ciphersuite": 1
}
~~~

### 06 · claim

Keep reference for the Welcome. Refresh the directory on retry_sync. An empty pool requires replenishment.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/key-packages/{target_device_id}/claim/
  in   Claim
  out  200 { device_id: uuid, credential_identity: base64url, reference: string, ciphersuite: integer, key_package: base64url } | { retry_sync: true }
~~~

Request

~~~json
{
  "requester_device_id": "00000000-0000-4000-8000-000000000001"
}
~~~

### 07 · send

The example records server acceptance. If the response is lost, retry the original envelope with the same ID.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/messages/
  in   Delivery
  out  201 Accepted | 200 Duplicate | 409 Conflict
~~~

Request

~~~json
{
  "sender_device_id": "00000000-0000-4000-8000-000000000001",
  "client_message_id": "00000000-0000-4000-8000-000000000003",
  "kind": "application",
  "epoch": 7,
  "payload": "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"
}
~~~

Response

~~~json
{
  "delivery_message_id": 401,
  "kind": "application",
  "epoch": 7,
  "new_epoch": null,
  "welcome_message_ids": []
}
~~~

### 08 · inbox

Up to 200 entries in creation order. A lagging device can receive relevant commits again through after_epoch.

~~~text
GET /secure/api/mls/contexts/{kind}/{context_id}/devices/{device_id}/inbox/
  in   query after_epoch=7
  out  200 { group: GroupInfo, recover_empty: boolean, retry_requested: boolean, messages: InboxItem[] }
~~~

### 09 · ack

Acknowledge processed records for one device. Repeating an ACK can return zero.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/devices/{device_id}/ack/
  in   Ack
  out  200 { acknowledged: integer }
~~~

Request

~~~json
{
  "delivery_message_ids": [
    401
  ]
}
~~~

Response

~~~json
{
  "acknowledged": 1
}
~~~

### 10 · recover

For eligible members. A request references a device package. A newer request can supersede it.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/recovery/
  in   Recovery
  out  200 { recovery_nonce: uuid, requested_at: timestamp }
~~~

Request

~~~json
{
  "device_id": "00000000-0000-4000-8000-000000000002",
  "key_package_reference": "sample-reference"
}
~~~

### 11 · upload

Submit ciphertext or an authorized forwarding reference. The recipient uses the destination attachment ID.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/attachments/
  in   multipart Upload | Reuse
  out  201 FileInfo
~~~

### 12 · download

Check encrypted size and digest against the expected values before processing.

~~~text
GET /secure/api/mls/contexts/{kind}/{context_id}/attachments/{attachment_id}/
  in   query device_id=uuid
  out  200 binary
~~~

### 13 · once-upload

Direct chat. Use 0 for one opening, 30 or 60 for a timed window in seconds.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/once-upload/
  in   multipart OnceUpload
  out  201 FileInfo
~~~

### 14 · once

status reads state. open consumes access or starts a window. Timed access requires window_v=1. The data field carries ciphertext in standard Base64.

~~~text
POST /secure/api/mls/contexts/{kind}/{context_id}/once/
  in   Once
  out  200 { states: Map<uuid, string>, meta: Map<uuid, Window> } | OnceResult
~~~

Request

~~~json
{
  "device_id": "00000000-0000-4000-8000-000000000002",
  "action": "status",
  "ids": [
    "00000000-0000-4000-8000-000000000004"
  ]
}
~~~

## Conflict handling

| Signal | Client decision |
|---|---|
| duplicate with delivery ID | Reconcile the existing record. Do not create another outbox entry. |
| stale epoch | Read the directory and process pending commits in order. |
| session_changed | Refresh group ID before using local state. |
| commit_required | Reconcile membership or complete rotation according to reason. |
| recipient_not_ready | Keep the pending item while the recipient device enrols. |
| recovery_superseded | Refresh the recovery request and discard the stale nonce. |

~~~text
# Optional MX12 extensions outside the strict JSON request examples
Claim.expected_epoch?: integer
Delivery.expected_group_id?: base64url
Delivery.recovery?: { device_id: uuid, nonce: uuid }
Delivery.notify_message?: boolean

# Selected HTTP 409 alternatives
{ "error": "session_changed" }
{ "detail": "MLS epoch is stale.", "current_epoch": 8 }
{ "error": "commit_required", "reason": "membership_changed" }
{ "error": "commit_required", "reason": "epoch_rotation_due" }
{ "error": "recipient_not_ready" }
{ "error": "recovery_superseded" }
~~~

## Outside this profile

Internal calls use LiveKit media rooms. MX12 issues room keys and access tokens. Four symbols provide a room comparison aid. They do not independently establish identity or confidentiality from the key distributor. External telephone calls additionally involve carriers.

[Security boundaries](https://mirrax12.world/documentation/en/security/) · [Review scope](AUDIT.md) · [Private reporting](SECURITY.md)
