# PacketFlow design system

Design concepts and synthetic data for PacketFlow Feed (iPhone) and PacketFlow Host (macOS/Linux). These resources describe intended behavior; they do not establish capture functionality, accessibility certification, or measured UI performance.

## Resources

- `00-Overview.svg`: two-app organization and standalone/paired journeys.
- `01-Tokens.svg`: four foundation boards: dark colors, light colors, typography, spacing/platform rules.
- `02-Components.svg`: compact visual catalog.
- `components/`: twelve individual, tightly bounded SVG controls and data surfaces used for native Penpot component masters.
- `10-Patterns.svg`: four boards covering control states, validation, tables/status, confirmation dialogs, recovery, platform behavior and accessibility review.
- `contrast.csv`: 42 foreground/background token-pair calculations. The smallest ratio is 4.717 after darkening light warning text to `#946000`. These calculations cover the listed token pairs, not every rendered element or a whole-screen accessibility audit.

## Naming and typography

Colors use `packetflow/{dark|light}/{role}`. Native Penpot components use `packetflow/{controls|status|data}/{name}`. Six native typography styles use `packetflow/type/{display|heading|body|compact|caption|mono}`.

Native typography styles use Inter (32/600, 24/600, 17/400, 14/400, 12/400) and JetBrains Mono (14/400). Portable SVG text uses Arial/sans-serif and monospace fallbacks. Implementation maps body typography to platform fonts and respects Dynamic Type, safe areas, keyboard focus and reduced motion. Imported SVG text remains SVG content; native style assets are available for subsequent editing and native control construction.

## Regenerate

From the repository root:

```sh
python design/penpot/system/build.py
python design/penpot/system/build_guides.py
```

Import SVGs through Penpot's interface. The generators do not call Penpot APIs. Native style/component creation and shared-library publication are separate UI operations.
