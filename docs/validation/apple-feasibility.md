# Apple feasibility notes (M2 scope)

Status labels: [DOC] primary documentation or in-repo evidence. [INF] engineering inference from [DOC], not a device measurement. [PENDING] unverified on a physical device; do not treat as proven.

Scope: M2 only — entitlement/signing and Host-absent forwarding proof on a physical iPhone. No full UI, no framework re-comparison, no production or measurement claims. No measurement in this file was taken on a device.

## Verdict

[INF] Feasible to attempt on the selected stack, not proven. Feed is iOS 17+ with compiled Rust UI/UIKit, Swift lifecycle, `NEPacketTunnelProvider` / `NEPacketTunnelFlow`, App Groups, C ABI + XCFramework, a smoltcp IP device adapter, and Swift Network.framework outbound connections (docs/architecture.md). The real smoltcp Device adapter now has host-side unit tests. The outbound flow engine, Apple linking and physical-device proof remain pending.

## Primary sources

- Network Extension: https://developer.apple.com/documentation/networkextension
- NEPacketTunnelProvider: https://developer.apple.com/documentation/networkextension/nepackettunnelprovider
- NEPacketTunnelFlow: https://developer.apple.com/documentation/networkextension/nepackettunnelflow
- Network Extension entitlement: https://developer.apple.com/documentation/bundleresources/entitlements/com_apple_developer_networking_networkextension
- App Groups entitlement: https://developer.apple.com/documentation/bundleresources/entitlements/com_apple_security_application-groups
- Network framework: https://developer.apple.com/documentation/network
- NWConnection: https://developer.apple.com/documentation/network/nwconnection
- App Store Review Guidelines: https://developer.apple.com/app-store/review/guidelines/
- TN3120 packet-tunnel expected use cases: https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers.md
- smoltcp: https://docs.rs/smoltcp/latest/smoltcp/ and https://docs.rs/smoltcp/latest/smoltcp/phy/index.html
- In-repo: docs/architecture.md, docs/contracts.md, docs/milestones.md, apps/feed-ios/docs/signing-app-groups.md, apps/feed-ios/docs/packetflow-routing-gates.md

## 1. Entitlement provisioning

[DOC] Signing doc in this repo: paid Apple Developer Program membership is required; a personal team cannot ship a Network Extension with the packet-tunnel-provider entitlement; the entitlement is approved for the team, not the scaffold. Bundle IDs: app `com.packetflow.feed`, extension `com.packetflow.feed.tunnel` (must be prefixed by the app ID). Register the App Group and both bundle IDs with the Network Extension capability, set the real team ID, run xcodegen, and confirm App Groups + Network Extension capabilities resolve in Xcode.

[PENDING] No team ID, provisioning profile, certificate, or App Store Connect record exists in this tree, and none was verified in this session. Provisioning is a blocker for any device run.

## 2. Network Extension limits

[DOC] Extensions run outside the app process and are system-managed; the provider must fail closed. In this tree `startTunnel` fails closed with code 1001, installs no network settings, and never reads/writes `packetFlow` while the engine gate reports missing (packetflow-routing-gates.md).

[PENDING] No fixed memory, CPU, or lifetime budget is stated here. Do not invent one. The exact budget, termination behaviour, and restart behaviour under load must be measured on the device and recorded in the benchmark protocol; a number quoted without that run is not evidence.

## 3. VPN coexistence

[INF] Only one packet-tunnel/VPN configuration should be assumed active at a time for the M2 proof; enabling another VPN, per-app VPN, or a second tunnel during the run is a test variable, not a supported configuration.

[PENDING] Coexistence behaviour (what iOS does when another VPN is enabled, whether PacketFlow is displaced, and what the user sees) is unverified. Test matrix item V-01 covers it; do not claim a result before that run.

## 4. Routing exclusions and outbound recursion

[DOC] Outbound connections use Network.framework public API only: `NWConnection`, `NWParameters`, `NWEndpoint` (packetflow-routing-gates.md). `NWParameters.tcp` with `preferNoProxies` set; TLS only when the engine requires it for a specific destination; no global TLS interception.

