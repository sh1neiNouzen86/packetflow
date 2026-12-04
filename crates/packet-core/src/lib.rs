//! PacketFlow packet-core: raw IPv4/IPv6 packet summaries.
//!
//! `parse_ip` turns raw IP bytes into a `PacketSummary`. It is a summary,
//! not a validator and not a dissector:
//!
//! - Unknown protocols stay observable as `TransportProtocol::Other(n)`;
//!   they are never dropped or relabelled.
//! - Ports are only reported when a complete, structurally valid transport
//!   header is present in this packet: TCP needs at least 20 bytes with a
//!   data-offset of at least 20 that fits in the packet, UDP needs at
//!   least 8 bytes with a length of at least 8 that fits in the packet.
//!   A 4-byte prefix, a short header, or a bad length/data-offset keeps
//!   the protocol but reports no ports. Fragments after the first, ICMP,
//!   and extension-header truncation never fabricate ports.
//! - Checksums are NOT verified and are NOT a packet-admission gate.
//!   IPv4 header, TCP, UDP, and ICMP checksums are ignored here: a packet
//!   with a zero or incorrect checksum still yields a summary. Callers
//!   must not treat a summary as proof that a packet was valid, intact,
//!   or delivered by a trusted sender. Admission happens in `capture`
//!   (bounded, before parsing); validation, if ever needed, belongs in a
//!   separate, explicitly labelled step.
//! - No TLS, QUIC, or application identity is guessed from ports.
//! - IPv6 extension traversal is bounded (`MAX_IPV6_EXTENSIONS` headers,
//!   and every length field is checked against the bytes actually present).
//!   A loop or over-long chain is an error, not an unbounded walk.
//! - This crate makes no production or measurement claims and has no
//!   physical-device evidence. It parses bytes supplied by the caller.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod attribution;
pub mod provenance;
#[cfg(test)]
mod tests;

pub use attribution::{Attribution, AttributionEvidence, AttributionLevel};
pub use provenance::{Provenance, ProvenanceKind};

/// Maximum IPv6 extension headers traversed by `parse_ip`.
pub const MAX_IPV6_EXTENSIONS: usize = 8;
/// Largest raw IP packet `parse_ip` accepts: IPv6 header (40) + max payload.
pub const MAX_IP_PACKET_LEN: usize = 65575;

/// Transport protocol, as carried in the IP header / final IPv6 next header.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum TransportProtocol {
    Tcp,
    Udp,
    Icmp,
    Icmpv6,
    Other(u8),
}

impl TransportProtocol {
    pub fn from_number(n: u8) -> Self {
        match n {
            6 => TransportProtocol::Tcp,
            17 => TransportProtocol::Udp,
            1 => TransportProtocol::Icmp,
            58 => TransportProtocol::Icmpv6,
            other => TransportProtocol::Other(other),
        }
    }
    pub fn number(self) -> u8 {
        match self {
            TransportProtocol::Tcp => 6,
            TransportProtocol::Udp => 17,
            TransportProtocol::Icmp => 1,
            TransportProtocol::Icmpv6 => 58,
            TransportProtocol::Other(n) => n,
        }
    }
}

/// Summary of one raw IP packet. Fields are exactly those in
/// `docs/contracts.md`; attribution and provenance live in the separate
/// `Attribution` / `Provenance` types and in `AnnotatedPacket`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PacketSummary {
    pub ip_version: u8,
    pub source: IpAddr,
    pub destination: IpAddr,
    pub protocol: TransportProtocol,
    pub source_port: Option<u16>,
    pub destination_port: Option<u16>,
    pub fragmented: bool,
}

/// A summary plus the attribution and provenance that describe it.
/// `PacketSummary` itself is unchanged by attribution/provenance.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AnnotatedPacket {
    pub summary: PacketSummary,
    pub attribution: Option<Attribution>,
    pub provenance: Provenance,
}

impl AnnotatedPacket {
    pub fn new(summary: PacketSummary, provenance: Provenance) -> Self {
        Self {
            summary,
            attribution: None,
            provenance,
        }
    }
    pub fn with_attribution(mut self, attribution: Attribution) -> Self {
        self.attribution = Some(attribution);
        self
    }
}

