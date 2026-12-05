//! End-to-end smoke exercise of the M4 protocol state machines.
//!
//! DEMO ONLY: the digest below is a std `DefaultHasher` expansion used
//! solely as a labelled stand-in so the state machines can be exercised
//! without production wiring.
//! It is NOT a cryptographic hash and MUST NOT be used in production;
//! production callers pass `sha256_digest` (`sha2`) as the `DigestFn`. Likewise
//! the pairing secret entropy here is a fixed demo value; production
//! callers use `PairingSecret::generate` (`rand`) or supply entropy via `from_entropy`.

use protocol::{
    AckTracker, Backoff, Envelope, FileManifest, FrameDecoder, GrantStore, InboundSequence,
    Message, Observation, PairingSecret, PairingStore, QrPayload, Reconciler, Scope,
    TransportSecurity, VERSION,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn demo_only_non_cryptographic_digest(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 4 {
        let mut h = DefaultHasher::new();
        i.hash(&mut h);
        data.hash(&mut h);
        out[i * 8..i * 8 + 8].copy_from_slice(&h.finish().to_be_bytes());
        i += 1;
    }
    out
}

fn main() {
    let hasher = &demo_only_non_cryptographic_digest as &protocol::DigestFn;

    // Pairing: single-use secret, QR round-trip, consume-once.
    let fingerprint = [9u8; 32];
    let secret = PairingSecret::from_entropy([7u8; 32]);
    let qr = QrPayload::new("feed-1".to_string(), fingerprint, &secret).unwrap();
    let decoded = QrPayload::decode_uri(&qr.encode_uri()).unwrap();
    assert_eq!(decoded, qr);
    let mut store = PairingStore::new();
    store
        .issue("feed-1", fingerprint, &secret, hasher, 1_000, 300)
        .unwrap();
    let pinned = store.consume("feed-1", &secret, hasher, 1_001).unwrap();
    assert_eq!(pinned, fingerprint);
    assert!(store.consume("feed-1", &secret, hasher, 1_002).is_err());
    println!("PASS pairing single-use consume");

    // Pinned TLS 1.3 authentication; TLS 1.2 and plaintext refused.
    let peer =
        protocol::tls::authenticate("feed-1", pinned, "TLSv1.3", &fingerprint, 1_002).unwrap();
    assert_eq!(peer.device_id, "feed-1");
    assert!(protocol::tls::require_tls13("TLSv1.2").is_err());
    assert!(!TransportSecurity::Unauthenticated.is_authenticated());
    assert!(TransportSecurity::AuthenticatedTls13(peer.identity).is_authenticated());
    println!("PASS pinned TLS 1.3 authentication");

    // Grants: scoped authorize, missing scope refused, revoke enforced.
    let mut grants = GrantStore::new();
    grants
        .issue(
            "feed-1",
            "session-1",
            &[Scope::StartCapture, Scope::ReceiveBatches],
            1_000,
            600,
        )
        .unwrap();
    let start = Envelope {
        version: VERSION,
        request_id: "r1".into(),
        message: Message::StartCapture {
            session_id: "session-1".into(),
        },
    };
    grants.authorize("feed-1", &start, 1_001).unwrap();
    let export = Envelope {
        version: VERSION,
        request_id: "r2".into(),
        message: Message::ExportRequest {
            session_id: "session-1".into(),
            filter_id: "f".into(),
        },
    };
    assert!(grants.authorize("feed-1", &export, 1_001).is_err());
    grants.revoke("feed-1", "session-1");
    assert!(grants.authorize("feed-1", &start, 1_001).is_err());
    println!("PASS grants authorize/revoke");

    // Framing: control round-trip, batch split across feeds reassembles.
    let bytes = protocol::framing::encode_control(&start).unwrap();
    let mut decoder = FrameDecoder::new();
    let mut frames = decoder.feed(&bytes[..bytes.len() / 2]).unwrap();
    assert!(frames.is_empty());
    frames = decoder.feed(&bytes[bytes.len() / 2..]).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(
        protocol::framing::decode_control(&frames[0]).unwrap(),
        start
    );
    let big = protocol::framing::encode_frame(protocol::FrameKind::Batch, &[0u8; 1_048_577]);
    assert!(big.is_err());
    println!("PASS framing split-feed round-trip and 1 MiB cap");

    // Sequence: gap detection, gap fill, ACK tracking.
    let mut inbound = InboundSequence::new();
    assert_eq!(inbound.observe(0), Observation::InOrder);
    assert_eq!(inbound.observe(1), Observation::InOrder);
    assert_eq!(inbound.observe(3), Observation::OutOfOrderBuffered);
    assert_eq!(inbound.missing(), &[2]);
    assert_eq!(inbound.observe(2), Observation::GapFilled);
    assert!(!inbound.has_gaps());
    let mut acks = AckTracker::new();
    let s0 = acks.record_sent(100, 512).unwrap();
    let s1 = acks.record_sent(100, 512).unwrap();
    assert!(acks.acknowledge(s0));
    assert_eq!(acks.unacked_older_than(10_000, 1_000), vec![s1]);
    println!("PASS sequence gap fill and ACK tracking");

    // Backoff: increasing, capped at 30 s, exhausted after 8 attempts.
    let mut backoff = Backoff::new();
    let mut last = 0;
    let mut count = 0;
    while let Some(delay) = backoff.next_delay_ms() {
        assert!(delay <= 30_000);
        last = delay;
        count += 1;
    }
    assert_eq!(count, 8);
    assert!(last >= 250);
    println!("PASS backoff 8 attempts capped at 30 s");

    // Reconcile: missing chunk detected, corrupt chunk rejected, repair completes.
    let data: Vec<u8> = (0..2500).map(|i| (i % 251) as u8).collect();
    let manifest = FileManifest::build("file-1".to_string(), &data, 1024, hasher).unwrap();
    assert_eq!(manifest.chunk_count(), 3);
    let mut reconciler = Reconciler::new(manifest);
    assert!(reconciler.receive_chunk(0, &data[0..1024], hasher).unwrap());
    assert!(reconciler
        .receive_chunk(2, &data[2048..2500], hasher)
        .unwrap());
    assert_eq!(reconciler.missing_chunks(), vec![1]);
    assert_eq!(reconciler.missing_ranges(), vec![(1, 1)]);
    let mut corrupt = data[1024..2048].to_vec();
    corrupt[0] ^= 0xff;
    assert!(!reconciler.receive_chunk(1, &corrupt, hasher).unwrap());
    assert!(reconciler
        .receive_chunk(1, &data[1024..2048], hasher)
        .unwrap());
    assert!(reconciler.is_complete());
    println!("PASS reconcile missing/corrupt/repair");

    println!("SMOKE OK");
}
