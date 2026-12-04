//! Tests: copy-before-parse, ordering, full queue, slow consumer,
//! zero capacity, oversize, byte budget, close, and gap survival.

use crate::capture_channel;
use crate::CaptureItem;
use crate::CaptureLimits;
use crate::DropReason;
use crate::GapRecord;
use crate::SubmitOutcome;

fn limits() -> CaptureLimits {
    CaptureLimits::new(2, 1024, 64)
}

/// Check drained items plus a trailing pending gap cover 0..total
/// exactly once, in order, with no hole and no overlap.
fn covers(items: &[CaptureItem], pending: Option<GapRecord>, total: u64) -> bool {
    let mut next = 0u64;
    for item in items {
        match item {
            CaptureItem::Packet(packet) => {
                if packet.sequence != next {
                    return false;
                }
                next += 1;
            }
            CaptureItem::Gap(gap) => {
                if gap.first_sequence != next {
                    return false;
                }
                if gap.packets != gap.last_sequence - gap.first_sequence + 1 {
                    return false;
                }
                next = gap.last_sequence + 1;
            }
        }
    }
    if let Some(gap) = pending {
        if gap.first_sequence != next {
            return false;
        }
        next = gap.last_sequence + 1;
    }
    next == total
}

#[test]
fn copies_bytes_and_preserves_order() {
    let (admission, drain) = capture_channel(limits()).unwrap();
    let mut source = vec![1u8, 2, 3];
    assert_eq!(admission.submit(100, &source), SubmitOutcome::Admitted(0));
    source[0] = 99;
    assert_eq!(admission.submit(200, &[4, 5]), SubmitOutcome::Admitted(1));
    let items = drain.drain_available();
    assert_eq!(items.len(), 2);
    match &items[0] {
        CaptureItem::Packet(packet) => {
            assert_eq!(packet.sequence, 0);
            assert_eq!(packet.timestamp_ns, 100);
            assert_eq!(packet.data, vec![1u8, 2, 3]);
        }
        _ => panic!("expected packet first"),
    }
    assert!(covers(&items, None, 2));
}

#[test]
fn full_queue_drops_without_blocking() {
    let (admission, drain) = capture_channel(CaptureLimits::new(1, 1024, 64)).unwrap();
    assert_eq!(admission.submit(0, &[1]), SubmitOutcome::Admitted(0));
    assert_eq!(
        admission.submit(0, &[2, 2]),
        SubmitOutcome::Dropped(DropReason::Full)
    );
    assert_eq!(
        admission.submit(0, &[3, 3, 3]),
        SubmitOutcome::Dropped(DropReason::Full)
    );
    let stats = admission.stats();
    assert_eq!(stats.dropped_full_packets, 2);
    assert_eq!(stats.dropped_full_bytes, 5);
    assert_eq!(stats.dropped_packets, 2);
    assert_eq!(
        stats.pending_gap,
        Some(GapRecord {
            first_sequence: 1,
            last_sequence: 2,
            packets: 2,
            bytes: 5
        })
    );
    assert_eq!(drain.drain_available().len(), 1);
}

#[test]
fn slow_consumer_gap_is_monotonic_and_complete() {
    let (admission, drain) = capture_channel(CaptureLimits::new(2, 1024, 64)).unwrap();
    assert_eq!(admission.submit(0, &[0]), SubmitOutcome::Admitted(0));
    assert_eq!(admission.submit(0, &[1]), SubmitOutcome::Admitted(1));
    for sequence in 2..6 {
        assert_eq!(
            admission.submit(0, &[sequence]),
            SubmitOutcome::Dropped(DropReason::Full)
        );
    }
    let mut items = drain.drain_available();
    assert_eq!(admission.submit(0, &[6]), SubmitOutcome::Admitted(6));
    // Gap + packet fill both slots; overflow happens BEFORE draining them.
    for sequence in 7..9 {
        assert_eq!(
            admission.submit(0, &[sequence]),
            SubmitOutcome::Dropped(DropReason::Full)
        );
    }
    items.extend(drain.drain_available());
    assert_eq!(items.len(), 4);
    assert_eq!(
        items[2],
        CaptureItem::Gap(GapRecord {
            first_sequence: 2,
            last_sequence: 5,
            packets: 4,
            bytes: 4
        })
    );
    assert!(covers(&items, admission.stats().pending_gap, 9));
}

#[test]
fn zero_capacity_drops_when_no_receiver_waiting() {
    let (admission, drain) = capture_channel(CaptureLimits::new(0, 1024, 64)).unwrap();
    assert_eq!(
        admission.submit(0, &[1, 2]),
        SubmitOutcome::Dropped(DropReason::Full)
    );
    assert_eq!(drain.try_recv(), None);
    assert_eq!(admission.stats().dropped_full_packets, 1);
}

