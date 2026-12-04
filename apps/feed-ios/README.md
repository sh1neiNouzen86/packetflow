# PacketFlow Feed (iOS scaffold)

Minimal Swift iOS 17 app plus PacketTunnel extension proof harness. Lifecycle and bootstrap only. No capture, no forwarding, no full UI.

## What this is

- App target PacketFlow: UIKit lifecycle (AppDelegate, SceneDelegate, RootViewController). No SwiftUI anywhere. The single screen reports bootstrap state and nothing else.
- Extension target PacketTunnel: NEPacketTunnelProvider subclass whose startTunnel always fails closed with error domain com.packetflow.feed.error, code 1001, explaining the Rust forwarding engine is not integrated.
- Shared Swift in Sources/Shared: error domain and codes, engine gate, App Group helper, bootstrap state, Network.framework outbound adapter using public API only.
- The compiled Rust NSH UI remains the selected UI path. It is not built here; its future home is apps/feed-ios/ui, excluded from the Cargo workspace in the root Cargo.toml.

## Fail-closed rules

- startTunnel never installs tunnel network settings and never touches packetFlow. It fails before any route exists, so no traffic can be blackholed.
- The outbound adapter refuses to open a connection while the engine gate reports missing. The available-engine branch exists only so the shape is reviewable; it is unreachable until integration.
- Bootstrap is blocked unless the App Group container resolves and the engine reports available. Both are false today.

## Generate the Xcode project

Requires macOS with Xcode 15 or later and xcodegen. No Xcode project is committed; project.yml is the source of truth.

    xcodegen generate

Then open PacketFlow.xcodeproj in Xcode. Replace YOUR_TEAM_ID in project.yml with the real Apple Developer team ID before signing. See docs/signing-app-groups.md.

## Run the tests

In Xcode, run the PacketFlow scheme tests (FeedTests). Tests cover the engine gate, bootstrap states, error codes, the outbound adapter, and the fail-closed startTunnel. They run on simulator or device only; there is no Swift toolchain on the Linux build host, so no Xcode compile is claimed here.

## Layout

- project.yml: xcodegen spec, generates the Xcode project.
- Sources/App: UIKit lifecycle and the bootstrap-only root view controller.
- Sources/Extension: PacketTunnelProvider, fail-closed.
- Sources/Shared: errors, engine gate, App Group helper, bootstrap, outbound adapter.
- Tests/FeedTests: XCTest coverage for the gate, bootstrap, adapter, and provider.
- docs: signing and App Groups, packetFlow and routing gates, XCFramework steps, evidence.

## Docs

- docs/signing-app-groups.md: App Group and signing setup.
- docs/packetflow-routing-gates.md: packetFlow read/write and outbound routing validation gates.
- docs/xcframework.md: XCFramework build steps for the shared Rust engine.
- docs/EVIDENCE.md: changed paths, test claims, limits, dependencies, blockers.

## Not claimed

No Xcode compile on Linux, no physical-iPhone evidence, no forwarding, no capture, no measured performance. The M2 physical-device gates are listed in docs/packetflow-routing-gates.md.
