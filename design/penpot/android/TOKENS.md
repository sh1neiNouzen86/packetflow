# PacketFlow Android — TOKENS.md

This file maps PacketFlow tokens to the closest Material 3 roles. It is a mapping, not a Material audit: PacketFlow tokens stay authoritative, and Material names are only a translation aid for Android implementation.

Source: design/penpot/renderkit.py (DARK, LIGHT, FONT, MONO), design/penpot/system/contrast.csv (42 pairs, smallest ratio 4.717, light warn on raised), design/penpot/system/README.md, design/penpot/system/build.py.

## Colour tokens

| Token | Dark | Light | Closest Material 3 role | Rule |
|---|---|---|---|---|
| bg | #141415 | #F5F6F8 | surface | Screen background only; never use as a card fill. |
| surface | #1C1C1F | #FFFFFF | surfaceContainerLow | Default card and sheet fill. |
| raised | #242428 | #EEF1F6 | surfaceContainerHigh | Raised controls, pressed and selected fills. |
| border | #2A2A2D | #DCE1E8 | outlineVariant | Hairline borders and dividers only. |
| text | #EDEDED | #17212E | onSurface | Primary text on bg, surface and raised. |
| muted | #A2A2AD | #5D6B7A | onSurfaceVariant | Secondary text; never for primary actions. |
| accent | #5EEAD4 | #0F766E | primary | Primary actions, active state, progress fill. |
| good | #4AC48F | #18794E | tertiary | Success and capturing state; always pair with a label or icon. |
| warn | #E9A23B | #946000 | tertiary | Warning and gap state; no standard Material warning role exists, so keep the PacketFlow token. |
| bad | #F06A73 | #C03543 | error | Errors and destructive actions; always pair with a label or icon. |
| blue | #8CA8FF | #355CCE | secondary | Info and inferred attribution; never as proven. |

Notes:
- Status colours (good, warn, bad, blue) never encode meaning by hue alone; pair each with text or an icon.
- Light warn #946000 is the darkened form from contrast.csv; do not lighten it back to the dark-theme amber on light backgrounds.
- Border is outlineVariant only; do not use text or muted as a border colour.

## Type

Renderkit uses Arial and monospace only, sizes 10-28, weights 400/600/700. Material names below are the nearest type-scale match, not a font change.

| Renderkit size | Weight | Closest Material type scale | Use |
|---|---|---|---|
| 28 | 700 | headlineMedium | Screen title |
| 27 | 700 | headlineMedium | Screen title, compact frame |
| 22 | 600 | titleLarge | Section heading |
| 20 | 600 | titleLarge | Section heading, compact frame |
| 16 | 400/600 | titleMedium / bodyLarge | Body and card titles |
| 15 | 400/600 | bodyLarge | Body, compact |
| 14 | 400/600 | bodyMedium / labelLarge | Body, mono data, button label |
| 13 | 400 | bodyMedium | Secondary body |
| 12 | 400/600 | bodySmall / labelMedium | Caption and chip label |
| 11 | 400 | labelSmall | Smallest label |
| 10 | 400 | labelSmall | Minimum size; caption only, never body |

Rules:
- Mono (monospace) only for technical values: IPs, ports, timestamps, packet counts.
- Do not introduce sizes outside 10, 11, 12, 13, 14, 15, 16, 20, 22, 27, 28.
- Native typography styles in the system README (Inter / JetBrains Mono) are for Penpot masters; Android screens keep Arial from renderkit.

## Spacing and radius

- Frame: 412x915; 20 px side margins; content between y=128 and y=812 when the navigation bar is shown.
- Spacing scale (px): 4, 8, 12, 16, 24, 32, 48, 64; use 8 and 16 for most gaps, 24 and 32 for sections.
- Radii (px, renderkit only): 0, 2, 5, 7, 8, 12, 13, 15, 24; button 8, panel 12, pill 13.
- Minimum touch target: 44 px (from the system spacing board); keep the 44 px button height from renderkit.
- No Material elevation shadows; depth comes from surface/raised fills and the border token only.

## Not adopted from Material

- Dynamic colour is NOT used; PacketFlow dark and light palettes are fixed.
- Roboto is NOT used; Arial from the system kit is kept.
- No FAB; primary actions use the PacketFlow Button Primary/Secondary/Destructive forms.
- No Material tonal buttons, chips, or navigation bar; use PacketFlow pills, buttons, and the Android navigation pattern from the task brief.
- No Material status colours; good, warn, bad, and blue stay PacketFlow tokens with labels.
- No iOS chrome: no 9:41 notch layout, no iOS tab bar, no Network Extension wording.
