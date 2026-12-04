//! Versioned C ABI for shared raw-IP inspection. No forwarding engine exists.
//! Swift owns all buffers; pointers are borrowed only during each call.
//! Null/size checks cannot validate arbitrary pointers: see unsafe contracts.
use packet_core::{parse_ip, ParseError, TransportProtocol};
use std::{net::IpAddr, os::raw::c_char, panic::catch_unwind, ptr, slice};
pub const PF_ABI_VERSION: u32 = 1;
pub const PF_MAX_PACKET_LEN: usize = 65575;
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PfStatus {
    Ok = 0,
    NullPointer = 1,
    Empty = 2,
    TooLarge = 3,
    Truncated = 4,
    InvalidIpVersion = 5,
    InvalidHeaderLength = 6,
    UnsupportedProtocol = 7,
    EngineUnavailable = 8,
    InternalError = 9,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PfPacketInfo {
    pub ip_version: u8,
    pub protocol: u8,
    pub fragmented: u8,
    pub has_ports: u8,
    pub source: [u8; 16],
    pub destination: [u8; 16],
    pub source_port: u16,
    pub destination_port: u16,
}
fn address(ip: IpAddr) -> [u8; 16] {
    let mut out = [0; 16];
    match ip {
        IpAddr::V4(ip) => out[..4].copy_from_slice(&ip.octets()),
        IpAddr::V6(ip) => out = ip.octets(),
    };
    out
}
pub fn inspect_packet(data: &[u8]) -> (PfStatus, PfPacketInfo) {
    let empty = PfPacketInfo::default();
    if data.len() > PF_MAX_PACKET_LEN {
        return (PfStatus::TooLarge, empty);
    }
    match parse_ip(data) {
        Ok(s) => {
            let info = PfPacketInfo {
                ip_version: s.ip_version,
                protocol: s.protocol.number(),
                fragmented: u8::from(s.fragmented),
                has_ports: u8::from(s.source_port.is_some() && s.destination_port.is_some()),
                source: address(s.source),
                destination: address(s.destination),
                source_port: s.source_port.unwrap_or(0),
                destination_port: s.destination_port.unwrap_or(0),
            };
            (
                if matches!(s.protocol, TransportProtocol::Other(_)) {
                    PfStatus::UnsupportedProtocol
                } else {
                    PfStatus::Ok
                },
                info,
            )
        }
        Err(error) => (
            match error {
                ParseError::Empty => PfStatus::Empty,
                ParseError::Truncated { .. } => PfStatus::Truncated,
                ParseError::InvalidVersion(_) => PfStatus::InvalidIpVersion,
                _ => PfStatus::InvalidHeaderLength,
            },
            empty,
        ),
    }
}
#[no_mangle]
pub extern "C" fn pf_abi_version() -> u32 {
    PF_ABI_VERSION
}
#[no_mangle]
pub extern "C" fn pf_max_packet_len() -> u32 {
    PF_MAX_PACKET_LEN as u32
}
#[no_mangle]
pub extern "C" fn pf_engine_available() -> u8 {
    0
}
/// Inspect a caller-owned buffer. Output is written only on successful summary.
/// # Safety
/// Non-null data must reference at least len initialized bytes for this call.
/// Non-null out must be aligned/writable for one PfPacketInfo and must not
/// overlap data. Neither allocation may be freed or concurrently mutated.
#[no_mangle]
pub unsafe extern "C" fn pf_inspect_packet(
    data: *const u8,
    len: usize,
    out: *mut PfPacketInfo,
) -> PfStatus {
    catch_unwind(|| {
        if data.is_null() || out.is_null() {
            return PfStatus::NullPointer;
        }
        if len == 0 {
            return PfStatus::Empty;
        }
        if len > PF_MAX_PACKET_LEN {
            return PfStatus::TooLarge;
        }
        // SAFETY: caller contract supplies live, nonoverlapping allocations.
        let (status, info) = inspect_packet(unsafe { slice::from_raw_parts(data, len) });
        if matches!(status, PfStatus::Ok | PfStatus::UnsupportedProtocol) {
            unsafe { ptr::write(out, info) };
        }
        status
    })
    .unwrap_or(PfStatus::InternalError)
}
/// Always refuses forwarding. Does not dereference the packet buffer.
#[no_mangle]
pub extern "C" fn pf_forward_packet(data: *const u8, len: usize) -> PfStatus {
    if data.is_null() {
        PfStatus::NullPointer
    } else if len == 0 {
        PfStatus::Empty
    } else if len > PF_MAX_PACKET_LEN {
        PfStatus::TooLarge
    } else {
        PfStatus::EngineUnavailable
    }
}
/// Returns a static C string. Caller must not free or modify it.
#[no_mangle]
pub extern "C" fn pf_status_name(status: u32) -> *const c_char {
    match status {
        0 => c"ok",
        1 => c"null pointer",
        2 => c"empty",
        3 => c"too large",
        4 => c"truncated",
        5 => c"invalid IP version",
        6 => c"invalid header",
        7 => c"unsupported protocol",
        8 => c"engine unavailable",
        9 => c"internal error",
        _ => c"unknown status",
    }
    .as_ptr()
}
#[cfg(test)]
mod tests;
