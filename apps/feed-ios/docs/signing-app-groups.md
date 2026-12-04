# Signing and App Groups setup

Placeholder values in this scaffold:

- App bundle ID: com.packetflow.feed
- Extension bundle ID: com.packetflow.feed.tunnel
- Test bundle ID: com.packetflow.feed.tests
- App Group: group.com.packetflow.feed
- Team: YOUR_TEAM_ID in project.yml

## Prerequisites

- Paid Apple Developer Program membership. A personal team cannot ship a Network Extension with the packet-tunnel-provider entitlement; the entitlement is approved for the team, not the scaffold.
- macOS with Xcode 15 or later, xcodegen installed.
- A physical iPhone running iOS 17 or later for any tunnel test. The simulator cannot run a packet tunnel provider.

## Steps

1. In the Apple Developer portal, register the App Group group.com.packetflow.feed, or the team-prefixed group the team uses. Replace the placeholder in both entitlements files and in EngineGate.swift AppGroup.identifier with the registered identifier. All three places must match.
2. Register the app and extension bundle IDs with the Network Extension capability.
3. In project.yml, set DEVELOPMENT_TEAM to the real team ID for all three targets.
4. Run xcodegen generate, open PacketFlow.xcodeproj, select the PacketFlow target, Signing and Capabilities, and confirm the team resolves and the App Groups and Network Extension capabilities are present.
5. Build for a physical device. A simulator build of the extension target does not prove the tunnel runs.
6. On the device, confirm the App Group container resolves: the app root screen must not report the App Group container as unavailable. With the engine still missing, the screen still reports forwarding unavailable; that is the expected fail-closed state.

## What is not configured here

- Keychain sharing is not enabled. Add it only when the app needs to share credentials with the extension, and record the keychain group then.
- No provisioning profiles, certificates, or team IDs are committed. Never commit them.
- No App Store Connect record, TestFlight group, or privacy manifest is created by this scaffold.

## Common failures

- App Group identifier mismatch between app and extension entitlements: containerURL returns nil on both sides.
- Personal team signing: Xcode reports the packet-tunnel-provider entitlement is not available.
- Wrong bundle ID prefix: the extension bundle ID must be prefixed by the app bundle ID (com.packetflow.feed.tunnel).
