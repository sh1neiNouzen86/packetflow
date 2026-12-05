"""Android phone chrome for PacketFlow Penpot concepts, built only on renderkit tokens.

Frame: 412x915 (common Android compact window in dp). Edge-to-edge: status bar 0-36,
top app bar title at y=104, content area y=128..820, navigation bar 820-892, gesture handle 900.
Use only c.c[<token>] colors (bg surface raised border text muted accent good warn bad blue).
"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from renderkit import Canvas, write_sheet  # noqa: F401  (re-exported for sheet builders)

W, H = 412, 915
CONTENT_TOP, CONTENT_BOTTOM = 128, 812
NAV = ['Capture', 'Sessions', 'Host']


def android(title, subtitle='', active='Sessions', theme='dark', nav=True, back=False):
    """Return a Canvas with Android status bar, top app bar, optional nav bar and gesture handle."""
    c = Canvas(W, H, title, theme)
    c.rect(0, 0, W, H, c.c['bg'], 24, c.c['border'], name='android-frame')
    c.text(20, 25, '9:41', 14, weight=600, name='status-time')
    c.text(W - 96, 25, 'VPN  5G  100%', 12, c.c['muted'], name='status-icons')
    if back:
        c.text(16, 80, '←', 22, name='top-app-bar-back')
        c.text(56, 80, title, 22, weight=600, name='top-app-bar-title')
    else:
        c.text(20, 64, 'PacketFlow Feed', 13, c.c['muted'], 600, name='app-label')
        c.text(20, 100, title, 28, weight=700, name='top-app-bar-title')
    if subtitle:
        c.text(20, 122 if not back else 104, subtitle, 13, c.c['muted'], name='top-app-bar-subtitle')
    if nav:
        c.rect(0, 820, W, 72, c.c['surface'], name='navigation-bar')
        c.line(0, 820, W, 820)
        for i, label in enumerate(NAV):
            x = 34 + i * 136
            on = label == active
            if on:
                c.rect(x + 6, 830, 64, 30, c.c['raised'], 15, name=f'nav-indicator-{label}')
            c.circle(x + 38, 845, 5, c.c['accent'] if on else c.c['muted'])
            c.text(x + 38 - len(label) * 3.4, 880, label, 12, c.c['accent'] if on else c.c['muted'], 600 if on else 400, name=f'nav-{label}')
    c.rect(W / 2 - 54, 902, 108, 4, c.c['text'], 2, name='gesture-handle')
    return c


def note(c, y, s, x=20):
    c.text(x, y, s, 13, c.c['muted'])
    return c


def system_dialog(c, y, title, body_lines, buttons):
    """Android system dialog (not app-styled content): scrim + raised sheet. buttons: list of labels, last is confirm."""
    c.rect(0, 0, W, H, c.c['bg'], 24, name='scrim')
    c.rect(28, y, W - 56, 64 + 22 * len(body_lines) + 60, c.c['raised'], 24, c.c['border'], name='system-dialog')
    c.text(52, y + 44, title, 20, weight=600, name='system-dialog-title')
    for i, line in enumerate(body_lines):
        c.text(52, y + 78 + i * 22, line, 14, c.c['muted'])
    by = y + 64 + 22 * len(body_lines) + 30
    x = W - 52
    for label in reversed(buttons):
        x -= len(label) * 8 + 8
        c.text(x, by, label, 14, c.c['accent'], 600, name=f'system-dialog-{label}')
        x -= 24
    return c
