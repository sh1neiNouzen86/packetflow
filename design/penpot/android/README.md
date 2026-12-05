# Android Feed mockups - 33 frames

Deterministic build: for f in build_*.py; do python3 $f; done then python3 check.py (stdlib plus androidkit and shared renderkit only).
Source: build_*.py in design/penpot/android/. Canvas per frame: 412x915 phone, 20 px side margins, content between y=128 and y=812 when nav bar shown. A07 uses large-screen frames.
Purpose: Android Feed design concepts, built on the PacketFlow design system; not iPhone mockups relabelled. No 9:41 notch layout, no iOS tab bar, no Network Extension wording.
Synthetic sample data only (192.0.2.x, 198.51.100.x, 203.0.113.x, 2001:db8::). No real capture data.
Design concepts only, not a claim that features are implemented.

## Build

- for f in build_*.py; do python3 $f; done
- python3 check.py

## Inventory

A00-Android-Components.svg
- A00 Android components

A01-Android-Capture.svg
- A01-A Sessions home
- A01-B Capture setup
- A01-C Live capture
- A01-D Session saved

A02-Android-Permissions.svg
- A02-A Before VPN consent
- A02-B System VPN consent (Android system UI)
- A02-C Notification permission
- A02-D Another VPN is active

A03-Android-Inspect.svg
- A03-A Packet list
- A03-B Packet detail
- A03-C Flows by app
- A03-D Gaps in this session

A04-Android-Export.svg
- A04-A Export options
- A04-B Save to (Android system picker)
- A04-C Exporting
- A04-D Export finished

A05-Android-States.svg
- A05-A Empty (light)
- A05-B Recorder falling behind
- A05-C Storage low
- A05-D Storage full

A06-Android-Settings.svg
- A06-A Settings
- A06-B Pair Host
- A06-C Paired Host detail
- A06-D Recover interrupted session

A07-Android-Large-Screen.svg
- A07-A Tablet sessions + packets
- A07-B Foldable unfolded packet detail
- A07-C Tablet live capture
- A07-D Tablet export

A08-Android-Light.svg
- A08-A Sessions home
- A08-B Live capture
- A08-C Packet list
- A08-D Export finished

## Honesty notes

- Synthetic data only: IPs 192.0.2.x, 198.51.100.x, 203.0.113.x, 2001:db8::/32; hostnames example.com and example.net. No real apps captured data.
- SVG imports in Penpot are not native editable text nor library-bound instances.
- App attribution is reported by Android or labelled by you, never proven. Unknown stays Unknown app.
- Capture is via VpnService; only one VPN active at a time. Android 13+ needs POST_NOTIFICATIONS for the foreground-service notification. Export is via the system Save to picker or share sheet.
- Not interactive prototypes; no device evidence. TLS payloads shown as encrypted, never decrypted.

## Penpot import

Imported 2026-12-05 into a new PacketFlow Android mockups file in the PacketFlow project: nine pages (A00 Components, A01 Capture, A02 Permissions, A03 Inspect, A04 Export, A05 States, A06 Settings, A07 Large screen, A08 Light), each holding one imported SVG group named after its sheet. The PacketFlow Design System library is connected; the file itself is not published as a library. Checked after a browser reload. Other Penpot files were not modified.
