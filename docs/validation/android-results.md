# Android Feed validation — 2026-12-05

Scope: accepted Kotlin core under apps/feed-android, HEAD 7db80ac, branch main. Accepted paths are net FlowKey, IpPacket, PacketCodec, UdpForwarder, TcpForwarder and the vpn package, plus their tests.

## Accepted JVM unit tests — 55 passed, 0 failed

Tooling: Temurin JDK 21.0.13.1+2, kotlinc 2.3.21, JUnit 4.13.2, hamcrest-core 1.3, kotlin-stdlib from kotlinc lib. Reproducible harness: apps/feed-android/run-jvm-tests.sh, downloads pinned tooling once into apps/feed-android/.jvm-tools (untracked).

Method: compile pure net and vpn sources with kotlinc, compile tests with junit and hamcrest on classpath, run org.junit.runner.JUnitCore with kotlin-stdlib.jar on the runtime classpath.

Accepted run: JUnit version 4.13.2, 55 dots, Time 2.159, OK (55 tests).

Harness re-run 2026-12-05: ./run-jvm-tests.sh, JUnit version 4.13.2, 55 dots, Time 2.159, OK (55 tests).

Counts:

- PacketCodecTest 29
- UdpForwarderTest 8
- BoundedPacketPumpTest 4
- VpnModelTest 7, TunnelConfigTest 5 and VpnCountersTest 2
- TcpForwarderTest 7

TCP is now included in acceptance: TcpForwarderTest 7 tests pass as part of the 55-test run, including stalled-connect/send no-stall checks.

Accepted file sizes, lines:

- net FlowKey.kt 24, IpPacket.kt 96, PacketCodec.kt 279, UdpForwarder.kt 235, TcpForwarder.kt 376
- vpn BoundedPacketPump.kt 121, PacketFlowVpnService.kt 226, ProtectedSockets.kt 33, TunnelConfig.kt 89, VpnConsent.kt 23, VpnCounters.kt 69, VpnEngine.kt 69
- tests PacketCodecTest.kt 536, UdpForwarderTest.kt 186, TcpForwarderTest.kt 281, BoundedPacketPumpTest.kt 85, VpnModelTest.kt 70

Excluded from acceptance: none of the JVM-tested core; TcpForwarder.kt 376 lines and TcpForwarderTest.kt 281 lines are now accepted.

## Rust workspace verification — 2026-12-05

- cargo fmt --all -- --check: exit 0
- cargo clippy --workspace --locked --all-targets -- -D warnings: exit 0
- cargo test --workspace --locked: 70 passed, 0 failed, 24 test-result lines, no FAILED lines
- git diff --check: exit 0
- Re-verified 2026-12-05 with the same commands: fmt exit 0, clippy exit 0, cargo test 70 passed, 0 failed, 24 test-result lines.

## Limits and pending gates

- TCP JVM-accepted only: TcpForwarder is asynchronous with bounded connect/write and stalled-connect/send no-stall tests (7 tests, JVM loopback proof only). No Android/TUN or device proof; do not claim Android forwarding from this milestone.
- PacketFlowVpnService.kt and VpnConsent.kt were not JVM-compiled; they use Android imports.
- No Gradle scaffold, AndroidManifest, MainActivity, ui, engine, or capture paths in this milestone; those are pf-a-app owned and not verified here.
- No Gradle build, Android SDK, adb, device, or emulator check has run. Device forwarding is unverified.
- No Gradle testDebugUnitTest run.

## Test-only dependencies

- junit 4.13.2, sha256 8e495b634469d64fb8acfa3495a065cbacc8a0fff55ce1e31007be4c16dc57d3
- hamcrest-core 1.3, sha256 66fdef91e9739348df7a096aa384a5685f4e875584cce89386a7a47251c4d8e9
- kotlin-stdlib 2.3.21, from kotlinc lib
- These are test-only, downloaded to the run dir, not staged, not bundled, not in Cargo.lock. See docs/dependency-notices.md.
