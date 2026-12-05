# Milestones and acceptance gates

- M0 accepted: Public main repository and locked architecture, pushed as 4d57f9f. Source scaffold only.
- M1 accepted (foundation only): portable raw-IP parsing, PCAP/PCAPNG, bounded recording admission, actual smoltcp Device adapter, C ABI inspection, SQLite migration 3, structured filters, typed protocol schemas and fail-closed Swift probe. 70 Rust tests + lint/format pass; libpcap verifies synthetic PCAPNG. See validation/foundation-results.md. Durable live recording, full forwarding and application UIs remain incomplete. No full UI until M2.
- M2: Physical iPhone entitlement/signing and Host-absent forwarding proof: IPv4/IPv6 TCP/UDP, return path, DNS/TLS/QUIC, route-loop prevention, pause/stop, overload and connectivity. Requires Mac + Xcode + physical iPhone. Pending.
- M3: Independent Feed and Host inspection/export, validated PCAPNG interoperability, NSH physical-device benchmark. Pending.
- M4: TLS pairing, permissions, live stream gaps, reconnect and completed-file repair. Pending.
- M5: TShark/dumpcap, complete filters, bounded stdio MCP and restricted Rune. Pending.
- M6: TestFlight, App Store policy review, signed/notarized macOS, Linux x86_64 AppImage with license notices. Pending.

## Closeout 2026-12-05 (sole primary, no new milestone accepted)

- Rust: cargo fmt and fmt --check exit 0; cargo test --workspace --locked exit 0, 70 passed, 0 failed across 25 suites; cargo clippy --workspace --all-targets --locked -- -D warnings exit 0 with no warnings.
- Android: pf-android check BUILD SUCCESSFUL exit 0; actual unit-test XML 2026-12-05T10:17:19Z shows 59 tests, 0 failures, 0 errors; pf-android run Streamed Install Success exit 0; VM, app and viewer left running. VPN not enabled.
- Licenses: verify-licenses.sh checked 121 registry packages, FAIL 0, WARN 3 listed exceptions; packaging and script shell syntax all pass bash -n. No AppImage, Apple signing, notarization, TestFlight, TLS transport, Rune, GPUI or physical-device evidence is claimed.
- M2-M6 all remain pending. See validation/end-of-day-2026-12-05.md for exact results and limits.

Push each accepted milestone immediately to origin/main. Track evidence and limitations in this file; never mark physical-device criteria complete from a mock or unit test.

## Newly verified platform gate (2026-12-04)

Apple [TN3120](https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers) lists proxying traffic claimed by a packet tunnel through another interface among unsupported uses; its expected model sends claimed packets through a tunnel to a remote network. The selected smoltcp + local Network.framework forwarding design appears to overlap that guidance (engineering inference), so Apple technical/policy clarification and physical-device validation are required before distribution claims. This is not proof of an App Store rejection and does not automatically replace the locked design. The probe must continue to fail closed.
