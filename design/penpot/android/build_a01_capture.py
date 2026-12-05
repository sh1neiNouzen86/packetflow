'''
Android A01 capture concepts, dark, 4 frames.
Synthetic sample data only. Design concepts, not implemented features.
'''
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from androidkit import android, note, system_dialog, write_sheet, W, H
OUT = Path(__file__).resolve().parent
def stat(c, x, y, value, label, color=None):
    c.text(x, y, value, 20, color or c.c['text'], 700)
    c.text(x, y + 22, label, 12, c.c['muted'])
    return c
def session_card(c, y, title, sub, tag):
    c.panel(20, y, 372, 78)
    c.text(40, y + 30, title, 16, weight=600)
    c.text(40, y + 54, sub, 13, c.c['muted'])
    c.pill(296, y + 16, tag)
    return c
def frame_a():
    c = android('Sessions', 'On-device captures', 'Sessions')
    c.pill(20, 148, 'All')
    c.pill(96, 148, 'Saved', 'muted')
    c.pill(180, 148, 'Live', 'good')
    c.panel(20, 186, 372, 110, 'This week')
    stat(c, 40, 250, '3', 'sessions')
    stat(c, 136, 250, '1,284', 'packets')
    stat(c, 246, 250, '4.2 MB', 'largest')
    session_card(c, 312, 'Morning commute', '09:12, 1,284 packets, 4.2 MB', 'Wi-Fi')
    session_card(c, 402, 'Maps check', '08:40, 312 packets, 980 KB', 'Labelled')
    session_card(c, 492, 'Evening test', 'Yesterday, 640 packets, 2.1 MB', 'Wi-Fi')
    c.button(20, 588, 372, 'Start capture', primary=True)
    note(c, 664, 'Captures stay on this device.')
    return c
def frame_b():
    c = android('Capture setup', 'Scope before you start', 'Capture', back=True)
    c.panel(20, 140, 372, 140, 'Device-wide scope')
    c.text(40, 198, 'Device-wide traffic through the', 14)
    c.text(40, 222, 'PacketFlow VPN.', 14)
    c.text(40, 246, 'Only VPN traffic is visible.', 14, c.c['warn'])
    c.text(40, 268, 'TCP/UDP IPv4/IPv6 forwarded.', 13, c.c['muted'])
    c.panel(20, 292, 372, 124, 'Your label (optional)')
    c.text(40, 350, 'Label: Maps', 15, weight=600)
    c.text(40, 374, 'Typed by you, not device proof.', 14, c.c['muted'])
    c.pill(40, 384, 'Maps')
    c.panel(20, 428, 372, 140, 'Networks')
    c.text(40, 486, 'Wi-Fi', 15, weight=600)
    c.text(344, 486, 'On', 14, c.c['good'])
    c.text(40, 518, 'Mobile data', 15, weight=600)
    c.text(344, 518, 'On', 14, c.c['good'])
    c.text(40, 550, 'Only one VPN active at a time.', 13, c.c['muted'])
    c.button(20, 592, 372, 'Start capture', primary=True)
    note(c, 672, 'System VPN consent is requested next.')
    return c
def frame_c():
    c = android('Live capture', 'Recording - 04:12 elapsed', 'Capture', back=True)
    c.panel(20, 140, 372, 64)
    c.text(40, 168, 'PacketFlow is capturing', 15, weight=600)
    c.text(40, 190, 'Notification shown while recording.', 13, c.c['muted'])
    c.panel(20, 216, 372, 110, 'Now')
    stat(c, 40, 280, '1,284', 'packets')
    stat(c, 146, 280, '4.2 MB', 'bytes')
    stat(c, 252, 280, '12', 'gaps', c.c['warn'])
    c.panel(20, 338, 372, 96, 'Forwarding')
    c.text(40, 396, 'Forwarding active', 15, weight=600)
    c.text(40, 420, 'TCP/UDP IPv4/IPv6 forwarded.', 13, c.c['muted'])
    c.panel(20, 446, 372, 96, 'Recorder')
    c.text(40, 504, 'Recorder running', 15, weight=600)
    c.text(40, 528, 'Gaps counted, forwarding stays on.', 13, c.c['muted'])
    c.button(20, 566, 372, 'Stop capture', danger=True)
    note(c, 646, 'Stopping saves the session on device.')
    note(c, 672, 'Android 13+ asks for notification permission.')
    return c
def frame_d():
    c = android('Session saved', 'Saved on this device', 'Sessions', back=True)
    c.panel(20, 140, 372, 148, 'Morning commute')
    c.text(40, 198, '09:12, 1,284 packets, 4.2 MB', 14)
    c.text(40, 222, 'Wi-Fi, 04:12 elapsed', 14, c.c['muted'])
    c.text(40, 246, '12 gaps counted', 14, c.c['warn'])
    c.text(40, 268, 'example.com, 192.0.2.10', 13, c.c['muted'], mono=True)
    c.panel(20, 300, 372, 124, 'Attribution')
    c.text(40, 358, 'Maps - Labelled by you', 15, weight=600)
    c.text(40, 382, 'Android reported: Unknown app', 14, c.c['muted'])
    c.text(40, 406, 'Reported, never proven.', 13, c.c['muted'])
    c.button(20, 448, 372, 'Open', primary=True)
    c.button(20, 508, 372, 'Export')
    note(c, 584, 'Export uses the system Save to picker.')
    note(c, 610, 'TLS payloads stay encrypted, never decrypted.')
    return c
def main():
    frames = [('A01-A Sessions home', frame_a()), ('A01-B Capture setup', frame_b()), ('A01-C Live capture', frame_c()), ('A01-D Session saved', frame_d())]
    write_sheet(str(OUT / 'A01-Android-Capture.svg'), frames, columns=2)
    print('a01: 4 frames, 1 sheet')
if __name__ == '__main__':
    main()
