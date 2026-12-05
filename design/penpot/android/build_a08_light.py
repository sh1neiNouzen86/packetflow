"""A08 Android Light: Sessions home, Live capture, Packet list, Export finished.
Built only on androidkit + renderkit tokens, theme='light', synthetic data only.
"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from androidkit import android, note, write_sheet, W, H  # noqa: F401

OUT = Path(__file__).resolve().parent


def stat(c, x, y, value, label, color=None):
    c.text(x, y, value, 20, color or c.c['text'], 700)
    c.text(x, y + 22, label, 12, c.c['muted'])
    return c


def bar(c, x, y, w, pct, color=None):
    c.rect(x, y, w, 10, c.c['raised'], 5)
    c.rect(x, y, max(8, int(w * pct / 100)), 10, color or c.c['accent'], 5)
    return c


def session_card(c, y, title, sub, tag):
    c.panel(20, y, 372, 78)
    c.text(40, y + 30, title, 16, weight=600)
    c.text(40, y + 54, sub, 13, c.c['muted'])
    c.pill(308, y + 16, tag)
    return c


def packet_row(c, y, line, sub):
    c.text(40, y, line, 13, weight=600, mono=True)
    c.text(40, y + 20, sub, 12, c.c['muted'], mono=True)
    return c


def frame_a():
    c = android('Sessions', 'On-device captures', active='Sessions', theme='light')
    c.pill(20, 150, 'All')
    c.pill(92, 150, 'Saved', 'muted')
    c.pill(176, 150, 'Live', 'good')
    c.panel(20, 190, 372, 110, 'This week')
    stat(c, 40, 258, '3', 'sessions')
    stat(c, 136, 258, '1,284', 'packets')
    stat(c, 246, 258, '4.2 MB', 'largest')
    session_card(c, 320, 'Morning commute', '09:12, 1,284 packets, 4.2 MB', 'Wi-Fi')
    session_card(c, 410, 'Maps check', '08:40, 312 packets, 980 KB', 'Labelled')
    session_card(c, 500, 'Evening test', 'Yesterday, 640 packets, 2.1 MB', 'Wi-Fi')
    c.button(20, 596, 372, 'Start capture', primary=True)
    note(c, 672, 'Captures stay on this device.')
    return c


def frame_b():
    c = android('Live capture', 'Recording - 04:12 elapsed', active='Capture', theme='light')
    c.panel(20, 150, 372, 110, 'Now')
    stat(c, 40, 218, '8,412', 'packets')
    stat(c, 146, 218, '3.1 MB', 'bytes')
    stat(c, 246, 218, '12', 'not recorded', c.c['warn'])
    c.panel(20, 272, 372, 96, 'Scope')
    c.text(40, 330, 'Wi-Fi + Cellular, VpnService', 14)
    c.text(40, 354, 'Raw unknown packets kept: 37', 14, c.c['muted'])
    c.panel(20, 380, 372, 150, 'Recent packets')
    c.text(40, 438, '09:41:02  TCP  443  1,240 B', 13, mono=True)
    c.text(40, 464, '09:41:01  UDP  53  96 B', 13, mono=True)
    c.text(40, 490, '09:41:00  TCP  443  512 B', 13, mono=True)
    c.text(40, 516, 'Gap: 12 packets not recorded, forwarding continued', 13, c.c['warn'])
    c.button(20, 554, 176, 'Pause')
    c.button(216, 554, 176, 'Stop', danger=True)
    note(c, 630, 'Losses are counted, never hidden.')
    return c


def frame_c():
    c = android('Packets', '1,284 in this session', active='Sessions', theme='light')
    c.rect(20, 150, 372, 44, c.c['raised'], 8, c.c['border'])
    c.text(36, 178, 'Search host, port, protocol', 14, c.c['muted'])
    c.pill(20, 208, 'TCP')
    c.pill(92, 208, 'UDP')
    c.pill(164, 208, 'IPv6')
    c.pill(236, 208, 'TLS')
    c.panel(20, 246, 372, 96, 'Filters')
    c.text(40, 304, 'Protocol TCP, Port 443', 14)
    c.text(40, 328, 'Label: Maps, Labelled by you', 14, c.c['muted'])
    c.panel(20, 354, 372, 276, 'Packet list')
    packet_row(c, 412, '09:41:02  TCP  443  1,240 B', '2001:db8::a1 - 2001:db8::b2')
    packet_row(c, 456, '09:41:01  UDP  53  96 B', '2001:db8::a1 - 2001:db8::53')
    packet_row(c, 500, '09:41:00  TCP  443  512 B', '2001:db8::a1 - 2001:db8::b2')
    packet_row(c, 544, '09:40:58  TCP  80  1,024 B', '2001:db8::a1 - 203.0.113.34')
    packet_row(c, 588, '09:40:55  UDP  123  48 B', '2001:db8::a1 - 2001:db8::123')
    c.button(20, 654, 372, 'Open selected packet', primary=True)
    note(c, 730, 'Summary only. No payload export.')
    return c


def frame_d():
    c = android('Export finished', 'Morning commute, 4.2 MB', active='Sessions', theme='light')
    c.panel(20, 150, 372, 118, 'Progress')
    c.text(40, 214, 'PCAPNG  100% ready', 16, weight=600)
    bar(c, 40, 232, 332, 100)
    c.text(40, 262, '4.2 MB of 4.2 MB written', 13, c.c['muted'])
    c.panel(20, 280, 372, 96, 'Saved')
    c.text(40, 338, 'File saved via system Save to picker.', 14)
    c.text(40, 362, 'Share sheet available from Files.', 13, c.c['muted'])
    c.panel(20, 388, 372, 96, 'Original intact')
    c.text(40, 446, 'Session unchanged, 1,284 packets', 14, weight=600)
    c.text(40, 470, 'Gaps preserved, nothing rewritten', 13, c.c['muted'])
    c.button(20, 508, 372, 'Share file', primary=True)
    c.button(20, 576, 372, 'Save another copy')
    note(c, 652, 'Original bytes and gaps preserved.')
    return c


def main():
    frames = [
        ('A08-A Sessions home', frame_a()),
        ('A08-B Live capture', frame_b()),
        ('A08-C Packet list', frame_c()),
        ('A08-D Export finished', frame_d()),
    ]
    write_sheet(str(OUT / 'A08-Android-Light.svg'), frames, columns=2)
    print('a08-light: 4 frames')


if __name__ == '__main__':
    main()
