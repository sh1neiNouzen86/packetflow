# Android Feed validation — 2026-12-05

Scope: accepted Kotlin core under apps/feed-android, HEAD 7db80ac, branch main. Accepted paths are net FlowKey, IpPacket, PacketCodec, UdpForwarder and the vpn package, plus their tests. TCP is prototype, not accepted; see Limits.

## Accepted JVM unit tests — 48 passed, 0 failed

Tooling: Temurin JDK 21.0.13.1+2, kotlinc 2.3.21, JUnit 4.13.2, hamcrest-core 1.3, kotlin-stdlib from kotlinc lib. Reproducible harness: apps/feed-android/run-jvm-tests.sh, downloads pinned tooling once into apps/feed-android/.jvm-tools (untracked).

Method: compile pure net and vpn sources with kotlinc, compile tests with junit and hamcrest on classpath, run org.junit.runner.JUnitCore with kotlin-stdlib.jar on the runtime classpath.

Accepted run: JUnit version 4.13.2, 48 dots, Time 2.148, OK (48 tests). JUNIT48_EXIT 0.

Harness re-run 2026-12-05: ./run-jvm-tests.sh, JUnit version 4.13.2, 48 dots, Time 2.182, OK (48 tests).

Counts:

- PacketCodecTest 29
- UdpForwarderTest 8
- BoundedPacketPumpTest 4
- VpnModelTest 7, TunnelConfigTest 5 and VpnCountersTest 2

A full 53-test run including TCP also passed, Time 2.149, OK (53 tests), but the 5 TCP tests are not acceptance evidence; see Limits.

Accepted file sizes, lines:

- net FlowKey.kt 24, IpPacket.kt 96, PacketCodec.kt 279, UdpForwarder.kt 235
- vpn BoundedPacketPump.kt 121, PacketFlowVpnService.kt 226, ProtectedSockets.kt 33, TunnelConfig.kt 89, VpnConsent.kt 23, VpnCounters.kt 69, VpnEngine.kt 69
- tests PacketCodecTest.kt 536, UdpForwarderTest.kt 186, BoundedPacketPumpTest.kt 85, VpnModelTest.kt 70

Excluded from acceptance: TcpForwarder.kt 306 lines and TcpForwarderTest.kt 195 lines.

## Rust workspace verification — 2026-12-05

- cargo fmt --all -- --check: exit 0
- cargo clippy --workspace --locked --all-targets -- -D warnings: exit 0
- cargo test --workspace --locked: 70 passed, 0 failed, 24 test-result lines, no FAILED lines
- git diff --check: exit 0
- Re-verified 2026-12-05 with the same commands: fmt exit 0, clippy exit 0, cargo test 70 passed, 0 failed, 24 test-result lines.

## Limits and pending gates

- TCP prototype, not accepted: TcpForwarderTest 5 tests pass on JVM, but the TCP owner reports connect and outbound writes block the shared packet-pump thread. A focused asynchronous bounded-connect and write fix plus no-stall tests is assigned before responsive-forwarding acceptance. TCP ownership remains active. Do not claim Android forwarding from this milestone.
- PacketFlowVpnService.kt and VpnConsent.kt were not JVM-compiled; they use Android imports.
- No Gradle scaffold, AndroidManifest, MainActivity, ui, engine, or capture paths in this milestone; those are pf-a-app owned and not verified here.
- No Gradle build, Android SDK, adb, device, or emulator check has run. Device forwarding is unverified.
- No Gradle testDebugUnitTest run.

## Test-only dependencies

- junit 4.13.2, sha256 8e495b634469d64fb8acfa3495a065cbacc8a0fff55ce1e31007be4c16dc57d3
- hamcrest-core 1.3, sha256 66fdef91e9739348df7a096aa384a5685f4e875584cce89386a7a47251c4d8e9
- kotlin-stdlib 2.3.21, from kotlinc lib
- These are test-only, downloaded to the run dir, not staged, not bundled, not in Cargo.lock. See docs/dependency-notices.md.
