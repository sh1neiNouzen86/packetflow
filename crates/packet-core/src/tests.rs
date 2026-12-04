use super::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

fn ipv4(proto: u8, payload: &[u8]) -> Vec<u8> {
    ipv4_frag(proto, 0, payload)
}

fn ipv4_frag(proto: u8, frag: u16, payload: &[u8]) -> Vec<u8> {
    let total = (20 + payload.len()) as u16;
    let mut p = vec![
        0x45,
        0,
        (total >> 8) as u8,
        total as u8,
        0,
        0,
        (frag >> 8) as u8,
        frag as u8,
        64,
        proto,
        0,
        0,
        10,
        0,
        0,
        1,
        10,
        0,
        0,
        2,
    ];
    p.extend_from_slice(payload);
    p
}

fn ipv6(next: u8, payload: &[u8]) -> Vec<u8> {
    let mut p = vec![
        0x60,
        0,
        0,
        0,
        (payload.len() >> 8) as u8,
        payload.len() as u8,
        next,
        64,
    ];
    p.extend_from_slice(&[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    p.extend_from_slice(&[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
    p.extend_from_slice(payload);
    p
}

fn tcp_ports() -> Vec<u8> {
    vec![
        0x30, 0x39, 0x01, 0xbb, 0, 0, 0, 0, 0, 0, 0, 0, 0x50, 0x02, 0, 0, 0, 0, 0, 0,
    ]
}
fn udp_ports() -> Vec<u8> {
    vec![0x30, 0x39, 0x00, 0x35, 0, 8, 0, 0]
}
fn src4() -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))
}
fn dst4() -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2))
}
fn src6() -> IpAddr {
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1))
}
fn dst6() -> IpAddr {
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2))
}

#[test]
fn ipv4_tcp() {
    let s = parse_ip(&ipv4(6, &tcp_ports())).unwrap();
    assert_eq!(s.ip_version, 4);
    assert_eq!(s.source, src4());
    assert_eq!(s.destination, dst4());
    assert_eq!(s.protocol, TransportProtocol::Tcp);
    assert_eq!(s.source_port, Some(12345));
    assert_eq!(s.destination_port, Some(443));
    assert!(!s.fragmented);
}

#[test]
fn ipv4_udp_and_icmp_and_unknown() {
    let s = parse_ip(&ipv4(17, &udp_ports())).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Udp);
    assert_eq!(s.source_port, Some(12345));
    assert_eq!(s.destination_port, Some(53));
    let s = parse_ip(&ipv4(1, &[8, 0, 0, 0, 0, 0, 0, 0])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Icmp);
    assert_eq!(s.source_port, None);
    assert_eq!(s.destination_port, None);
    let s = parse_ip(&ipv4(99, &[])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Other(99));
    assert_eq!(s.source_port, None);
    let s = parse_ip(&ipv4(47, &[])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Other(47));
}

#[test]
fn ipv4_bad_checksum_still_parses() {
    // Checksum bytes are zero in the builder above; parse_ip must not gate on them.
    let s = parse_ip(&ipv4(6, &tcp_ports())).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Tcp);
    assert_eq!(s.source_port, Some(12345));
}