[INF] The central M2 risk is a routing loop: a packet taken from `packetFlow`, forwarded by smoltcp, then sent out through an `NWConnection` that itself routes back into the tunnel would recurse. Prevention must be explicit in the forwarding engine — per-destination routing from parsed IP headers, never app identity guessed from ports — and the outbound path must be demonstrably outside the tunnel routes.

[PENDING] Loop prevention, return-path handling, pause/stop teardown, and stale-route behaviour are all unimplemented/unverified. See matrix items R-01 to R-05.

## 5. App Groups

[DOC] App Group `group.com.packetflow.feed` must match in both entitlements files and in the app code; a mismatch makes `containerURL` return nil on both sides (signing-app-groups.md). Keychain sharing is not enabled; add it only when credentials must be shared, and record the group then. No provisioning material is committed.

[PENDING] Container resolution on a real device is unverified; the app root screen must report it, and the expected fail-closed state (forwarding unavailable while the engine is missing) must be observed, not assumed.

## 6. smoltcp adapter

[DOC] In-tree `packet-core::parse_ip` is real and verified locally: `PacketSummary { ip_version, source, destination, protocol, source_port, destination_port, fragmented }`, `TransportProtocol::from_number/number`, `ParseError::{Empty, Truncated, InvalidVersion, TooManyExtensionHeaders, MalformedExtensionHeader, ...}`. smoltcp docs show `DeviceCapabilities::default()` in use and `Instant::from_millis` / `Instant::ZERO`.

[INF] A bounded smoltcp IP device adapter over `packet-core` is the selected design; capture admission must copy raw packets to a bounded queue before parsing, keep forwarding responsive when recording falls behind, count losses, and retain gaps.

[DOC] smoltcp 0.14.0 is pinned in Cargo.lock and the actual Device/RxToken/TxToken adapter passes six host-side tests. [PENDING] Interface/socket polling, TCP/UDP flow-to-NWConnection integration, reassembly, routing and physical-device validation remain incomplete. Adapter tests do not establish maintained internet connectivity.

## 7. Distribution and review

[DOC] M6 is TestFlight, App Store policy review, signed/notarized macOS, and Linux x86_64 AppImage (docs/milestones.md). Windows, Android, USB transport, managed-device per-app VPN, HTTPS decryption, and certificate installation are outside v1 (docs/architecture.md).

[INF] A packet-tunnel app should expect review scrutiny of its VPN purpose, privacy disclosures, and what it does with traffic; a capture-only claim with no decryption is easier to describe honestly than a claim to inspect encrypted content. Keep the store description to what the M2 proof actually does.

[PENDING] No review submission, TestFlight build, or privacy manifest exists. Review outcome is unverified.

## 8. TN3120 validation gate (material)

[DOC] TN3120 lists expected use cases for Network Extension packet-tunnel providers and explicitly lists claimed-traffic proxying to another interface as unsupported; it requires tunnel-to-remote semantics. Current routing documentation also confirms system exclusions apply even with includeAllNetworks.

[INF] The selected local forwarding design must therefore be checked against TN3120 before M2 is claimed: the engine must show its traffic is tunnel-to-remote in TN3120 terms, not a local proxy of claimed traffic to another interface, and any system-excluded traffic must be recorded as excluded, not as forwarded.

[PENDING] Fit of this engine to TN3120 is unverified. This gate does not by itself prove automatic App Store rejection, and it does not change the selected architecture in this note; it is a validation gate for the primary to decide, with the TN3120 text as the source. Record the decision and its evidence in the M2 run notes.

## 9. Local environment evidence (this session)

[DOC] This check ran on Linux `aarch64`, `rustc 1.100.0`, `cargo 1.100.0`. `/Applications/Xcode.app` does not exist here. Supported Host release is Linux x86_64 / macOS 14+ (docs/architecture.md), so this Linux ARM64 host is not a supported release target and proves nothing about iOS behaviour. No physical iPhone was available.

## 9. M2 gates (all pending)

IPv4/IPv6 TCP/UDP, return path, DNS/TLS/QUIC, route-loop prevention, pause/stop, overload, and connectivity — each on a physical iPhone with Mac + Xcode. See `physical-device-test-matrix.md`. Benchmarks are defined, not measured, in `nsh-benchmark-protocol.md`.
