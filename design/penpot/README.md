# PacketFlow design concepts

The PacketFlow Penpot project contains four files:

- **PacketFlow Design System**: foundations, overview and journeys, interaction patterns, and a published shared library with 12 native components, 22 colors, and 6 typography styles.
- **PacketFlow Feed mockups**: 16 iPhone concepts across 03 Capture, 04 Inspect and export, 05 States, and 08 Settings and recovery.
- **PacketFlow Host mockups**: 14 desktop concepts across 06 macOS, 07 Linux, and 09 Pairing and settings.
- **PacketFlow Android mockups**: 33 Android Feed concepts on nine pages, A00 Components to A08 Light (see `android/README.md`).

Each mockup page contains an imported SVG sheet with labeled frame groups. The views are design concepts using synthetic data, not interactive prototypes or evidence of implemented capture or measured performance. The SVG imports are not necessarily native editable text or instances bound to library styles. The shared design system is linked to all three mockup files.

## Sources and regeneration

- `system/README.md` describes design-system sources and contrast calculations.
- `feed/README.md` inventories the Feed sheets; run `python3 design/penpot/feed/build.py` to regenerate them.
- `host/README.md` inventories Host sheets, checks, and preview rendering; run `python3 design/penpot/host/build.py` and `python3 design/penpot/host/check.py`.
- PNGs are previews of the corresponding SVG sheets; the build scripts and shared `renderkit.py` are the source.

On 2026-12-04, each mockup file was reloaded in Penpot after import; the visible recovery or settings sheet and the shared library link persisted. Individual sheets were inspected on import. The design system had previously been reloaded and published as a team library. Contrast calculations describe listed token pairs only, not a whole-screen accessibility audit.

On 2026-12-05 the nine Android sheets were imported into a new PacketFlow Android mockups file, one page per sheet, and the PacketFlow Design System library was connected. After a browser reload, the library link and the imported pages persisted. The other three files were not opened or changed.
