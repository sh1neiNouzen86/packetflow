//! Actual smoltcp Device adapter with bounded ingress and return queues.
//! This is NOT a working forwarder: flow-to-NWConnection integration, socket
//! polling/timers, reassembly and physical-iPhone return-path proof are pending.
//! Copy all packets to capture BEFORE enqueue. Rejections retain original bytes.
//! ICMP is rejected before smoltcp, so this layer cannot fabricate echo replies.
//! Return bytes are reconstructed virtual-interface traffic, not wire captures.
use packet_core::{parse_ip, ParseError, TransportProtocol};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::time::Instant;
use std::collections::VecDeque;

pub const MAX_QUEUE_BYTES: usize = 16 * 1024 * 1024;
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub ingress_packets: usize,
    pub return_packets: usize,
    pub mtu: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            ingress_packets: 256,
            return_packets: 256,
            mtu: 1500,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    Oversized,
    QueueFull,
    Malformed(ParseError),
    UnsupportedProtocol(u8),
    FragmentationNotImplemented,
    MissingTransportHeader,
}
#[derive(Debug)]
pub struct RejectedPacket {
    pub reason: Rejection,
    pub data: Vec<u8>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub admitted: u64,
    pub rejected: u64,
    pub return_packets: u64,
}
pub struct IpDevice {
    ingress: VecDeque<Vec<u8>>,
    returns: VecDeque<Vec<u8>>,
    limits: Limits,
    stats: Stats,
}
impl IpDevice {
    pub fn new(limits: Limits) -> Result<Self, &'static str> {
        if !(40..=65575).contains(&limits.mtu)
            || limits.ingress_packets == 0
            || limits.return_packets == 0
            || limits
                .ingress_packets
                .checked_mul(limits.mtu)
                .is_none_or(|n| n > MAX_QUEUE_BYTES)
            || limits
                .return_packets
                .checked_mul(limits.mtu)
                .is_none_or(|n| n > MAX_QUEUE_BYTES)
        {
            return Err("nonzero queues, MTU 40..65575, and at most 16 MiB per queue required");
        }
        Ok(Self {
            ingress: VecDeque::new(),
            returns: VecDeque::new(),
            limits,
            stats: Stats::default(),
        })
    }
    /// Admission only: no outbound connection is opened. Retains rejected bytes.
    pub fn enqueue(&mut self, data: Vec<u8>) -> Result<(), RejectedPacket> {
        let result = if data.len() > self.limits.mtu {
            Err(Rejection::Oversized)
        } else {
            parse_ip(&data).map_err(Rejection::Malformed).and_then(|s| {
                if !matches!(s.protocol, TransportProtocol::Tcp | TransportProtocol::Udp) {
                    return Err(Rejection::UnsupportedProtocol(s.protocol.number()));
                }
                if s.fragmented {
                    return Err(Rejection::FragmentationNotImplemented);
                }
                if s.source_port.is_none() || s.destination_port.is_none() {
                    return Err(Rejection::MissingTransportHeader);
                }
                if self.ingress.len() >= self.limits.ingress_packets {
                    return Err(Rejection::QueueFull);
                }
                Ok(())
            })
        };
        match result {
            Ok(()) => {
                self.ingress.push_back(data);
                self.stats.admitted = self.stats.admitted.saturating_add(1);
                Ok(())
            }
            Err(reason) => {
                self.stats.rejected = self.stats.rejected.saturating_add(1);
                Err(RejectedPacket { reason, data })
            }
        }
    }
    pub fn dequeue_return(&mut self) -> Option<Vec<u8>> {
        self.returns.pop_front()
    }
    pub fn ingress_len(&self) -> usize {
        self.ingress.len()
    }
    pub fn return_len(&self) -> usize {
        self.returns.len()
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
}
pub struct IpRx(Vec<u8>);
impl RxToken for IpRx {
    fn consume<R, F>(self, f: F) -> R
    where
        F: FnOnce(&[u8]) -> R,
    {
        f(&self.0)
    }
}
pub struct IpTx<'a> {
    queue: &'a mut VecDeque<Vec<u8>>,
    mtu: usize,
    stats: &'a mut Stats,
}
impl TxToken for IpTx<'_> {
    fn consume<R, F>(self, len: usize, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        // smoltcp's trait is infallible. Invalid caller length is a programmer
        // error, asserted BEFORE allocation. Never silently truncate output.
        assert!(len <= self.mtu, "smoltcp TxToken exceeds advertised MTU");
        let mut data = vec![0; len];
        let result = f(&mut data);
        self.queue.push_back(data);
        self.stats.return_packets = self.stats.return_packets.saturating_add(1);
        result
    }
}
impl Device for IpDevice {
    type RxToken<'a> = IpRx;
    type TxToken<'a> = IpTx<'a>;
    fn receive(&mut self, _timestamp: Instant) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        // Exclusive token borrow reserves one return slot. Leave ingress queued
        // when no response capacity exists.
        if self.returns.len() >= self.limits.return_packets {
            return None;
        }
        let data = self.ingress.pop_front()?;
        Some((
            IpRx(data),
            IpTx {
                queue: &mut self.returns,
                mtu: self.limits.mtu,
                stats: &mut self.stats,
            },
        ))
    }
    fn transmit(&mut self, _timestamp: Instant) -> Option<Self::TxToken<'_>> {
        if self.returns.len() >= self.limits.return_packets {
            return None;
        }
        Some(IpTx {
            queue: &mut self.returns,
            mtu: self.limits.mtu,
            stats: &mut self.stats,
        })
    }
    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ip;
        caps.max_transmission_unit = self.limits.mtu;
        caps.max_burst_size = Some(1);
        caps
    }
}
#[cfg(test)]
mod tests;