#[test]
fn ipv4_malformed_and_truncated() {
    assert_eq!(parse_ip(&[]), Err(ParseError::Empty));
    assert_eq!(
        parse_ip(&[0x45]),
        Err(ParseError::Truncated {
            expected: 20,
            actual: 1
        })
    );
    assert_eq!(
        parse_ip(&[0x50, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        Err(ParseError::InvalidVersion(5))
    );
    let mut p = ipv4(6, &tcp_ports());
    p[0] = 0x44;
    assert_eq!(parse_ip(&p), Err(ParseError::InvalidHeaderLength(4)));
    let mut p = ipv4(6, &tcp_ports());
    p[0] = 0x4f;
    assert!(matches!(parse_ip(&p), Err(ParseError::Truncated { .. })));
    let mut p = ipv4(6, &tcp_ports());
    p[2] = 0xff;
    p[3] = 0xff;
    assert!(matches!(parse_ip(&p), Err(ParseError::Truncated { .. })));
    let mut p = ipv4(6, &tcp_ports());
    p[2] = 0;
    p[3] = 10;
    assert_eq!(parse_ip(&p), Err(ParseError::InvalidLength(10)));
    // total_length claims more than the buffer: malicious length, never fabricate.
    let mut p = ipv4(6, &tcp_ports());
    p[2] = 0xff;
    p[3] = 0x00;
    assert!(matches!(parse_ip(&p), Err(ParseError::Truncated { .. })));
}

#[test]
fn ipv4_fragments_never_fabricate_ports() {
    let s = parse_ip(&ipv4_frag(6, 0x2000, &tcp_ports())).unwrap();
    assert!(s.fragmented);
    assert_eq!(s.source_port, Some(12345));
    let s = parse_ip(&ipv4_frag(6, 0x0001, &tcp_ports())).unwrap();
    assert!(s.fragmented);
    assert_eq!(s.source_port, None);
    assert_eq!(s.destination_port, None);
    let s = parse_ip(&ipv4_frag(17, 0x2001, &[1, 2])).unwrap();
    assert!(s.fragmented);
    assert_eq!(s.source_port, None);
}

#[test]
fn ipv4_truncated_transport_never_fabricates_ports() {
    let s = parse_ip(&ipv4(6, &[0x30])).unwrap();
    assert_eq!(s.source_port, None);
    assert_eq!(s.destination_port, None);
    assert_eq!(s.protocol, TransportProtocol::Tcp);
    let s = parse_ip(&ipv4(17, &[0x30, 0x39])).unwrap();
    assert_eq!(s.source_port, None);
}

#[test]
fn ipv4_truncated_prefixes_never_panic() {
    let full = ipv4(6, &tcp_ports());
    for n in 0..full.len() {
        let _ = parse_ip(&full[..n]);
    }
}

#[test]
fn ipv6_tcp_udp_icmpv6_unknown() {
    let s = parse_ip(&ipv6(6, &tcp_ports())).unwrap();
    assert_eq!(s.ip_version, 6);
    assert_eq!(s.source, src6());
    assert_eq!(s.destination, dst6());
    assert_eq!(s.protocol, TransportProtocol::Tcp);
    assert_eq!(s.source_port, Some(12345));
    assert_eq!(s.destination_port, Some(443));
    let s = parse_ip(&ipv6(17, &udp_ports())).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Udp);
    assert_eq!(s.destination_port, Some(53));
    let s = parse_ip(&ipv6(58, &[128, 0, 0, 0])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Icmpv6);
    assert_eq!(s.source_port, None);
    let s = parse_ip(&ipv6(253, &[])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Other(253));
}

#[test]
fn ipv6_malformed() {
    assert!(matches!(
        parse_ip(&[0x60; 10]),
        Err(ParseError::Truncated { .. })
    ));
    let mut p = ipv6(6, &tcp_ports());
    p[4] = 0xff;
    p[5] = 0xff;
    assert!(matches!(parse_ip(&p), Err(ParseError::Truncated { .. })));
    // p[0] = 0x40 is version 4 with IHL 0, so parse_ip dispatches to
    // parse_ipv4, which rejects IHL 0 before any version check.
    let mut p = ipv6(6, &tcp_ports());
    p[0] = 0x40;
    assert_eq!(parse_ip(&p), Err(ParseError::InvalidHeaderLength(0)));
    // A version nibble other than 4/6 is InvalidVersion.
    let mut p = ipv6(6, &tcp_ports());
    p[0] = 0x50;
    assert_eq!(parse_ip(&p), Err(ParseError::InvalidVersion(5)));
}

#[test]
fn ipv6_extension_headers() {
    let hop = vec![6u8, 0, 0, 0, 0, 0, 0, 0];
    let mut payload = hop;
    payload.extend_from_slice(&tcp_ports());
    let s = parse_ip(&ipv6(0, &payload)).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Tcp);
    assert_eq!(s.source_port, Some(12345));
    // Routing (43) then Destination Options (60) then UDP.
    let mut payload = vec![60u8, 0, 0, 0, 0, 0, 0, 0, 17, 0, 0, 0, 0, 0, 0, 0];
    payload.extend_from_slice(&udp_ports());
    let s = parse_ip(&ipv6(43, &payload)).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Udp);
    assert_eq!(s.destination_port, Some(53));
    // AH (51) then TCP: AH length byte 1 => (1+2)*4 = 12 bytes.
    let mut payload = vec![6u8, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    payload.extend_from_slice(&tcp_ports());
    let s = parse_ip(&ipv6(51, &payload)).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Tcp);
    assert_eq!(s.source_port, Some(12345));
}