#[test]
fn oversize_dropped_and_counted_separately() {
    let (admission, drain) = capture_channel(CaptureLimits::new(4, 1024, 16)).unwrap();
    let big = [0u8; 20];
    assert_eq!(
        admission.submit(0, &big),
        SubmitOutcome::Dropped(DropReason::Oversize)
    );
    assert_eq!(admission.submit(0, &[1]), SubmitOutcome::Admitted(1));
    let stats = admission.stats();
    assert_eq!(stats.dropped_oversize_packets, 1);
    assert_eq!(stats.dropped_oversize_bytes, 20);
    assert_eq!(stats.dropped_full_packets, 0);
    let items = drain.drain_available();
    assert_eq!(items.len(), 2);
    assert!(covers(&items, None, 2));
}

#[test]
fn byte_budget_blocks_then_frees_after_drain() {
    let (admission, drain) = capture_channel(CaptureLimits::new(10, 10, 64)).unwrap();
    assert_eq!(admission.submit(0, &[0; 6]), SubmitOutcome::Admitted(0));
    assert_eq!(
        admission.submit(0, &[0; 6]),
        SubmitOutcome::Dropped(DropReason::ByteBudget)
    );
    assert_eq!(admission.stats().dropped_byte_budget_packets, 1);
    assert_eq!(drain.drain_available().len(), 1);
    assert_eq!(admission.stats().queued_bytes, 0);
    assert_eq!(admission.submit(0, &[0; 6]), SubmitOutcome::Admitted(2));
}

#[test]
fn close_rejects_submits_and_drains_remaining() {
    let (admission, drain) = capture_channel(limits()).unwrap();
    assert_eq!(admission.submit(0, &[1]), SubmitOutcome::Admitted(0));
    assert_eq!(admission.submit(0, &[2]), SubmitOutcome::Admitted(1));
    admission.close();
    assert!(admission.is_closed());
    assert_eq!(
        admission.submit(0, &[3]),
        SubmitOutcome::Dropped(DropReason::Closed)
    );
    let stats = admission.stats();
    assert_eq!(stats.dropped_closed_packets, 1);
    assert_eq!(stats.next_sequence, 2);
    assert_eq!(drain.drain_available().len(), 2);
    assert_eq!(drain.try_recv(), None);
    assert!(drain.is_closed());
}

#[test]
fn pending_gap_survives_close() {
    let (admission, drain) = capture_channel(CaptureLimits::new(1, 1024, 64)).unwrap();
    assert_eq!(admission.submit(0, &[0]), SubmitOutcome::Admitted(0));
    assert_eq!(
        admission.submit(0, &[1]),
        SubmitOutcome::Dropped(DropReason::Full)
    );
    assert_eq!(
        admission.submit(0, &[2]),
        SubmitOutcome::Dropped(DropReason::Full)
    );
    admission.close();
    let items = drain.drain_available();
    let stats = drain.stats();
    assert_eq!(
        stats.pending_gap,
        Some(GapRecord {
            first_sequence: 1,
            last_sequence: 2,
            packets: 2,
            bytes: 2
        })
    );
    assert!(covers(&items, stats.pending_gap, 3));
}

#[test]
fn invalid_limits_rejected() {
    assert!(capture_channel(CaptureLimits::new(1, 1, 0)).is_err());
}

#[test]
fn empty_packet_admitted_under_zero_byte_budget() {
    let (admission, drain) = capture_channel(CaptureLimits::new(1, 0, 16)).unwrap();
    assert_eq!(admission.submit(0, &[]), SubmitOutcome::Admitted(0));
    assert_eq!(
        admission.submit(0, &[1]),
        SubmitOutcome::Dropped(DropReason::ByteBudget)
    );
    assert_eq!(drain.drain_available().len(), 1);
}

#[test]
fn cloned_admission_shares_sequence() {
    let (admission, drain) = capture_channel(limits()).unwrap();
    let other = admission.clone();
    assert_eq!(admission.submit(0, &[1]), SubmitOutcome::Admitted(0));
    assert_eq!(other.submit(0, &[2]), SubmitOutcome::Admitted(1));
    assert_eq!(drain.drain_available().len(), 2);
}

#[test]
fn dropping_one_clone_does_not_close() {
    let (admission, drain) = capture_channel(limits()).unwrap();
    let other = admission.clone();
    drop(other);
    assert!(!admission.is_closed());
    assert_eq!(admission.submit(0, &[1]), SubmitOutcome::Admitted(0));
    assert_eq!(drain.drain_available().len(), 1);
    drop(admission);
    assert!(drain.is_closed());
}
