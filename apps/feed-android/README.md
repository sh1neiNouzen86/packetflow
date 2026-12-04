# Android Feed

Android Feed core, Kotlin, under apps/feed-android. Accepted milestone 2026-12-05, HEAD 7db80ac. See docs/validation/android-results.md for evidence.

## What is accepted

- net: FlowKey, IpPacket, PacketCodec, UdpForwarder
- vpn: TunnelConfig, VpnCounters, VpnEngine, BoundedPacketPump, ProtectedSockets, PacketFlowVpnService, VpnConsent
- Tests: PacketCodecTest 29, UdpForwarderTest 8, BoundedPacketPumpTest 4, VpnModelTest 7. Total accepted 48 JVM tests, OK, Time 2.148.

Packet flow: raw packets go through bounded capture admission before parsing, per docs/architecture.md. Keep forwarding responsive when recording falls behind; count capture losses and retain gaps. Preserve unknown IP traffic.

## What is not accepted

- TCP: TcpForwarder and TcpForwarderTest exist as prototype, 5 JVM tests pass, but connect and outbound writes block the shared packet-pump thread. A focused asynchronous bounded-connect and write fix plus no-stall tests is assigned before responsive-forwarding acceptance. TCP ownership remains active.
- PacketFlowVpnService and VpnConsent were not JVM-compiled; they use Android imports.
- No Gradle scaffold, AndroidManifest, MainActivity, ui, engine, or capture paths in this milestone. Those are pf-a-app owned.
- No Gradle build, Android SDK, device, or emulator verification. Device forwarding is unverified. Do not claim Android forwarding from this milestone.

## Layout

- app/src/main/java/dev/packetflow/feed/net/
- app/src/main/java/dev/packetflow/feed/vpn/
- app/src/test/java/dev/packetflow/feed/net/
- app/src/test/java/dev/packetflow/feed/vpn/

## Verification

- JVM harness: ./run-jvm-tests.sh downloads pinned Temurin JDK 21.0.13.1+2, kotlinc 2.3.21, JUnit 4.13.2 and hamcrest-core 1.3 once into .jvm-tools (untracked, jars sha256-checked), compiles the pure net/vpn sources, and runs the accepted 48 JVM tests. ./run-jvm-tests.sh --with-tcp also compiles TcpForwarder and runs its 5 prototype tests (53 total, not acceptance). Requires curl, tar, unzip, sha256sum, internet, Linux aarch64. No Android SDK, Gradle, device, or emulator.
- Rust workspace: cargo fmt check exit 0, cargo clippy with -D warnings exit 0, cargo test 70 passed, 0 failed.
- Full evidence: docs/validation/android-results.md