#[test]
fn ipv6_fragments() {
    // First fragment, MF set, offset 0: ports visible.
    let frag = vec![6u8, 0, 0, 1, 0, 0, 0, 1];
    let mut payload = frag;
    payload.extend_from_slice(&tcp_ports());
    let s = parse_ip(&ipv6(44, &payload)).unwrap();
    assert!(s.fragmented);
    assert_eq!(s.source_port, Some(12345));
    // Non-first fragment, offset 8 units (64 bytes): no ports.
    let frag = vec![6u8, 0, 0, 0x40, 0, 0, 0, 1];
    let mut payload = frag;
    payload.extend_from_slice(&[1, 2, 3, 4]);
    let s = parse_ip(&ipv6(44, &payload)).unwrap();
    assert!(s.fragmented);
    assert_eq!(s.source_port, None);
    assert_eq!(s.protocol, TransportProtocol::Tcp);
}

#[test]
fn ipv6_extension_bounds() {
    // 9 hop-by-hop headers: exceeds MAX_IPV6_EXTENSIONS (8).
    let mut payload = Vec::new();
    for _ in 0..9 {
        payload.extend_from_slice(&[0u8, 0, 0, 0, 0, 0, 0, 0]);
    }
    payload.extend_from_slice(&tcp_ports());
    assert_eq!(
        parse_ip(&ipv6(0, &payload)),
        Err(ParseError::TooManyExtensionHeaders(8))
    );
    // Extension header claims more bytes than the packet has.
    let payload = vec![6u8, 10, 0, 0, 0, 0, 0, 0];
    assert!(matches!(
        parse_ip(&ipv6(0, &payload)),
        Err(ParseError::Truncated { .. })
    ));
    // Truncated fragment header.
    let payload = vec![6u8, 0, 0];
    assert!(matches!(
        parse_ip(&ipv6(44, &payload)),
        Err(ParseError::Truncated { .. })
    ));
    // ESP is opaque: observable, no ports, no traversal past it.
    let s = parse_ip(&ipv6(50, &[1, 2, 3, 4, 5, 6, 7, 8])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Other(50));
    assert_eq!(s.source_port, None);
    // No next header, and an unknown extension / upper protocol.
    let s = parse_ip(&ipv6(59, &[])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Other(59));
    let s = parse_ip(&ipv6(99, &[1, 2])).unwrap();
    assert_eq!(s.protocol, TransportProtocol::Other(99));
}

#[test]
fn ipv6_truncated_prefixes_never_panic() {
    let hop = vec![6u8, 0, 0, 0, 0, 0, 0, 0];
    let mut payload = hop;
    payload.extend_from_slice(&tcp_ports());
    let full = ipv6(0, &payload);
    for n in 0..full.len() {
        let _ = parse_ip(&full[..n]);
    }
}

