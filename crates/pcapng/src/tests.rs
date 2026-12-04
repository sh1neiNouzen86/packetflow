use super::*;

fn capture() -> Capture {
    Capture {
        interfaces: vec![Interface {
            link_type: 101,
            snap_len: 65535,
            name: Some("virtual capture fixture".into()),
        }],
        packets: vec![Packet {
            interface_id: 0,
            timestamp_ns: 5_123_456_789,
            original_len: 7,
            data: vec![1, 2, 3, 4, 5],
        }],
    }
}
fn encoded() -> Vec<u8> {
    let mut b = Vec::new();
    write_capture(&mut b, &capture()).unwrap();
    b
}
fn pcap(big: bool, nano: bool) -> Vec<u8> {
    let mut b = Vec::new();
    let magic: u32 = if nano { 0xa1b23c4d } else { 0xa1b2c3d4 };
    let u32bytes = |x: u32| {
        if big {
            x.to_be_bytes()
        } else {
            x.to_le_bytes()
        }
    };
    let u16bytes = |x: u16| {
        if big {
            x.to_be_bytes()
        } else {
            x.to_le_bytes()
        }
    };
    b.extend(u32bytes(magic));
    b.extend(u16bytes(2));
    b.extend(u16bytes(4));
    b.extend([0; 8]);
    for x in [65535, 101, 5, 123456, 3, 5] {
        b.extend(u32bytes(x));
    }
    b.extend([7, 8, 9]);
    b
}
#[test]
fn round_trip_and_layout() {
    let b = encoded();
    assert_eq!(&b[..4], &[10, 13, 13, 10]);
    assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 28);
    assert_eq!(&b[28..32], &1u32.to_le_bytes());
    let mut off = 0;
    while off < b.len() {
        let n = u32::from_le_bytes(b[off + 4..off + 8].try_into().unwrap()) as usize;
        assert_eq!(n % 4, 0);
        assert_eq!(&b[off + 4..off + 8], &b[off + n - 4..off + n]);
        off += n;
    }
    assert_eq!(read_capture(&mut b.as_slice()).unwrap(), capture());
}
#[test]
fn imports_all_pcap_magic_variants() {
    for big in [false, true] {
        for nano in [false, true] {
            let c = read_capture(&mut pcap(big, nano).as_slice()).unwrap();
            assert_eq!(c.interfaces[0].link_type, 101);
            assert_eq!(c.packets[0].data, [7, 8, 9]);
            assert_eq!(c.packets[0].original_len, 5);
            assert_eq!(
                c.packets[0].timestamp_ns,
                5_000_000_000 + if nano { 123456 } else { 123456000 }
            );
        }
    }
}
#[test]
fn rejects_truncation_without_panicking() {
    let b = encoded();
    for n in 0..b.len() {
        let result = read_capture(&mut &b[..n]);
        // Empty packet set and interface-only sections are valid captures.
        if n != 28 && n != b.len() - 40 {
            assert!(result.is_err(), "prefix {n}");
        }
    }
    let b = pcap(false, false);
    assert!(read_capture(&mut &b[..b.len() - 1]).is_err());
}
#[test]
fn rejects_forged_lengths_and_interface_reference() {
    let mut b = encoded();
    b[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(read_capture(&mut b.as_slice()).is_err());
    let mut b = encoded();
    let epb = b.len() - 40;
    b[epb + 8..epb + 12].copy_from_slice(&1u32.to_le_bytes());
    assert!(matches!(
        read_capture(&mut b.as_slice()),
        Err(Error::InvalidInterface(1))
    ));
    let mut b = encoded();
    let n = b.len();
    b[n - 4..].copy_from_slice(&32u32.to_le_bytes());
    assert!(read_capture(&mut b.as_slice()).is_err());
}
#[test]
fn preserves_unknown_link_types_and_multiple_sections() {
    let mut c = capture();
    c.interfaces[0].link_type = 65000;
    let mut b = Vec::new();
    write_capture(&mut b, &c).unwrap();
    assert_eq!(read_capture(&mut b.as_slice()).unwrap(), c);
    let mut b = encoded();
    b.extend(encoded());
    let c = read_capture(&mut b.as_slice()).unwrap();
    assert_eq!(c.interfaces.len(), 2);
    assert_eq!(c.packets[1].interface_id, 1);
}
#[test]
fn no_invented_missing_or_subnanosecond_timestamps() {
    assert!(matches!(ticks_to_ns(1, 10), Err(Error::Unsupported(_))));
    assert_eq!(ticks_to_ns(1024, 0x8a).unwrap(), 1_000_000_000);
    let mut b = encoded();
    b.extend(3u32.to_le_bytes());
    b.extend(16u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(16u32.to_le_bytes());
    assert!(matches!(
        read_capture(&mut b.as_slice()),
        Err(Error::Unsupported(_))
    ));
}
#[test]
fn writer_rejects_invalid_packet_before_output() {
    let mut c = capture();
    c.packets[0].original_len = 1;
    let mut b = Vec::new();
    assert!(write_capture(&mut b, &c).is_err());
    assert!(b.is_empty());
    c.packets[0].original_len = 7;
    c.packets[0].interface_id = 99;
    assert!(write_capture(&mut b, &c).is_err());
    assert!(b.is_empty());
}

#[test]
fn big_endian_pcapng_applies_signed_timestamp_offset() {
    fn block(kind: u32, body: &[u8]) -> Vec<u8> {
        let total = (body.len() + 12) as u32;
        let mut b = kind.to_be_bytes().to_vec();
        b.extend(total.to_be_bytes());
        b.extend(body);
        b.extend(total.to_be_bytes());
        b
    }
    let mut body = 0x1a2b3c4du32.to_be_bytes().to_vec();
    body.extend(1u16.to_be_bytes());
    body.extend(0u16.to_be_bytes());
    body.extend((-1i64).to_be_bytes());
    let mut bytes = block(0x0a0d0d0a, &body);
    let mut body = 101u16.to_be_bytes().to_vec();
    body.extend([0; 2]);
    body.extend(65535u32.to_be_bytes());
    body.extend(14u16.to_be_bytes());
    body.extend(8u16.to_be_bytes());
    body.extend((-3i64).to_be_bytes());
    body.extend([0; 4]);
    bytes.extend(block(1, &body));
    let mut body = Vec::new();
    for number in [0u32, 0, 4_123_456, 3, 5] {
        body.extend(number.to_be_bytes());
    }
    body.extend([7, 8, 9, 0]);
    bytes.extend(block(6, &body));
    let capture = read_capture(&mut bytes.as_slice()).unwrap();
    assert_eq!(capture.packets[0].timestamp_ns, 1_123_456_000);
    assert_eq!(capture.packets[0].data, [7, 8, 9]);
    assert_eq!(capture.packets[0].original_len, 5);
}
