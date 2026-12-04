# Apple bridge foundation

ABI v1 exposes version, maximum packet size, shared packet-core inspection and explicit status codes through a generated C header. `pf_engine_available` is zero. `pf_forward_packet` always refuses forwarding, without dereferencing the buffer. No XCFramework, Apple linking, app capture or connectivity has been demonstrated.

Swift owns buffers; Rust borrows pointers only during each call. The unsafe inspection API requires live initialized input, aligned writable output, no overlap, and no concurrent mutation. Null and size checks cannot prove arbitrary pointer validity. Output changes only when a summary is available. Panics are caught at the inspection boundary; invalid pointer contracts remain caller errors.

Inspection delegates to packet-core, including IPv6 extension handling. Checksums are not validated. Ports are absent when the declared IP/transport header cannot support them. Unknown protocols remain observable. The maximum accepted IP buffer is 65575 bytes (IPv6 header plus ordinary maximum payload).

cbindgen 0.28.0 regenerates the header into Cargo OUT_DIR; build.rs verifies it against `include/packetflow_apple_bridge.h` without modifying source files. After intentional ABI changes, copy the generated file to include and rebuild. C ABI signatures are unchanged by Rust's unsafe annotation. Build the staticlib for Apple targets and assemble the XCFramework on a Mac following apps/feed-ios/docs/xcframework.md; those steps remain pending.
