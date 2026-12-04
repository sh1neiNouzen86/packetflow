use super::*;
fn udp() -> Vec<u8> {
    vec![
        0x45, 0, 0, 28, 0, 0, 0, 0, 64, 17, 0, 0, 192, 0, 2, 1, 198, 51, 100, 2, 0, 53, 0, 53, 0,
        8, 0, 0,
    ]
}
#[test]
fn null_empty_and_oversized_fail_without_dereferencing() {
    let mut info = PfPacketInfo::default();
    let p = [0u8];
    unsafe {
        assert_eq!(
            pf_inspect_packet(ptr::null(), 1, &mut info),
            PfStatus::NullPointer
        );
        assert_eq!(pf_inspect_packet(p.as_ptr(), 0, &mut info), PfStatus::Empty);
        assert_eq!(
            pf_inspect_packet(p.as_ptr(), PF_MAX_PACKET_LEN + 1, &mut info),
            PfStatus::TooLarge
        );
        assert_eq!(
            pf_inspect_packet(p.as_ptr(), 1, ptr::null_mut()),
            PfStatus::NullPointer
        );
    }
}
#[test]
fn shared_parser_prevents_ports_beyond_declared_length() {
    let mut packet = udp();
    packet[2..4].copy_from_slice(&20u16.to_be_bytes());
    let (status, info) = inspect_packet(&packet);
    assert_eq!(status, PfStatus::Ok);
    assert_eq!(info.has_ports, 0);
    let mut ipv6 = vec![0u8; 48];
    ipv6[0] = 0x60;
    ipv6[6] = 17;
    ipv6[40..44].copy_from_slice(&[0, 53, 0, 53]);
    assert_eq!(inspect_packet(&ipv6).1.has_ports, 0);
}
#[test]
fn ffi_inspection_and_fail_closed_forwarding() {
    let packet = udp();
    let mut info = PfPacketInfo::default();
    assert_eq!(
        unsafe { pf_inspect_packet(packet.as_ptr(), packet.len(), &mut info) },
        PfStatus::Ok
    );
    assert_eq!(info.source_port, 53);
    assert_eq!(info.has_ports, 1);
    assert_eq!(
        pf_forward_packet(packet.as_ptr(), packet.len()),
        PfStatus::EngineUnavailable
    );
    assert_eq!(pf_engine_available(), 0);
    let mut unknown = packet;
    unknown[9] = 253;
    assert_eq!(inspect_packet(&unknown).0, PfStatus::UnsupportedProtocol);
}
#[test]
fn malformed_input_leaves_output_untouched() {
    let packet = [0x45u8];
    let mut info = PfPacketInfo {
        protocol: 99,
        ..PfPacketInfo::default()
    };
    assert_eq!(
        unsafe { pf_inspect_packet(packet.as_ptr(), packet.len(), &mut info) },
        PfStatus::Truncated
    );
    assert_eq!(info.protocol, 99);
}
