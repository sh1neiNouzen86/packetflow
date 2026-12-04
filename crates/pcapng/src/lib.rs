//! PacketFlow pcapng: genuine PCAPNG read/write and classic PCAP import.
//!
//! Implements the `pcapng` contract in `docs/contracts.md`:
//! `Capture { interfaces, packets }`, `Interface { link_type, snap_len, name }`,
//! `Packet { interface_id, timestamp_ns, original_len, data }`, plus
//! `write_capture` and `read_capture`. The reader detects PCAPNG (section
//! header block) and classic PCAP (all four magic variants) by magic bytes.
//!
//! Writer output is canonical little-endian PCAPNG: one section header block,
//! one interface description block per interface (nanosecond timestamp
//! resolution, `if_name` when present), and one enhanced packet block per
//! packet. Packet bytes are preserved verbatim; unknown link types are
//! preserved as their numeric value. No packet format is fabricated: data is
//! never interpreted, and a packet whose interface, lengths or timestamp are
//! inconsistent is rejected instead of repaired.
//!
//! Reader limits (malformed-input bounds): a file over 64 MiB is rejected,
//! a block over 16 MiB is rejected before its body is allocated, at most
//! 1024 interfaces and 1,000,000 packets are accepted, and a packet over
//! 16 MiB is rejected. Block lengths must be a multiple of four, must match
//! the trailing length, and must fit inside the file; otherwise the file is
//! rejected as truncated or malformed.
//!
//! Supported blocks: section header (SHB), interface description (IDB),
//! enhanced packet (EPB), simple packet (SPB) is rejected because it carries no timestamp. Skipped, not reproduced on write:
//! name resolution, interface statistics, decryption secrets, custom and
//! other unknown blocks, and all block options except `if_name` and
//! `if_tsresol` on IDB. The obsolete packet block (type 2) is rejected as
//! unsupported rather than silently dropped, because it carries packets.
//! PCAP import converts microsecond and nanosecond timestamps to
//! nanoseconds and preserves the PCAP link type and snap length.
//!
//! This crate has no dependencies.

use std::fmt;
use std::io::{self, Read, Write};

/// Ethernet link type, preserved as the numeric value on unknown types.
pub const LINK_TYPE_ETHERNET: u16 = 1;
/// Raw IP link type.
pub const LINK_TYPE_RAW_IP: u16 = 101;
/// Largest single PCAPNG block accepted, in bytes.
pub const MAX_BLOCK_LEN: u32 = 16_777_216;
/// Largest single packet payload accepted, in bytes.
pub const MAX_PACKET_LEN: usize = 16_777_216;
/// Largest number of interfaces accepted in one capture.
pub const MAX_INTERFACES: usize = 1024;
/// Largest number of packets accepted in one capture.
pub const MAX_PACKETS: usize = 1_000_000;
/// Largest whole file accepted, in bytes.
pub const MAX_FILE_BYTES: u64 = 67_108_864;

/// A whole capture: its interfaces and its packets, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    pub interfaces: Vec<Interface>,
    pub packets: Vec<Packet>,
}

/// One capture interface. `name` is the PCAPNG `if_name` option, if present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    pub link_type: u16,
    pub snap_len: u32,
    pub name: Option<String>,
}

/// One packet. `timestamp_ns` is nanoseconds; `original_len` may exceed
/// `data.len()` when the packet was truncated at capture time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub interface_id: u32,
    pub timestamp_ns: u64,
    pub original_len: u32,
    pub data: Vec<u8>,
}

