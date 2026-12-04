use super::*;
fn udp() -> Vec<u8> {
    vec![
        0x45, 0, 0, 28, 0, 0, 0, 0, 64, 17, 0, 0, 192, 0, 2, 1, 198, 51, 100, 2, 0, 53, 0, 53, 0,
        8, 0, 0,
    ]
}
fn device() -> IpDevice {
    IpDevice::new(Limits {
        ingress_packets: 1,
        return_packets: 1,
        mtu: 1500,
    })
    .unwrap()
}
#[test]
fn actual_smoltcp_receive_and_return_tokens() {
    let mut device = device();
    let packet = udp();
    device.enqueue(packet.clone()).unwrap();
    let (rx, tx) = Device::receive(&mut device, Instant::ZERO).unwrap();
    assert_eq!(rx.consume(|bytes| bytes.to_vec()), packet);
    tx.consume(3, |bytes| bytes.copy_from_slice(&[1, 2, 3]));
    assert_eq!(device.dequeue_return().unwrap(), [1, 2, 3]);
    assert_eq!(device.stats().return_packets, 1);
}
#[test]
fn full_return_queue_keeps_ingress() {
    let mut device = device();
    device.enqueue(udp()).unwrap();
    Device::transmit(&mut device, Instant::ZERO)
        .unwrap()
        .consume(1, |b| b[0] = 1);
    assert!(Device::receive(&mut device, Instant::ZERO).is_none());
    assert_eq!(device.ingress_len(), 1);
    assert!(Device::transmit(&mut device, Instant::ZERO).is_none());
    device.dequeue_return();
    assert!(Device::receive(&mut device, Instant::ZERO).is_some());
}
#[test]
fn unsupported_bytes_return_without_echo() {
    let mut device = device();
    let mut packet = udp();
    packet[9] = 1;
    let rejected = device.enqueue(packet.clone()).unwrap_err();
    assert_eq!(rejected.reason, Rejection::UnsupportedProtocol(1));
    assert_eq!(rejected.data, packet);
    assert_eq!(device.return_len(), 0);
}
#[test]
fn overflow_fragments_malformed_and_oversize_are_explicit() {
    let mut device = device();
    device.enqueue(udp()).unwrap();
    assert_eq!(
        device.enqueue(udp()).unwrap_err().reason,
        Rejection::QueueFull
    );
    let mut fragment = udp();
    fragment[6] = 0x20;
    assert_eq!(
        device.enqueue(fragment).unwrap_err().reason,
        Rejection::FragmentationNotImplemented
    );
    assert!(matches!(
        device.enqueue(vec![0]).unwrap_err().reason,
        Rejection::Malformed(_)
    ));
    assert_eq!(
        device.enqueue(vec![0; 1501]).unwrap_err().reason,
        Rejection::Oversized
    );
    assert_eq!(device.stats().rejected, 4);
}
#[test]
fn configuration_bounds_memory() {
    assert!(IpDevice::new(Limits {
        ingress_packets: usize::MAX,
        return_packets: 1,
        mtu: 1500
    })
    .is_err());
    assert!(IpDevice::new(Limits {
        ingress_packets: 0,
        ..Limits::default()
    })
    .is_err());
    assert_eq!(device().capabilities().medium, Medium::Ip);
}
#[test]
#[should_panic(expected = "advertised MTU")]
fn invalid_tx_length_is_never_silently_truncated() {
    Device::transmit(&mut device(), Instant::ZERO)
        .unwrap()
        .consume(1501, |_| ());
}
