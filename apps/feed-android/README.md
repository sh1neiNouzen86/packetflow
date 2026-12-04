# Android Feed

Android Feed core, Kotlin, under apps/feed-android. Accepted milestone 2026-12-05, HEAD 7db80ac. See docs/validation/android-results.md for evidence.

## What is accepted

- net: FlowKey, IpPacket, PacketCodec, UdpForwarder, TcpForwarder
- vpn: TunnelConfig, VpnCounters, VpnEngine, BoundedPacketPump, ProtectedSockets, PacketFlowVpnService, VpnConsent
- Tests: PacketCodecTest 29, UdpForwarderTest 8, TcpForwarderTest 7, BoundedPacketPumpTest 4, VpnModelTest 7. Total accepted 55 JVM tests, OK, Time 2.159.

Packet flow: raw packets go through bounded capture admission before parsing, per docs/architecture.md. Keep forwarding responsive when recording falls behind; count capture losses and retain gaps. Preserve unknown IP traffic.

## Android app shell and development VM (2026-12-05)

- Standard Gradle project (AGP 9.5.3, Gradle 9.6.1, compile/target SDK 37, minSdk 30), app id dev.packetflow.feed. Minimal framework-Views UI (MainActivity, ui/FeedStatus) shows observed build, device and VPN-gate state.
- Built, installed and running in a real Android 17 (API 37) arm64 Cuttlefish VM under KVM on this aarch64 host. Edit/reload loop: incremental rebuild + reinstall + relaunch, about 2.2 s from save to the visible change. This is not hot reload.
- Entry point: tools/pf-android (up, run, watch, status, down, check, ...). Guide, pinned versions, measurements and limitations: docs/development/android.md.
- PacketFlowVpnService and VpnConsent now compile against the Android SDK. One fix was needed: the inner-class `Builder()`.

## What is not accepted

- TCP/UDP device forwarding: JVM-accepted only; no Android TUN verification.
- The VPN service is not declared in the manifest (gated), so the installed app cannot capture or forward traffic. No device forwarding claim.
- The VM is virtual (Cuttlefish); there is no physical Android device verification.

## Layout

- app/src/main/AndroidManifest.xml, app/src/main/res/, app/src/debug/res/ (dev-only banner)
- app/src/main/java/dev/packetflow/feed/MainActivity.kt and ui/
- app/src/main/java/dev/packetflow/feed/net/
- app/src/main/java/dev/packetflow/feed/vpn/
- app/src/test/java/dev/packetflow/feed/net/
- app/src/test/java/dev/packetflow/feed/vpn/

## Verification

- JVM harness: ./run-jvm-tests.sh downloads pinned Temurin JDK 21.0.13.1+2, kotlinc 2.3.21, JUnit 4.13.2 and hamcrest-core 1.3 once into .jvm-tools (untracked, jars sha256-checked), compiles the pure net/vpn sources, and runs the accepted 55 JVM tests, including TcpForwarder and its 7 tests. --with-tcp remains accepted for compatibility but is no longer needed. Requires curl, tar, unzip, sha256sum, internet, Linux aarch64. No Android SDK, Gradle, device, or emulator.
- Gradle: tools/pf-android check runs assembleDebug, testDebugUnitTest (59 tests: the 55 core tests plus 4 FeedStatusTest) and lintDebug (no issues).
- Rust workspace: cargo fmt check exit 0, cargo clippy with -D warnings exit 0, cargo test 70 passed, 0 failed.
- Full evidence: docs/validation/android-results.md