#[test]
fn attribution_and_provenance() {
    let ev = AttributionEvidence::user_label("labelled by Kyle in the capture UI")
        .with_source("capture-1");
    let a = Attribution::user_labeled("example-host", ev);
    assert!(!a.is_verified());
    // DNS correlation is Inferred, never Verified.
    let ev = AttributionEvidence::new(
        AttributionLevel::Inferred,
        "DNS answer observed in the same capture",
    );
    let a = Attribution::inferred("example-host", ev);
    assert!(!a.is_verified());
    assert!(a.validate().is_ok());
    // Verified needs app-level ground truth with a recorded method/source.
    let ev = AttributionEvidence::new(
        AttributionLevel::Verified,
        "app identifier matched the flow in the NE provider",
    )
    .with_source("NE provider app identifier");
    let a = Attribution::try_verified("example-app", ev).unwrap();
    assert!(a.is_verified());
    assert!(a.validate().is_ok());
    let p = Provenance::virtual_interface("utun2");
    assert_eq!(p.kind, ProvenanceKind::VirtualInterface);
    assert!(p.is_original_capture());
    let p = Provenance::reconstructed("IPv4 fragment reassembly");
    assert!(!p.is_original_capture());
    assert_eq!(p.kind, ProvenanceKind::Reconstructed);
    let p = Provenance::imported("pcapng import").with_gap_before();
    assert!(p.has_gap_before);
}

#[test]
fn attribution_guessed_or_user_labels_cannot_become_verified() {
    // User label stays UserLabeled.
    let ev = AttributionEvidence::user_label("labelled by Kyle in the capture UI");
    assert!(Attribution::try_verified("example-host", ev).is_err());
    // DNS / endpoint correlation stays Inferred.
    let ev = AttributionEvidence::new(
        AttributionLevel::Inferred,
        "DNS answer observed in the same capture",
    );
    assert!(Attribution::try_verified("example-host", ev).is_err());
    // Verified evidence with a blank description is rejected.
    let ev = AttributionEvidence::new(AttributionLevel::Verified, "  ")
        .with_source("NE provider app identifier");
    assert!(Attribution::try_verified("example-app", ev).is_err());
    // Verified evidence without a recorded source/method is rejected.
    let ev = AttributionEvidence::new(
        AttributionLevel::Verified,
        "app identifier matched the flow",
    );
    assert!(Attribution::try_verified("example-app", ev).is_err());
    // Blank label is rejected.
    let ev = AttributionEvidence::new(
        AttributionLevel::Verified,
        "app identifier matched the flow",
    )
    .with_source("NE provider app identifier");
    assert!(Attribution::try_verified("  ", ev).is_err());
    // A hand-built Verified claim backed by user evidence fails validate().
    let a = Attribution {
        level: AttributionLevel::Verified,
        label: Some("example-host".to_string()),
        evidence: vec![AttributionEvidence::user_label("guessed")],
    };
    assert!(!a.is_verified());
    assert!(a.validate().is_err());
    // Adding weaker evidence invalidates a verified claim.
    let ev = AttributionEvidence::new(
        AttributionLevel::Verified,
        "app identifier matched the flow",
    )
    .with_source("NE provider app identifier");
    let mut a = Attribution::try_verified("example-app", ev).unwrap();
    a.add_evidence(AttributionEvidence::user_label("someone guessed this host"));
    assert!(!a.is_verified());
    assert!(a.validate().is_err());
}

#[test]
fn summary_serde_roundtrip() {
    let s = parse_ip(&ipv4(6, &tcp_ports())).unwrap();
    let json = serde_json::to_string(&s).unwrap();
    let back: PacketSummary = serde_json::from_str(&json).unwrap();
    assert_eq!(s, back);
    assert_eq!(TransportProtocol::Tcp.number(), 6);
    assert_eq!(
        TransportProtocol::from_number(99),
        TransportProtocol::Other(99)
    );
}
