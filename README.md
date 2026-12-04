# PacketFlow

Local-first network investigations through two independent applications: **PacketFlow Feed** for iPhone (iOS 17+) and **PacketFlow Host** for macOS 14+ and Linux x86_64.

## Status

Portable foundation implemented and tested; both application UIs remain scaffolds. No working iPhone capture, end-to-end internet forwarding, shipping desktop UI, pairing, or measured NSH benchmark is claimed. Physical-device connectivity and entitlement validation gate the full UI. See [milestones](docs/milestones.md).

The foundation has 70 passing Rust tests, warning-free Clippy, generated C headers, transactional SQLite migrations and independently checked PCAPNG output. [Validation evidence](docs/validation/foundation-results.md) lists the practical limits.

## Selected architecture

Feed: compiled Native Shell Rust UI with UIKit backend; Swift lifecycle, Network Extension, App Groups, Keychain, Files and sharing. Host: Rust + GPUI, managed TShark/dumpcap, embedded Rune and local stdio MCP. Shared Rust crates, SQLite metadata, ordinary portable capture files. No mandatory cloud service or Host dependency for phone connectivity.

Device-wide virtual-interface capture uses NEPacketTunnelProvider. V1 forwards TCP/UDP over IPv4/IPv6 without TLS decryption; other delivered IP traffic is preserved and forwarding limitations remain explicit. Investigation labels are user-labeled, inferred, or verified evidence; they are not packet-level originating-app proof.

## Development

`cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings` exercise the portable foundation. Apple builds require Xcode, signing, approved entitlements and a physical iPhone. Application automation belongs here; agent provisioning belongs to h1.

All project work lives under `~/Projects/packetflow`. Verified milestones are committed and immediately pushed to public `origin/main`. Captures, secrets and h1 runtime transcripts are excluded from version control.
