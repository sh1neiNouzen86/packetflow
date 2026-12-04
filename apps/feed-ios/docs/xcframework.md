# XCFramework build steps (shared Rust engine)

Status: documented only. No XCFramework is built or committed here, and no step below was run on the Linux host.

## Prerequisites

- macOS with Xcode 15 or later.
- Rust targets installed: aarch64-apple-ios and aarch64-apple-ios-sim.
- cbindgen installed for the C header.
- The shared Rust crate exposing a C ABI (see crates/apple-bridge in the workspace; it currently exposes status and validation only, no mocked successful forwarding).

## Steps

1. Add the iOS targets: rustup target add aarch64-apple-ios aarch64-apple-ios-sim
2. Build the static library for device and simulator from the workspace root, with a pinned toolchain and locked dependencies.
3. Generate the C header with cbindgen into a headers directory next to each build output.
4. Create the XCFramework with xcodebuild -create-xcframework, one -library and -headers pair per slice (device and simulator).
5. Place the resulting PacketFlowRust.xcframework under apps/feed-ios/Frameworks (not committed until the primary approves the binary) and reference it from project.yml as a vendored framework for the PacketTunnel target.
6. Wire ForwardingEngineGate to the real engine presence check: replace the unconditional missing return with a check that the XCFramework symbols linked and the engine initialised. Keep the fail-closed error until that check passes on device.
7. Re-run the FeedTests target and the M2 physical-device gates before claiming anything forwards.

## Notes

- The XCFramework is a build artifact, not source. Version it by the Rust crate version and the git revision it was built from; record both in docs/EVIDENCE.md when one is produced.
- Simulator slices are for development only. Device slices are required for any tunnel claim.
- Do not check a built XCFramework into the repo without the primary engineer approval.
