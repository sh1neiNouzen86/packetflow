# Physical-device test matrix (M2)

Runnable on a physical iPhone only. Simulator, unit test, and host build results do not pass any item here. Record result per item as PASS / FAIL / BLOCKED, with device, iOS, build, date, and evidence link. Leave unrun items blank — do not fill in expected results as outcomes.

## Prerequisites (record before any run)

- Mac + Xcode version: ____; iPhone model / iOS: ____; build: ____
- Paid Developer team, packet-tunnel-provider entitlement approved: yes/no
- Bundle IDs `com.packetflow.feed` / `com.packetflow.feed.tunnel`; App Group `group.com.packetflow.feed` matches in both entitlements and code
- No other VPN active at start unless the item says otherwise
- Host absent: the phone is not using the Host as a gateway

## Entitlement and sharing

| ID | Check | Expected (to observe) |
| E-01 | Install app + extension on device | Installs; extension appears under VPN settings |
| E-02 | App Group container | `containerURL` non-nil in app and extension; no mismatch error |
| E-03 | Fail-closed start | With engine missing, `startTunnel` fails closed (code 1001 in scaffold); no routes installed, no `packetFlow` read/write |
| E-04 | Start tunnel with engine present | Tunnel starts; settings installed only after engine gate passes |

## Forwarding

| ID | Check | Expected (to observe) |
| F-01 | IPv4 TCP through tunnel | Request reaches destination; response returns via tunnel |
| F-02 | IPv4 UDP through tunnel | Datagrams reach destination; replies return |
| F-03 | IPv6 TCP through tunnel | Same as F-01 over IPv6 |
| F-04 | IPv6 UDP through tunnel | Same as F-02 over IPv6 |
| F-05 | DNS | Names resolve through the tunnel path; no leak claim without a recorded capture |
| F-06 | TLS | TLS session completes end-to-end; no interception, no certificate installed |
| F-07 | QUIC / unknown protocols | Traffic is preserved with an explicit forwarding status, never silently dropped or relabelled |
| F-08 | Fragmented / truncated packets | No fabricated ports; `packet-core` errors surfaced, not hidden |

## Routing, return path, lifecycle

| ID | Check | Expected (to observe) |
| R-01 | Route-loop prevention | Outbound `NWConnection` traffic does not re-enter the tunnel; no recursion, no runaway packet count |
| R-02 | Return path | Packets from outbound connections are written back through `packetFlow` with original protocols |
| R-03 | Pause | Pausing stops forwarding; resuming restores it without a stale route |
| R-04 | Stop / teardown | `stopTunnel` removes routes; no stale tunnel remains; next start is clean |
| R-05 | Overload | Recording falling behind keeps forwarding responsive; losses counted, gaps retained; bounded queue does not grow unbounded |
| R-06 | Connectivity loss | Airplane mode / network drop, then restore: tunnel recovers or fails closed with a clear state, no silent half-open route |

## VPN coexistence and exclusions

| ID | Check | Expected (to observe) |
| V-01 | Second VPN enabled while PacketFlow runs | Record exactly what iOS does (displaced / blocked / coexists); no assumed outcome |
| V-02 | PacketFlow enabled while another VPN runs | Record exactly what iOS does |
| V-03 | Routing exclusions | Record which destinations, if any, are excluded and by what mechanism; do not claim an exclusion that was not configured and observed |

## TN3120 gate

| ID | Check | Expected (to observe) |
| G-01 | TN3120 tunnel-to-remote semantics | Record how the engine's forwarding maps to TN3120 expected use cases; record any claimed-traffic proxying to another interface as unsupported, not as a pass |
| G-02 | System exclusions with includeAllNetworks | Record which traffic the system excludes even with includeAllNetworks, and confirm excluded traffic is not claimed as forwarded |

## Evidence per item

For each item record: result, device/iOS/build, steps actually run, observed behaviour, capture or log reference, and any deviation. A FAIL is evidence, not a reason to edit the expected column.
