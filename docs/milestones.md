# Milestones and acceptance gates

- M0: Public main repository and locked architecture. Source scaffold only.
- M1: Portable capture foundation and fail-closed Apple probe scaffold; tests for packet parsing, capture format, bounded queues, storage, filtering and protocol. No full UI until M2.
- M2: Physical iPhone entitlement/signing and Host-absent forwarding proof: IPv4/IPv6 TCP/UDP, return path, DNS/TLS/QUIC, route-loop prevention, pause/stop, overload and connectivity. Requires Mac + Xcode + physical iPhone. Pending.
- M3: Independent Feed and Host inspection/export, validated PCAPNG interoperability, NSH physical-device benchmark. Pending.
- M4: TLS pairing, permissions, live stream gaps, reconnect and completed-file repair. Pending.
- M5: TShark/dumpcap, complete filters, bounded stdio MCP and restricted Rune. Pending.
- M6: TestFlight, App Store policy review, signed/notarized macOS, Linux x86_64 AppImage with license notices. Pending.

Push each accepted milestone immediately to origin/main. Track evidence and limitations in this file; never mark physical-device criteria complete from a mock or unit test.
