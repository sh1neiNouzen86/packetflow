//! Synthetic format interoperability; no physical capture or connectivity claim.
use packet_core::{parse_ip, TransportProtocol};
use pcapng::{read_capture, write_capture};

fn pcap_fixture(payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xa1b2c3d4_u32.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 8]);
    bytes.extend_from_slice(&65535_u32.to_le_bytes());
    bytes.extend_from_slice(&101_u32.to_le_bytes());
    bytes.extend_from_slice(&5_u32.to_le_bytes());
    bytes.extend_from_slice(&123456_u32.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

#[test]
fn classic_pcap_import_to_real_pcapng_preserves_bytes_time_and_unknown_protocol() {
    let raw = [
        0x45, 0, 0, 24, 0, 0, 0, 0, 64, 253, 0, 0, 192, 0, 2, 1, 198, 51, 100, 2, 1, 2, 3, 4,
    ];
    let capture = read_capture(&mut pcap_fixture(&raw).as_slice()).unwrap();
    assert_eq!(capture.interfaces[0].link_type, 101);
    assert_eq!(capture.packets[0].timestamp_ns, 5_123_456_000);
    let summary = parse_ip(&capture.packets[0].data).unwrap();
    assert_eq!(summary.protocol, TransportProtocol::Other(253));
    assert_eq!(summary.source_port, None);
    let mut output = Vec::new();
    write_capture(&mut output, &capture).unwrap();
    // This is a PCAPNG section header, independent of the filename.
    assert_eq!(&output[..4], &[0x0a, 0x0d, 0x0d, 0x0a]);
    // Optional synthetic artifact for independent libpcap/Wireshark checks.
    if let Some(path) = std::env::var_os("PACKETFLOW_TEST_EXPORT") {
        std::fs::write(path, &output).unwrap();
    }
    let restored = read_capture(&mut output.as_slice()).unwrap();
    assert_eq!(restored.packets[0], capture.packets[0]);
    assert_eq!(restored.packets[0].data, raw);
    assert_eq!(
        restored.interfaces[0].link_type,
        capture.interfaces[0].link_type
    );
}

#[test]
fn malformed_import_does_not_produce_a_partial_success() {
    let mut bad = pcap_fixture(&[0x45; 20]);
    bad.pop();
    assert!(read_capture(&mut bad.as_slice()).is_err());
}

#[test]
fn recording_admission_to_filtered_export_preserves_original_unknown_packets() {
    use capture::{capture_channel, CaptureItem, CaptureLimits};
    use filter_engine::{
        DomainFilter, EndpointScope, Filter, FilterOutcome, ProtocolFilter, UnknownReason,
    };
    use pcapng::{Capture, Interface, Packet};

    let udp = [
        0x45, 0, 0, 28, 0, 0, 0, 0, 64, 17, 0, 0, 192, 0, 2, 1, 198, 51, 100, 2, 0x30, 0x39, 0, 53,
        0, 8, 0, 0,
    ];
    let unknown = [
        0x45, 0, 0, 24, 0, 0, 0, 0, 64, 253, 0, 0, 192, 0, 2, 1, 198, 51, 100, 2, 1, 2, 3, 4,
    ];
    let (admission, drain) = capture_channel(CaptureLimits {
        max_packets: 4,
        max_bytes: 4096,
        max_packet_bytes: 1500,
    })
    .unwrap();
    assert!(admission.submit(100, &udp).sequence().is_some());
    assert!(admission.submit(101, &unknown).sequence().is_some());
    admission.close();
    let packets = drain
        .drain_available()
        .into_iter()
        .map(|item| match item {
            CaptureItem::Packet(raw) => Packet {
                interface_id: 0,
                timestamp_ns: raw.timestamp_ns,
                original_len: raw.data.len() as u32,
                data: raw.data,
            },
            CaptureItem::Gap(_) => panic!("small synthetic capture must not lose packets"),
        })
        .collect();
    let original = Capture {
        interfaces: vec![Interface {
            link_type: 101,
            snap_len: 1500,
            name: Some("synthetic virtual-interface fixture".into()),
        }],
        packets,
    };
    assert_eq!(original.packets.len(), 2);
    let filter = Filter {
        protocol: Some(ProtocolFilter {
            protocols: vec![TransportProtocol::Udp],
        }),
        ..Filter::default()
    };
    let selected = original
        .packets
        .iter()
        .filter(|packet| {
            filter.is_definite_match(&parse_ip(&packet.data).unwrap(), packet.timestamp_ns)
        })
        .cloned()
        .collect();
    let filtered = Capture {
        interfaces: original.interfaces.clone(),
        packets: selected,
    };
    let mut bytes = Vec::new();
    write_capture(&mut bytes, &filtered).unwrap();
    let exported = read_capture(&mut bytes.as_slice()).unwrap();
    assert_eq!(exported.packets.len(), 1);
    assert_eq!(exported.packets[0].data, udp);
    assert_eq!(
        original.packets[1].data, unknown,
        "filtering must leave the source intact"
    );

    let domain_filter = Filter {
        domain: Some(DomainFilter {
            domain: "example.test".into(),
            endpoint: EndpointScope::Either,
        }),
        ..Filter::default()
    };
    let summary = parse_ip(&udp).unwrap();
    assert_eq!(
        domain_filter.evaluate(&summary, 100).unwrap(),
        FilterOutcome::Unknown(UnknownReason::DomainUnavailable)
    );
    assert!(!domain_filter.is_definite_match(&summary, 100));
}
