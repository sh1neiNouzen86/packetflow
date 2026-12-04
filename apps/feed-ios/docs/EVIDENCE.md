# Feed scaffold evidence

The iOS 17 UIKit lifecycle and PacketTunnel targets are described by project.yml. The main UI remains compiled NSH Rust, pending the physical-forwarding gate. No SwiftUI substitution is included.

Verified here: all four plist/entitlement files parse; provider startup calls its completion with engine-unavailable error before setting routes or touching packetFlow; zero outbound ports are explicitly rejected. These are static inspections, not native execution.

Sixteen XCTest tests are written. They have not run on this Linux host. Xcode project generation, Apple builds, signing, App Group resolution, XCFramework integration and physical-device tests remain pending. Network.framework connection construction is scaffolding; preferNoProxies does not establish routing-loop avoidance. Apple TN3120 remains a technical/policy validation gate.
