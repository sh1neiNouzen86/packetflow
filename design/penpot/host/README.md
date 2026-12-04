# Host mockups — 14 screens

Deterministic build: python3 build.py (stdlib plus shared renderkit only).
Source: build.py. Sheets: 06-Host-macOS.svg, 07-Host-Linux.svg, 09-Host-Pairing-Settings.svg.
Canvas per frame: 1600x1000 desktop. Sheets 06/07 use 2 columns, 09 uses 1 column.
Synthetic sample data only (192.0.2.x, 198.51.100.x, 2001:db8::). No real capture data.
Design concepts only, not a claim that features are implemented.

## Files

- build.py — deterministic builder, 14 frames
- 06-Host-macOS.svg — 8 frames, 84581 bytes, sheet 3392x4640
- 07-Host-Linux.svg — 4 frames, 47764 bytes, sheet 3392x2352
- check.py — XML parse check (frames, tags, sizes)
- preview-06.png — rsvg-convert render of 06-Host-macOS.svg
- preview-07.png — rsvg-convert render of 07-Host-Linux.svg
- 09-Host-Pairing-Settings.svg — 2 frames, 17038 bytes, sheet 1728x2352
- preview-09.png — rsvg-convert render of 09-Host-Pairing-Settings.svg

## Inventory — macOS (06-Host-macOS.svg, dark)

- A Session library — portable PCAPNG files, import independent of capture, session tags and loss counts, originals intact
- B Packet inspection — filter bar, packet table, packet details, inferred label and uncertain app attribution
- C Advanced TShark filter — TShark display filter, syntax error, cancellation state, flow details
- D Interface capture — interface list, app-managed bundled dumpcap helper, explicit OS authorization helper-only, UI unprivileged, no whole-app root
- E Paired Feed live mirror — paired Feed, live mirror gap and reconcile
- F Export bundle — filtered export to a new file, original intact
- G Agent tools MCP — five MCP tools, stdio local read-only default, bounded pagination, content untrusted
- H Rune automation — opt-in, resource budget, no ambient filesystem, network, or process access

## Inventory — Linux (07-Host-Linux.svg)

- I Library light — session library, light theme
- J Inspection dark — packet inspection, dark theme
- K dumpcap permissions — app-managed helper setup, bundled dumpcap version and license status, explicit OS authorization, Check again, bounded helper-only privilege, UI unprivileged, no whole-app root
- L Offline transfer export — offline transfer methods, Files/file-manager copy, HTTPS paired transfer with paired certificate and auth, files with checksums, reconnect repair

## Inventory — Pairing/Settings (09-Host-Pairing-Settings.svg, columns 1)

- M Host pairing setup — SAMPLE QR, pinned cert SHA-256 fingerprint, single-use secret expiry, waiting then explicit session-control permission on phone, local-network only
- N Host settings — local capture storage managed paths, bounded recording policy, managed TShark/dumpcap version/license status, MCP stdio read-only default, Rune disabled, no cloud account

## Checks (2026-12-04)

- build.py runs clean: macOS frames 8, Linux frames 4, total 12
- XML parse: 06 has 445 text, 91 rect, 32 circle, 58 line; 07 has 267 text, 45 rect, 4 circle, 39 line; 0 empty text elements in either sheet
- Frame IDs verified: A-Session-library, B-Packet-inspection, C-Advanced-TShark-filter, D-Interface-capture, E-Paired-Feed-live-mirror, F-Export-bundle, G-Agent-tools-MCP, H-Rune-automation, I-Library-light, J-Inspection-dark, K-dumpcap-permissions, L-Offline-transfer-export
- Keyword check present in sheets: tshark, dumpcap, mcp, rune, stdio, read-only, pagination, untrusted, syntax, cancel, unprivileged, budget, ambient, mirror, reconcile, offline, reconnect, portable, inferred, attribution, loss, tags, bundle, intact, 192.0.2., 198.51.100., 2001:db8
- rsvg-convert renders both sheets, exit 0: preview-06.png 456K, preview-07.png 259K
- Revision 2026-12-04 (root review): D and K now show app-managed bundled helper setup, not package-manager setup; K shows version/license status, explicit OS authorization, Check again, bounded helper-only privilege; L replaces unauthenticated HTTPS with Files/file-manager copy, HTTPS paired transfer requires paired certificate and auth; stale strings (package manager, Open setup guide, Request privilege, Local share, system installer) absent from build.py and both SVGs
- Revision 2026-12-04 (B/J/E coherence): B filter is ip.addr == 192.0.2.10, count 335 of 12,480 (flows 214+96+18+7); C DNS flow corrected 192.0.2.15 to 192.0.2.10:52001; J already DNS-only, 18 count; E gap coherent (1,042-1,045, 4 packets, 3.6 KB, received 1,044 of 1,048, 1 held batch); stale 192.0.2.15 and filtered: 214 absent from build.py and both SVGs
- Additive 09 2026-12-04: build.py runs clean: macOS 8, Linux 4, pairing 2, total 14; XML parse: 09 has 84 text, 23 rect, 5 circle, 13 line; 0 empty text elements in all three sheets; frame IDs M-Host-pairing-setup, N-Host-settings verified; keywords present in 09 (SAMPLE QR, SHA-256 fingerprint, Pinned, single-use, Expires, Waiting, TShark, dumpcap, MCP, read-only, Rune, Disabled, No cloud account); stale strings absent from build.py and all three SVGs (0 in 06/07 too); check.py now reports empty_text 0 per sheet; sheet dims verified 06 3392x4640, 07 3392x2352, 09 1728x2352; corrected top line: 06/07 2 columns, 09 1 column; rsvg-convert renders 09, exit 0: preview-09.png 108402 bytes, 864x1176; main sheets byte-identical (06: 84581, 07: 47764)
- Rebuild 2026-12-04 (renderkit LIGHT warn #996300 to #946000): build.py runs clean, 8+4+2=14; check.py exit 0, empty_text 0 all sheets; light frames I, L, N use no warn, so LIGHT warn count 0 in all three SVGs and old #996300 count 0; dark warn #E9A23B occurrences 06: 15, 07: 2, 09: 3; SVGs byte-identical (06: 84581, 07: 47764, 09: 17012); previews re-rendered exit 0 (preview-06.png 466559 bytes, preview-07.png 265265 bytes, preview-09.png 108402 bytes)
- Pixel inspection via image read was unavailable in this session (proxy returned no pixels); verification above is XML plus text content plus successful render

## Rebuild

- python3 build.py
- python3 check.py
- rsvg-convert --width 1696 06-Host-macOS.svg -o preview-06.png
- rsvg-convert --width 1696 07-Host-Linux.svg -o preview-07.png
- rsvg-convert --width 864 09-Host-Pairing-Settings.svg -o preview-09.png

- Final review 2026-12-04: Host settings explicitly keep originals until deletion and show automatic deletion off; sheet regenerated and imported in Penpot.
