# Feed mockups - 16 screens

Deterministic build: python3 build.py (stdlib plus shared renderkit only).
Source: build.py. Sheets: 03-Feed-Capture.svg, 04-Feed-Inspect-Export.svg, 05-Feed-States.svg, 08-Feed-Settings-Recovery.svg.
Canvas per frame: 390x844 phone. Sheets: 2 columns, 4 frames each, 972x2040.
Synthetic sample data only (192.0.2.x, 198.51.100.x, 203.0.113.x, 2001:db8::). No real capture data.
Design concepts only, not a claim that features are implemented.
Attribution is user-labelled or inferred, never proven; TLS payload hidden, never decrypted.

## Inventory

03-Feed-Capture.svg
- A Sessions home - Sessions / On-device captures
- B Investigation setup - Investigation / Scope before you start
- C Live capture - Live capture / Recording - 04:12 elapsed
- D Stopped saved session - Session saved / Stored on this device

04-Feed-Inspect-Export.svg
- E Packet list and filters - Packets / 1,284 in this session
- F Packet detail - Packet detail / #482 - IPv6 / TCP
- G Export - Export / Wireshark-ready files
- H Pair Host - Pair Host / Optional, phone works alone

05-Feed-States.svg
- I Empty and import (light) - No sessions yet / Import or start a capture
- J Network Extension setup - Enable capture / System permission needed
- K Recorder backlog and gap - Recorder status / Forwarding stays responsive
- L Reconnection and offline - Connection / Offline source stays durable

08-Feed-Settings-Recovery.svg
- M Settings and limits - Settings / Storage and recording limits
- N Paired device detail - Paired device / MacBook Pro, paired 09:12
- O Export ready and share retry - Export ready / Morning commute, 4.2 MB
- P Storage full and recovery - Storage full / Recording stopped, forwarding on

## Checks

- Build prints: feed: 16 frames, 4 sheets
- XML parse: 03 171 elements, 04 162 elements, 05 140 elements, 08 148 elements
- rsvg-convert previews rendered: 03, 04, 05, 08 PNGs, 212-225 KB each (216472 / 226278 / 230104 / 225553 bytes)
- Final08 2026-12-04: M retention Keep until I delete / Automatic deletion Off, no silent loss of original captures; O Export ready, PCAPNG 100% ready, 4.2 MB of 4.2 MB, full bar, File ready, not sent, Retry share; 08 SVG 17798 (was 17802), PNG 225553 (was 226620); 03/04/05 unchanged; stale strings 0 (Exporting, 62% done, 2.6 MB, 30 days, Oldest deleted, Files unavailable, Keep sessions)
- Rebuild 2026-12-04 (renderkit LIGHT warn #996300 to #946000): build.py runs clean, 16 frames, 4 sheets; SVG sizes unchanged (20320 / 19453 / 17037 / 17802); light frame I uses no warn, so LIGHT warn #946000 count 0 in all four SVGs and old #996300 count 0; dark warn #E9A23B occurrences 03: 4, 04: 2, 05: 3, 08: 4 (13 total, matches 13 warn uses in build.py)
- Pixel inspection unavailable (image proxy returned no pixels); verification is XML plus text plus successful render
- Titles under 30 characters (P subtitle 32 chars, fits at 13px); detail rows below content height 740 (M-P max 686); bottom nav on every frame
