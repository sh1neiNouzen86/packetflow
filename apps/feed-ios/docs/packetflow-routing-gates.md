# packetFlow read/write and outbound routing validation gates

## Current state

- startTunnel fails closed with code 1001. No tunnel network settings are installed, packetFlow is never read or written, and no route exists.
- The outbound adapter (NetworkOutboundAdapter) refuses connections while the engine gate reports missing.
- Nothing in this scaffold routes traffic anywhere.

## packetFlow gates (M2, physical device only)

packetFlow is the NEPacketTunnelFlow on the provider. Read and write are gated on all of these:

1. The Rust forwarding engine is linked and reports available through ForwardingEngineGate.
2. The smoltcp IP device adapter and outbound connection bridge from the forwarding crate are integrated, not stubbed.
3. Bounded capture admission is in place before parsing: raw packets are copied to a bounded queue first; when recording falls behind, forwarding stays responsive, losses are counted, and gaps are retained.
4. Unknown IP traffic is preserved with an explicit forwarding status, never silently dropped or invented.
5. No ICMP echo response is invented for remote hosts.
6. Return-path handling is implemented: packets from outbound connections are written back through packetFlow with their original protocols.
7. Pause and stop paths are implemented: stopTunnel tears down without leaving routes installed.

Validation, each on a physical iPhone with the M2 checklist:

- IPv4 TCP: a request through the tunnel reaches the destination and the response returns.
- IPv6 TCP and UDP: same, end to end.
- DNS: resolution works through the tunnel without leaking outside it, or the leak is recorded as a known limitation.
- TLS and QUIC: handshakes complete; no decryption is attempted or claimed.
- Route-loop prevention: traffic the phone itself originates for the tunnel destination does not re-enter the tunnel.
- Overload: sustained traffic does not grow memory without bound; capture loss is counted.
- Connectivity loss: losing the network fails visibly and recovers without a stale tunnel.

## Outbound routing gates

- Outbound connections use Network.framework public API only: NWConnection, NWParameters, NWEndpoint. No private API, no raw socket claim.
- NWParameters.tcp with preferNoProxies set. TLS parameters are added only when the forwarding engine requires them for a specific destination; no global TLS interception.
- A connection object is never started by connect; the caller starts it only after the engine gate passes. Today connect always fails with code 1001.
- Per-destination routing is decided by the forwarding engine from parsed IP headers, never by guessing app identity from ports.

## TN3120 feasibility and distribution gate

- Apple TN3120 lists claimed-traffic proxying to another interface as unsupported and requires tunnel-to-remote semantics. Source: https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers.md
- Recorded as a material feasibility and distribution gate for the selected local forwarding design. Not a proven rejection, not an architecture change.
- Fail-closed start remains correct. No packetFlow read or write until this gate is resolved with physical-device or review evidence.
- Resolution is a primary decision, outside this scaffold.

## What must never happen

- Installing tunnel network settings while the engine is missing.
- Reading packets from packetFlow without a bounded consumer.
- Writing packets to packetFlow that were not produced by the forwarding engine or a verified return path.
- Claiming forwarding works from a simulator run, a unit test, or a host build.
