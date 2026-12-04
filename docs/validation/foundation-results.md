# M1 foundation validation — 2026-12-04

Local environment: Linux aarch64, Rust/Cargo 1.100.0. This is host-side foundation evidence, not an iPhone or supported Linux release build.

Commands accepted:

- `cargo test --workspace --locked --offline`: 70 tests pass.
- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`: pass.
- `cargo fmt --all --check` and `git diff --check`: pass.
- Four Feed plist/entitlements files parse; native Swift/XCTest/Xcode checks not run.

| Component | Passing Rust tests | Evidence |
| --- | ---: | --- |
| packet-core | 16 | IPv4/IPv6, extensions, fragments, malformed data, attribution and provenance |
| pcapng | 8 | Four PCAP magic variants, genuine PCAPNG blocks, big endian, timestamp offset, malformed input |
| capture | 12 | Opaque copying, queue/byte limits, producer lifecycle, loss counters and gaps |
| forwarding | 6 | Actual smoltcp Device/RxToken/TxToken, return queue backpressure, explicit unsupported status |
| apple-bridge | 4 | C ABI buffer checks, shared parser, output ownership, forwarding refusal |
| filter-engine | 10 | IPv4/IPv6 CIDRs, ports/time, domain evidence, uncertainty and invalid schemas |
| storage | 9 | Transactional migrations to v3, reopen, bounded list, attribution/vantage persistence |
| protocol | 2 | Bounded typed metadata schemas only |
| Host integration | 3 | Admission → summaries/filter → new capture, unknown bytes preserved, malformed import rejected |

Independent format check: installed libpcap 1.11.0 opens the synthetic generated PCAPNG, reads one raw-IP packet with exactly 24 expected bytes and timestamp 5.123456000 seconds using nanosecond precision, then reports EOF. Wireshark GUI is unavailable here; no GUI interoperability claim is made.

## Limits and pending gates

- No working iPhone capture/forwarding, outbound TCP/UDP flow engine, Interface polling/timers, fragmentation/reassembly or routing-loop proof. The Swift extension refuses startup before installing routes. Adapter tests do not prove connectivity.
- C header and staticlib compile on this host. XCFramework, Apple linking/signing, simulator/device XCTest (16 tests written) and physical-device behavior remain unverified.
- Capture admission is bounded with loss accounting; its mutex critical sections are not a measured real-time guarantee. Durable incremental live writing, mirror scheduling and persisted gap/provenance metadata remain integration work.
- Whole-file capture API is capped at 64 MiB. It does not preserve every PCAPNG option/block on rewrite; original files must remain intact. See crates/pcapng/README.md. Lossless provenance export and portable investigation bundles remain pending.
- Protocol has schemas only. TLS/QR/authentication/control permissions, binary codec, live streaming, reconnect, gap repair and completed-file reconciliation are M4 work.
- NSH and GPUI UIs, TShark/dumpcap, MCP, Rune and release packaging are selected but unimplemented. No NSH/SwiftUI benchmark measurements exist.
- Current Apple TN3120 guidance is a material validation/distribution gate for the selected local-forwarding design. Physical proof and Apple technical/policy clarification are required; no review outcome is asserted.

## Orchestration evidence

Ten pi workers using `muse/muse` were provisioned through h1, with two terminal attachments on each workspace 6, 7, 8, 9 and 10. User-requested team size overrides the default small team. Path ownership was recorded in the native battleplan and integration transfers in h1's ledger. The primary reviewed partial work, finished transferred paths, and reran integration checks. Runtime briefs/transcripts and synthetic captures stay ignored under .h1. Agent provisioning scripts were not added to the application repository. Worker lifecycles are closed through h1 after integration.