/// Errors from `parse_ip`. All are malformed / truncated input, never a
/// panic: every length field is checked before it is used.
#[derive(Clone, Debug, Eq, PartialEq, Error)]
pub enum ParseError {
    #[error("empty packet")]
    Empty,
    #[error("truncated packet: need at least {expected} bytes, got {actual}")]
    Truncated { expected: usize, actual: usize },
    #[error("unsupported IP version {0}")]
    InvalidVersion(u8),
    #[error("invalid IPv4 header length {0}")]
    InvalidHeaderLength(u8),
    #[error("invalid IP length {0}")]
    InvalidLength(usize),
    #[error("too many IPv6 extension headers: more than {0}")]
    TooManyExtensionHeaders(usize),
    #[error("malformed IPv6 extension header {0}")]
    MalformedExtensionHeader(u8),
}

fn be16(data: &[u8], offset: usize) -> Option<u16> {
    let b = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn tcp_ports(data: &[u8], offset: usize, end: usize) -> (Option<u16>, Option<u16>) {
    if offset + 20 > end || offset + 20 > data.len() {
        return (None, None);
    }
    let data_offset = ((data[offset + 12] >> 4) as usize) * 4;
    if data_offset < 20 || offset + data_offset > end {
        return (None, None);
    }
    match (be16(data, offset), be16(data, offset + 2)) {
        (Some(s), Some(d)) => (Some(s), Some(d)),
        _ => (None, None),
    }
}

fn udp_ports(data: &[u8], offset: usize, end: usize) -> (Option<u16>, Option<u16>) {
    if offset + 8 > end || offset + 8 > data.len() {
        return (None, None);
    }
    let length = be16(data, offset + 4).unwrap_or(0) as usize;
    if length < 8 || offset + length > end {
        return (None, None);
    }
    match (be16(data, offset), be16(data, offset + 2)) {
        (Some(s), Some(d)) => (Some(s), Some(d)),
        _ => (None, None),
    }
}

/// Summarise raw IPv4 or IPv6 bytes. See the module docs for what this
/// does not do: no checksum verification, no app-identity guessing.
pub fn parse_ip(data: &[u8]) -> Result<PacketSummary, ParseError> {
    if data.is_empty() {
        return Err(ParseError::Empty);
    }
    if data.len() > MAX_IP_PACKET_LEN {
        return Err(ParseError::InvalidLength(data.len()));
    }
    match data[0] >> 4 {
        4 => parse_ipv4(data),
        6 => parse_ipv6(data),
        v => Err(ParseError::InvalidVersion(v)),
    }
}

fn parse_ipv4(data: &[u8]) -> Result<PacketSummary, ParseError> {
    if data.len() < 20 {
        return Err(ParseError::Truncated {
            expected: 20,
            actual: data.len(),
        });
    }
    let ihl = (data[0] & 0x0f) as usize;
    if ihl < 5 {
        return Err(ParseError::InvalidHeaderLength(ihl as u8));
    }
    let header_len = ihl * 4;
    if data.len() < header_len {
        return Err(ParseError::Truncated {
            expected: header_len,
            actual: data.len(),
        });
    }
    let total_len = be16(data, 2).unwrap_or(0) as usize;
    if total_len < header_len {
        return Err(ParseError::InvalidLength(total_len));
    }
    if data.len() < total_len {
        return Err(ParseError::Truncated {
            expected: total_len,
            actual: data.len(),
        });
    }
    let end = total_len;
    let frag = be16(data, 6).unwrap_or(0);
    let frag_offset = frag & 0x1fff;
    let fragmented = frag & 0x2000 != 0 || frag_offset != 0;
    let protocol = TransportProtocol::from_number(data[9]);
    let source = IpAddr::V4(Ipv4Addr::new(data[12], data[13], data[14], data[15]));
    let destination = IpAddr::V4(Ipv4Addr::new(data[16], data[17], data[18], data[19]));
    let (source_port, destination_port) = if frag_offset != 0 {
        (None, None)
    } else {
        match protocol {
            TransportProtocol::Tcp => tcp_ports(data, header_len, end),
            TransportProtocol::Udp => udp_ports(data, header_len, end),
            _ => (None, None),
        }
    };
    Ok(PacketSummary {
        ip_version: 4,
        source,
        destination,
        protocol,
        source_port,
        destination_port,
        fragmented,
    })
}

fn parse_ipv6(data: &[u8]) -> Result<PacketSummary, ParseError> {
    if data.len() < 40 {
        return Err(ParseError::Truncated {
            expected: 40,
            actual: data.len(),
        });
    }
    let payload_len = be16(data, 4).unwrap_or(0) as usize;
    if payload_len > data.len() - 40 {
        return Err(ParseError::Truncated {
            expected: 40 + payload_len,
            actual: data.len(),
        });
    }
    let end = 40 + payload_len;
    let source = IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(&data[8..24]).unwrap()));
    let destination = IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(&data[24..40]).unwrap()));
    let mut next = data[6];
    let mut offset = 40usize;
    let mut fragmented = false;
    let mut extensions = 0usize;
    loop {
        match next {
            6 | 17 | 1 | 58 => {
                let protocol = TransportProtocol::from_number(next);
                let (source_port, destination_port) = match protocol {
                    TransportProtocol::Tcp => tcp_ports(data, offset, end),
                    TransportProtocol::Udp => udp_ports(data, offset, end),
                    _ => (None, None),
                };
                return Ok(PacketSummary {
                    ip_version: 6,
                    source,
                    destination,
                    protocol,
                    source_port,
                    destination_port,
                    fragmented,
                });
            }
            0 | 43 | 60 => {
                if offset + 2 > end {
                    return Err(ParseError::Truncated {
                        expected: offset + 2,
                        actual: data.len(),
                    });
                }
                let ext_len = (data[offset + 1] as usize + 1) * 8;
                if ext_len < 8 {
                    return Err(ParseError::MalformedExtensionHeader(next));
                }
                if offset + ext_len > end {
                    return Err(ParseError::Truncated {
                        expected: offset + ext_len,
                        actual: data.len(),
                    });
                }
                extensions += 1;
                if extensions > MAX_IPV6_EXTENSIONS {
                    return Err(ParseError::TooManyExtensionHeaders(MAX_IPV6_EXTENSIONS));
                }
                next = data[offset];
                offset += ext_len;
            }
            44 => {
                if offset + 8 > end {
                    return Err(ParseError::Truncated {
                        expected: offset + 8,
                        actual: data.len(),
                    });
                }
                let frag = be16(data, offset + 2).unwrap_or(0);
                let frag_offset = frag >> 3;
                let more = frag & 0x1 != 0;
                fragmented = more || frag_offset != 0;
                extensions += 1;
                if extensions > MAX_IPV6_EXTENSIONS {
                    return Err(ParseError::TooManyExtensionHeaders(MAX_IPV6_EXTENSIONS));
                }
                next = data[offset];
                offset += 8;
                if frag_offset != 0 {
                    return Ok(PacketSummary {
                        ip_version: 6,
                        source,
                        destination,
                        protocol: TransportProtocol::from_number(next),
                        source_port: None,
                        destination_port: None,
                        fragmented,
                    });
                }
            }
            51 => {
                if offset + 2 > end {
                    return Err(ParseError::Truncated {
                        expected: offset + 2,
                        actual: data.len(),
                    });
                }
                let ext_len = (data[offset + 1] as usize + 2) * 4;
                if ext_len < 8 {
                    return Err(ParseError::MalformedExtensionHeader(next));
                }
                if offset + ext_len > end {
                    return Err(ParseError::Truncated {
                        expected: offset + ext_len,
                        actual: data.len(),
                    });
                }
                extensions += 1;
                if extensions > MAX_IPV6_EXTENSIONS {
                    return Err(ParseError::TooManyExtensionHeaders(MAX_IPV6_EXTENSIONS));
                }
                next = data[offset];
                offset += ext_len;
            }
            50 => {
                return Ok(PacketSummary {
                    ip_version: 6,
                    source,
                    destination,
                    protocol: TransportProtocol::Other(50),
                    source_port: None,
                    destination_port: None,
                    fragmented,
                });
            }
            59 => {
                return Ok(PacketSummary {
                    ip_version: 6,
                    source,
                    destination,
                    protocol: TransportProtocol::Other(59),
                    source_port: None,
                    destination_port: None,
                    fragmented,
                });
            }
            other => {
                return Ok(PacketSummary {
                    ip_version: 6,
                    source,
                    destination,
                    protocol: TransportProtocol::Other(other),
                    source_port: None,
                    destination_port: None,
                    fragmented,
                });
            }
        }
    }
}
