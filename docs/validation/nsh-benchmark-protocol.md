# NSH benchmark protocol (M3, defined not measured)

Compare the compiled Rust NSH UI against SwiftUI on the same physical iPhone, with a 10,000-row live-updating list, for 30 minutes. No result in this file is a measurement; fill the results table only from a run that follows this protocol.

## Setup (record every run)

- Same physical iPhone, same iOS version, same build configuration for both variants; record model, iOS, Xcode, build, and date.
- Same data feed: 10,000 rows, same live-update rate and content for both variants; same filter set applied in the same order.
- Same starting state: fresh launch, no other VPN/tunnel active, no background apps that update the list, device charged and thermally settled; record battery and thermal state at start.
- One variant per run; alternate order across runs to avoid order bias; at least 3 runs per variant before comparing.

## Procedure (30 minutes per run)

1. Cold launch; record startup time to first rendered list.
2. Idle live updates, 5 minutes: rows update in place, no scrolling.
3. Scrolling, 10 minutes: steady scroll through the list at a fixed pace, then back to top; record frame times throughout.
4. Filtering, 5 minutes: apply the same filter sequence; record filter latency and frame times during each change.
5. Mixed live updates + scrolling, 10 minutes.
6. Stop; record peak and end memory, and export the raw frame-time log.

## Metrics

- Frame times: p50, p95, p99, mean, and dropped-frame count, from frame timestamps (CADisplayLink / Instruments). Report all three percentiles and the mean; a mean alone is not a result.
- Startup: time from launch to first rendered list, per run.
- Memory: peak and end resident memory (Instruments Allocations), per run; note any growth trend over the 30 minutes.
- Binary size: app binary + extension binary, per variant, from the same build configuration.
- Filtering: time from filter input to rendered filtered list, per filter in the sequence; plus rows rendered after each filter.
- Stability: crashes, tunnel drops, or extension terminations during the run, with timestamps.

## Targets (not results)

Target 60 Hz and bounded memory (docs/architecture.md). A target is not a measurement: a run passes only if its recorded p50/p95/p99, memory, and stability meet the target in the results table, on the same device, in the same conditions.

## Results table (fill per run)

| Run | Variant | Device / iOS | p50 ms | p95 ms | p99 ms | Dropped | Startup s | Peak MB | End MB | Binary MB | Filter ms | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | NSH | | | | | | | | | | |
| 1 | SwiftUI | | | | | | | | | | |

## Invalid runs

Discard and re-run if: the device thermally throttles, another VPN/tunnel starts, the app is backgrounded, the feed rate differs between variants, or the frame log is incomplete. Record discarded runs and why; do not silently drop them.