/// Errors from reading or writing a capture file.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    InvalidMagic,
    Truncated,
    InvalidBlockLength(u32),
    Oversized,
    InvalidInterface(u32),
    InvalidTimestamp,
    InvalidVersion,
    InvalidOption,
    InvalidPacket,
    Unsupported(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io error: {e}"),
            Error::InvalidMagic => write!(f, "not a PCAP or PCAPNG file"),
            Error::Truncated => write!(f, "file ends in the middle of a block or record"),
            Error::InvalidBlockLength(n) => write!(f, "invalid block length {n}"),
            Error::Oversized => write!(f, "file, block or packet exceeds the size bound"),
            Error::InvalidInterface(n) => write!(f, "packet references unknown interface {n}"),
            Error::InvalidTimestamp => write!(f, "invalid or overflowing timestamp"),
            Error::InvalidVersion => write!(f, "unsupported file version"),
            Error::InvalidOption => write!(f, "malformed block option"),
            Error::InvalidPacket => write!(f, "packet lengths are inconsistent"),
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            Error::Truncated
        } else {
            Error::Io(e)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Endian {
    Little,
    Big,
}

impl Endian {
    fn u16(self, b: &[u8]) -> u16 {
        match self {
            Endian::Little => u16::from_le_bytes([b[0], b[1]]),
            Endian::Big => u16::from_be_bytes([b[0], b[1]]),
        }
    }
    fn u32(self, b: &[u8]) -> u32 {
        match self {
            Endian::Little => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Endian::Big => u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
        }
    }
    fn i64(self, b: &[u8]) -> i64 {
        match self {
            Endian::Little => i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            Endian::Big => i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        }
    }
}

fn pad4(len: usize) -> usize {
    (4 - (len % 4)) % 4
}

fn write_u16_le<W: Write>(w: &mut W, v: u16) -> Result<(), Error> {
    w.write_all(&v.to_le_bytes()).map_err(Error::Io)
}

fn write_u32_le<W: Write>(w: &mut W, v: u32) -> Result<(), Error> {
    w.write_all(&v.to_le_bytes()).map_err(Error::Io)
}

fn write_i64_le<W: Write>(w: &mut W, v: i64) -> Result<(), Error> {
    w.write_all(&v.to_le_bytes()).map_err(Error::Io)
}

fn write_zeros<W: Write>(w: &mut W, n: usize) -> Result<(), Error> {
    let zeros = [0u8; 4];
    w.write_all(&zeros[..n]).map_err(Error::Io)
}

/// Write `capture` as canonical little-endian PCAPNG (see module docs).
pub fn write_capture<W: Write>(writer: &mut W, capture: &Capture) -> Result<(), Error> {
    if capture.interfaces.len() > MAX_INTERFACES || capture.packets.len() > MAX_PACKETS {
        return Err(Error::Oversized);
    }
    let mut total_bytes = 28u64;
    for interface in &capture.interfaces {
        let name_len = interface.name.as_ref().map_or(0, |name| name.len());
        if name_len > u16::MAX as usize {
            return Err(Error::Oversized);
        }
        total_bytes += 32
            + if name_len == 0 {
                0
            } else {
                (4 + name_len + pad4(name_len)) as u64
            };
    }
    for packet in &capture.packets {
        let interface = capture
            .interfaces
            .get(packet.interface_id as usize)
            .ok_or(Error::InvalidInterface(packet.interface_id))?;
        validate_packet(packet, interface)?;
        total_bytes += (32 + packet.data.len() + pad4(packet.data.len())) as u64;
        if total_bytes > MAX_FILE_BYTES {
            return Err(Error::Oversized);
        }
    }
    // Section header block: type, total 28, byte-order magic, 1.0, length -1.
    write_u32_le(writer, 0x0A0D0D0A)?;
    write_u32_le(writer, 28)?;
    write_u32_le(writer, 0x1A2B3C4D)?;
    write_u16_le(writer, 1)?;
    write_u16_le(writer, 0)?;
    write_i64_le(writer, -1)?;
    write_u32_le(writer, 28)?;
    for iface in &capture.interfaces {
        // IDB options: if_tsresol=9 (nanoseconds), if_name, end-of-options.
        let name_bytes: &[u8] = match &iface.name {
            Some(n) if !n.is_empty() => n.as_bytes(),
            _ => &[],
        };
        if name_bytes.len() > u16::MAX as usize {
            return Err(Error::Oversized);
        }
        let name_opt_len = if name_bytes.is_empty() {
            0
        } else {
            4 + name_bytes.len() + pad4(name_bytes.len())
        };
        let options_len = 8 + name_opt_len + 4;
        let total = 12u32 + 8 + options_len as u32;
        write_u32_le(writer, 0x00000001)?;
        write_u32_le(writer, total)?;
        write_u16_le(writer, iface.link_type)?;
        write_u16_le(writer, 0)?;
        write_u32_le(writer, iface.snap_len)?;
        write_u16_le(writer, 9)?;
        write_u16_le(writer, 1)?;
        writer.write_all(&[9]).map_err(Error::Io)?;
        write_zeros(writer, 3)?;
        if !name_bytes.is_empty() {
            write_u16_le(writer, 2)?;
            write_u16_le(writer, name_bytes.len() as u16)?;
            writer.write_all(name_bytes).map_err(Error::Io)?;
            write_zeros(writer, pad4(name_bytes.len()))?;
        }
        write_u32_le(writer, 0)?;
        write_u32_le(writer, total)?;
    }
    for packet in &capture.packets {
        let padded = packet.data.len() + pad4(packet.data.len());
        let total = 12u32 + 20 + padded as u32;
        write_u32_le(writer, 0x00000006)?;
        write_u32_le(writer, total)?;
        write_u32_le(writer, packet.interface_id)?;
        write_u32_le(writer, (packet.timestamp_ns >> 32) as u32)?;
        write_u32_le(writer, packet.timestamp_ns as u32)?;
        write_u32_le(writer, packet.data.len() as u32)?;
        write_u32_le(writer, packet.original_len)?;
        writer.write_all(&packet.data).map_err(Error::Io)?;
        write_zeros(writer, pad4(packet.data.len()))?;
        write_u32_le(writer, total)?;
    }
    Ok(())
}

/// Read a capture from PCAPNG or classic PCAP, detected by magic bytes.
pub fn read_capture<R: Read>(reader: &mut R) -> Result<Capture, Error> {
    let mut buf = Vec::new();
    reader.take(MAX_FILE_BYTES + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_FILE_BYTES {
        return Err(Error::Oversized);
    }
    if buf.len() < 4 {
        return Err(Error::Truncated);
    }
    if buf[0..4] == [0x0A, 0x0D, 0x0D, 0x0A] {
        parse_pcapng(&buf)
    } else if buf[0..4] == [0xD4, 0xC3, 0xB2, 0xA1]
        || buf[0..4] == [0xA1, 0xB2, 0xC3, 0xD4]
        || buf[0..4] == [0x4D, 0x3C, 0xB2, 0xA1]
        || buf[0..4] == [0xA1, 0xB2, 0x3C, 0x4D]
    {
        parse_pcap(&buf)
    } else {
        Err(Error::InvalidMagic)
    }
}

fn endian_from_bom(b: &[u8]) -> Result<Endian, Error> {
    match b {
        [0x4D, 0x3C, 0x2B, 0x1A] => Ok(Endian::Little),
        [0x1A, 0x2B, 0x3C, 0x4D] => Ok(Endian::Big),
        _ => Err(Error::InvalidMagic),
    }
}
fn validate_block(buf: &[u8], off: usize, total: usize, endian: Endian) -> Result<(), Error> {
    if total < 12 || !total.is_multiple_of(4) {
        return Err(Error::InvalidBlockLength(total as u32));
    }
    if total > MAX_BLOCK_LEN as usize {
        return Err(Error::Oversized);
    }
    match off.checked_add(total) {
        Some(end) if end <= buf.len() => {}
        _ => return Err(Error::Truncated),
    }
    let trailing = endian.u32(&buf[off + total - 4..off + total]);
    if trailing as usize != total {
        return Err(Error::InvalidBlockLength(total as u32));
    }
    Ok(())
}

fn parse_shb_body(body: &[u8], endian: Endian) -> Result<(), Error> {
    if body.len() < 16 {
        return Err(Error::InvalidBlockLength(body.len() as u32));
    }
    let expected: [u8; 4] = match endian {
        Endian::Little => [0x4D, 0x3C, 0x2B, 0x1A],
        Endian::Big => [0x1A, 0x2B, 0x3C, 0x4D],
    };
    if body[0..4] != expected {
        return Err(Error::InvalidMagic);
    }
    if endian.u16(&body[4..6]) != 1 || endian.u16(&body[6..8]) != 0 {
        return Err(Error::InvalidVersion);
    }
    if endian.i64(&body[8..16]) < -1 {
        return Err(Error::InvalidPacket);
    }
    parse_options(endian, &body[16..])?;
    Ok(())
}

fn parse_options(endian: Endian, opts: &[u8]) -> Result<Vec<(u16, Vec<u8>)>, Error> {
    let mut out = Vec::new();
    let mut off = 0usize;
    while off < opts.len() {
        if opts.len() - off < 4 {
            return Err(Error::InvalidOption);
        }
        let code = endian.u16(&opts[off..off + 2]);
        let len = endian.u16(&opts[off + 2..off + 4]) as usize;
        if code == 0 {
            if len != 0 {
                return Err(Error::InvalidOption);
            }
            break;
        }
        if len > opts.len() - off - 4 {
            return Err(Error::InvalidOption);
        }
        out.push((code, opts[off + 4..off + 4 + len].to_vec()));
        off += 4 + len + pad4(len);
        if off > opts.len() {
            return Err(Error::InvalidOption);
        }
    }
    Ok(out)
}

fn ticks_to_ns(ticks: u64, tsresol: u8) -> Result<u64, Error> {
    let denominator = if tsresol & 0x80 == 0 {
        10u128
            .checked_pow(u32::from(tsresol))
            .ok_or(Error::InvalidTimestamp)?
    } else {
        1u128 << (tsresol & 0x7f)
    };
    let numerator = u128::from(ticks) * 1_000_000_000;
    if numerator % denominator != 0 {
        return Err(Error::Unsupported(
            "sub-nanosecond timestamp cannot be represented exactly",
        ));
    }
    u64::try_from(numerator / denominator).map_err(|_| Error::InvalidTimestamp)
}

fn validate_packet(packet: &Packet, interface: &Interface) -> Result<(), Error> {
    if packet.data.len() > MAX_PACKET_LEN || packet.data.len() + 32 > MAX_BLOCK_LEN as usize {
        return Err(Error::Oversized);
    }
    if packet.data.len() > packet.original_len as usize
        || (interface.snap_len != 0 && packet.data.len() > interface.snap_len as usize)
    {
        return Err(Error::InvalidPacket);
    }
    Ok(())
}

fn parse_pcap(buf: &[u8]) -> Result<Capture, Error> {
    if buf.len() < 24 {
        return Err(Error::Truncated);
    }
    let (endian, nanos) = match &buf[..4] {
        [0xd4, 0xc3, 0xb2, 0xa1] => (Endian::Little, false),
        [0xa1, 0xb2, 0xc3, 0xd4] => (Endian::Big, false),
        [0x4d, 0x3c, 0xb2, 0xa1] => (Endian::Little, true),
        [0xa1, 0xb2, 0x3c, 0x4d] => (Endian::Big, true),
        _ => return Err(Error::InvalidMagic),
    };
    if endian.u16(&buf[4..6]) != 2 || endian.u16(&buf[6..8]) != 4 {
        return Err(Error::InvalidVersion);
    }
    let interface = Interface {
        link_type: u16::try_from(endian.u32(&buf[20..24]))
            .map_err(|_| Error::Unsupported("PCAP link type flags or extended link type"))?,
        snap_len: endian.u32(&buf[16..20]),
        name: None,
    };
    let mut capture = Capture {
        interfaces: vec![interface],
        packets: Vec::new(),
    };
    let mut off = 24;
    while off < buf.len() {
        if buf.len() - off < 16 {
            return Err(Error::Truncated);
        }
        if capture.packets.len() >= MAX_PACKETS {
            return Err(Error::Oversized);
        }
        let seconds = endian.u32(&buf[off..off + 4]);
        let fraction = endian.u32(&buf[off + 4..off + 8]);
        let unit = if nanos { 1_000_000_000 } else { 1_000_000 };
        if fraction >= unit {
            return Err(Error::InvalidTimestamp);
        }
        let len = endian.u32(&buf[off + 8..off + 12]) as usize;
        let original_len = endian.u32(&buf[off + 12..off + 16]);
        if len > MAX_PACKET_LEN {
            return Err(Error::Oversized);
        }
        off += 16;
        if len > buf.len() - off {
            return Err(Error::Truncated);
        }
        let packet = Packet {
            interface_id: 0,
            timestamp_ns: u64::from(seconds) * 1_000_000_000
                + u64::from(fraction) * if nanos { 1 } else { 1000 },
            original_len,
            data: buf[off..off + len].to_vec(),
        };
        validate_packet(&packet, &capture.interfaces[0])?;
        capture.packets.push(packet);
        off += len;
    }
    Ok(capture)
}

fn parse_pcapng(buf: &[u8]) -> Result<Capture, Error> {
    let mut capture = Capture::default();
    let mut endian = Endian::Little;
    // Section-local ID -> global interface, timestamp resolution, UTC offset seconds.
    let mut section_interfaces: Vec<(u32, u8, i64)> = Vec::new();
    let mut section_end = None;
    let mut off = 0;
    while off < buf.len() {
        if buf.len() - off < 12 {
            return Err(Error::Truncated);
        }
        let is_section = buf[off..off + 4] == [0x0a, 0x0d, 0x0d, 0x0a];
        if is_section {
            if section_end.is_some_and(|end| off != end) {
                return Err(Error::InvalidPacket);
            }
            endian = endian_from_bom(&buf[off + 8..off + 12])?;
        } else if section_end.is_some_and(|end| off >= end) {
            return Err(Error::InvalidPacket);
        }
        let total = endian.u32(&buf[off + 4..off + 8]) as usize;
        validate_block(buf, off, total, endian)?;
        let kind = endian.u32(&buf[off..off + 4]);
        let body = &buf[off + 8..off + total - 4];
        if !is_section && section_end.is_some_and(|end| off + total > end) {
            return Err(Error::InvalidPacket);
        }
        match kind {
            0x0a0d0d0a => {
                parse_shb_body(body, endian)?;
                section_interfaces.clear();
                let length = endian.i64(&body[8..16]);
                section_end = if length == -1 {
                    None
                } else {
                    let end = (off + total)
                        .checked_add(usize::try_from(length).map_err(|_| Error::Oversized)?)
                        .ok_or(Error::Oversized)?;
                    if end > buf.len() {
                        return Err(Error::Truncated);
                    }
                    Some(end)
                };
            }
            1 => {
                if body.len() < 8 {
                    return Err(Error::Truncated);
                }
                if capture.interfaces.len() >= MAX_INTERFACES {
                    return Err(Error::Oversized);
                }
                let mut interface = Interface {
                    link_type: endian.u16(&body[..2]),
                    snap_len: endian.u32(&body[4..8]),
                    name: None,
                };
                let mut resolution = 6;
                let mut offset = 0;
                for (code, value) in parse_options(endian, &body[8..])? {
                    match code {
                        2 => {
                            interface.name =
                                Some(String::from_utf8(value).map_err(|_| Error::InvalidOption)?)
                        }
                        9 if value.len() == 1 => resolution = value[0],
                        14 if value.len() == 8 => offset = endian.i64(&value),
                        9 | 14 => return Err(Error::InvalidOption),
                        _ => {}
                    }
                }
                section_interfaces.push((capture.interfaces.len() as u32, resolution, offset));
                capture.interfaces.push(interface);
            }
            6 => {
                if body.len() < 20 {
                    return Err(Error::Truncated);
                }
                if capture.packets.len() >= MAX_PACKETS {
                    return Err(Error::Oversized);
                }
                let local_id = endian.u32(&body[..4]);
                let &(interface_id, resolution, offset) = section_interfaces
                    .get(local_id as usize)
                    .ok_or(Error::InvalidInterface(local_id))?;
                let ticks = (u64::from(endian.u32(&body[4..8])) << 32)
                    | u64::from(endian.u32(&body[8..12]));
                let timestamp = i128::from(ticks_to_ns(ticks, resolution)?)
                    + i128::from(offset) * 1_000_000_000;
                let timestamp_ns = u64::try_from(timestamp).map_err(|_| Error::InvalidTimestamp)?;
                let len = endian.u32(&body[12..16]) as usize;
                if len > MAX_PACKET_LEN {
                    return Err(Error::Oversized);
                }
                let padded = len + pad4(len);
                if padded > body.len() - 20 {
                    return Err(Error::Truncated);
                }
                parse_options(endian, &body[20 + padded..])?;
                let packet = Packet {
                    interface_id,
                    timestamp_ns,
                    original_len: endian.u32(&body[16..20]),
                    data: body[20..20 + len].to_vec(),
                };
                validate_packet(&packet, &capture.interfaces[interface_id as usize])?;
                capture.packets.push(packet);
            }
            2 => return Err(Error::Unsupported("obsolete packet block")),
            3 => return Err(Error::Unsupported("simple packet block has no timestamp")),
            _ => {} // Non-packet extension blocks are not reproduced by this foundation.
        }
        off += total;
    }
    if section_end.is_some_and(|end| off != end) {
        return Err(Error::Truncated);
    }
    Ok(capture)
}

#[cfg(test)]
mod tests;
