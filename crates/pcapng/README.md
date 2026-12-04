# Capture format foundation

Imports classic PCAP in little/big endian, micro/nanosecond variants; reads PCAPNG sections, interfaces and enhanced packet blocks. Exports genuine little-endian PCAPNG with nanosecond interface resolution and optional interface names. Preserves packet bytes, original/captured lengths, timestamp and interface mapping, including unknown link types. Multi-section imports remap local interface IDs. Interface timestamp offsets are applied.

Whole captures are read into memory. Input/output is capped at 64 MiB; blocks at 16 MiB; interface/packet counts are bounded. This is a foundation API, not a mobile live-capture writer or arbitrary-size streaming importer.

Simple Packet Blocks without timestamps, obsolete packet blocks, extended classic-PCAP link-type flags and unrepresentable sub-nanosecond timestamps return explicit unsupported errors. No timestamp is invented. Interface names must be valid UTF-8. Non-packet blocks and options other than interface name/resolution/time offset are validated where applicable but are not retained on rewrite. Lossless provenance/comments/statistics and investigation-bundle export remain pending. Keep original imports intact; do not advertise this rewrite as preservation of every metadata option.

Unit tests assert independent block layout, all classic magic variants, malformed/truncated records, interface remapping and exact time conversion. A synthetic export was also opened by installed libpcap 1.11.0; Wireshark GUI validation is still pending.
