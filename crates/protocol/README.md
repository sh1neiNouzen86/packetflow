# Protocol (M4 slice)

Protocol v1 has bounded Serde metadata envelopes and typed HELLO, START_CAPTURE, STOP_CAPTURE, PACKET_BATCH, SESSION_METADATA, CAPTURE_COMPLETE, EXPORT_REQUEST, ACK and ERROR messages. Parsing rejects unknown fields, unsupported versions and oversized metadata.

M4 adds the authenticated pairing and transport state machines in `src/`:

- `pairing` — single-use QR pairing secret (`QrPayload` URI round-trip, `PairingStore` issue/consume: one pairing per device, 3 failed attempts invalidates, TTL capped at 3600 s). The store keeps only the digest of a secret, never the secret. Secrets are generated in-crate with vetted entropy (`PairingSecret::generate`, via `rand`); callers may still supply their own via `PairingSecret::from_entropy`.
- `tls` — pinned TLS 1.3 identity: `PinnedIdentity` constant-time fingerprint comparison, `require_tls13` (anything but TLS 1.3 fails closed), `authenticate` (consumed pairing fingerprint + matching peer fingerprint + TLS 1.3). No handshake or certificate parsing lives here; that is `rustls` in the calling app.
- `grants` — explicit session-control grants (`GrantStore::authorize` fails closed on unknown device/session, expiry, revocation, or missing scope). No control message acts without a live grant.
- `framing` — bounded versioned binary framing (`PF01` magic, version, kind, 1 MiB payload cap) with an incremental `FrameDecoder`. `Control` frames carry a JSON `Envelope`; `Batch` frames carry raw binary bytes.
- `sequence` — monotonic per-session sequencing: `InboundSequence` gap detection (`missing()` lists exact sequences to retransmit) and `AckTracker` (at most 256 unacknowledged batches, `unacked_older_than` for retransmit, `resynchronize` after reconnect).
- `backoff` — capped exponential reconnect backoff: 250 ms base, doubling, 30 s cap, 8 attempts, then the caller must stop and surface the failure.
- `reconcile` — completed-file reconciliation: `FileManifest` (per-chunk + total digests) and `Reconciler` (verified receipt, `missing_chunks`, coalesced `missing_ranges` repair plan). A file is complete only when every chunk verifies.

## What this crate does not do

No TLS handshake, Bonjour/mDNS discovery, or WebSocket stack. Hashing and randomness use vetted crates in this crate (`sha2` via `sha256_digest`, `rand` via `PairingSecret::generate`); callers may still supply their own digest/entropy via `DigestFn` / `PairingSecret::from_entropy`. Until `rustls` is wired by the calling app, no peer is authenticated and no transport here may be called secure. Plaintext transport is never labelled secure.

## Dependencies

`sha2` 0.10.9, `rand` 0.9.5 and `rustls` 0.23.48 (ring 0.17.14 provider) are workspace dependencies, pinned in `Cargo.lock`, with license texts under `licenses/`. Digests use `sha2::Sha256` via `sha256_digest`, secrets use `rand` via `PairingSecret::generate`, and the TLS 1.3 provider comes from `tls::crypto_provider`; callers may still pass their own digest/entropy via `DigestFn` / `PairingSecret::from_entropy`. The smoke example (`examples/pairing_smoke.rs`) exercises the state machines with a labelled demo-only non-cryptographic digest and must not be mistaken for production wiring.
