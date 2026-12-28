# Verify the MX12 public reference

[Release v1.0.0](https://github.com/MX12-Chat-Platform/mx12-protocol/releases/tag/v1.0.0) · [Web verification](https://mirrax12.world/documentation/en/releases/) · [History](CHANGELOG.md)

**Current branch** — use the [review checklist](CHECKS.md) and [combined commands](README.md#repeat-the-web-check) from the exact revision under review. The two-test procedure requires both scripts in its signed manifest.

**Historical tag** — download the source archive for v1.0.0 from Releases and extract it into an empty directory. Run the commands from the extracted root. Alternatively check out the release tag in a clean clone. Use OpenSSL 3 and shasum on macOS or Linux. No account or production keys are needed.

1. Confirm the expected version in CHANGELOG.md. Compare the SHA-256 fingerprint of the DER-encoded SubjectPublicKeyInfo with a copy you trust independently. The [site](https://mirrax12.world/documentation/en/releases/) publishes the same fingerprint.
2. Verify the detached ECDSA P-256/SHA-256 signature over the exact bytes of SHA256SUMS.
3. Only after successful signature verification, check all listed files. Stop on any difference, missing file or unexpected addition.

~~~sh
set -eu
expected=66b494caab5b1870acd0126f2f8e90da735dd21d40b9dc0964e25b5f436a88de
actual=$(openssl pkey -pubin -in release.pem -outform DER | openssl dgst -sha256 -r | cut -d ' ' -f 1)
test "$actual" = "$expected"
openssl dgst -sha256 -verify release.pem -signature SHA256SUMS.sig SHA256SUMS
shasum -a 256 -c SHA256SUMS
~~~

Expect **Verified OK** followed by OK for each listed file. A fingerprint copied solely from the same download does not independently authenticate a publisher. The signature covers manifest entries, not the Git tag, archive packaging, extra files, app binaries, upstream audits or future versions. It is a classical signature, separate from MLS device keys. The repository's web module test checks a separate pair of asset hashes.

## Changes and key replacement

Create a new version for changed artifacts. Keep historical manifests and signatures available. For a key change, check the dated transition notice and fingerprint on the site and GitHub. If the previous key is suspected compromised, pause verification and obtain independent confirmation through [support](https://mirrax12.world/support/). Never trust a replacement solely because it arrived with a download.
