

import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from renderkit import Canvas, write_sheet
OUT = Path(__file__).resolve().parent


def phone(title, subtitle, active, theme='dark'):
    c = Canvas(390, 844, title, theme)
    c.phone(title, subtitle, active)
    return c


def stat(c, x, y, value, label, color=None):
    c.text(x, y, value, 20, color or c.c['text'], 700)
    c.text(x, y + 22, label, 12, c.c['muted'])
    return c


def note(c, y, s):
    c.text(24, y, s, 13, c.c['muted'])
    return c


def bar(c, x, y, w, pct, color=None):
    c.rect(x, y, w, 10, c.c['raised'], 5)
    c.rect(x, y, max(8, int(w * pct / 100)), 10, color or c.c['accent'], 5)
    return c


def session_card(c, y, title, sub, tag):
    c.panel(24, y, 342, 78)
    c.text(44, y + 30, title, 16, weight=600)
    c.text(44, y + 54, sub, 13, c.c['muted'])
    c.pill(268, y + 16, tag)
    return c


def frame_a():
    c = phone('Sessions', 'On-device captures', 'Sessions')
    c.pill(24, 156, 'All')
    c.pill(96, 156, 'Saved', 'muted')
    c.pill(180, 156, 'Live', 'good')
    c.panel(24, 194, 342, 110, 'This week')
    stat(c, 44, 258, '3', 'sessions')
    stat(c, 140, 258, '1,284', 'packets')
    stat(c, 250, 258, '4.2 MB', 'largest')
    session_card(c, 320, 'Morning commute', '09:12, 1,284 packets, 4.2 MB', 'Wi-Fi')
    session_card(c, 410, 'Maps check', '08:40, 312 packets, 980 KB', 'Labelled')
    session_card(c, 500, 'Evening test', 'Yesterday, 640 packets, 2.1 MB', 'Wi-Fi')
    c.button(24, 596, 342, 'Start capture', primary=True)
    note(c, 672, 'Captures stay on this device.')
    return c


def frame_b():
    c = phone('Investigation', 'Scope before you start', 'Capture')
    c.panel(24, 156, 342, 118, 'Device-wide scope')
    c.text(44, 214, 'Device-wide available IP traffic.', 14)
    c.text(44, 238, 'Only tunnel traffic is visible.', 14, c.c['warn'])
    c.text(44, 262, 'TCP/UDP IPv4/IPv6 forwarded; other IP kept.', 13, c.c['muted'])
    c.panel(24, 286, 342, 124, 'App label (yours)')
    c.text(44, 344, 'Label: Maps', 15, weight=600)
    c.text(44, 368, 'Typed by you, not device proof.', 14, c.c['muted'])
    c.pill(44, 378, 'Maps')
    c.panel(24, 422, 342, 140, 'Networks')
    c.text(44, 480, 'Wi-Fi', 15, weight=600)
    c.text(300, 480, 'On', 14, c.c['good'])
    c.text(44, 512, 'Cellular', 15, weight=600)
    c.text(300, 512, 'On', 14, c.c['good'])
    c.text(44, 544, 'VPN', 15, weight=600)
    c.text(300, 544, 'Off', 14, c.c['muted'])
    c.button(24, 586, 342, 'Start capture', primary=True)
    note(c, 662, 'Setup is saved with the session.')
    return c


def frame_c():
    c = phone('Live capture', 'Recording - 04:12 elapsed', 'Capture')
    c.panel(24, 156, 342, 110, 'Now')
    stat(c, 44, 228, '8,412', 'packets')
    stat(c, 150, 228, '3.1 MB', 'bytes')
    stat(c, 250, 228, '12', 'dropped', c.c['warn'])
    c.panel(24, 278, 342, 96, 'Scope')
    c.text(44, 336, 'Wi-Fi + Cellular, utun2', 14)
    c.text(44, 360, 'Raw unknown packets kept: 37', 14, c.c['muted'])
    c.panel(24, 386, 342, 150, 'Recent packets')
    c.text(44, 444, '09:41:02  TCP  443  1,240 B', 13, mono=True)
    c.text(44, 470, '09:41:01  UDP  53  96 B', 13, mono=True)
    c.text(44, 496, '09:41:00  TCP  443  512 B', 13, mono=True)
    c.text(44, 522, 'Gap: 12 packets lost', 13, c.c['warn'])
    c.button(24, 560, 164, 'Pause')
    c.button(202, 560, 164, 'Stop', danger=True)
    note(c, 636, 'Losses are counted, never hidden.')
    return c


def frame_d():
    c = phone('Session saved', 'Stored on this device', 'Sessions')
    c.panel(24, 156, 342, 140, 'Morning commute')
    c.text(44, 214, 'Duration  12:04', 15)
    c.text(44, 238, 'Packets  1,284', 15)
    c.text(44, 262, 'Size  4.2 MB', 15)
    c.text(44, 286, 'Gaps  12 packets lost', 15, c.c['warn'])
    c.panel(24, 308, 342, 96, 'Tags')
    c.pill(44, 340, 'commute')
    c.pill(128, 340, 'wifi')
    c.pill(202, 340, 'test')
    c.text(44, 384, 'Started 09:12, stopped 09:24', 13, c.c['muted'])
    c.button(24, 428, 342, 'View packets', primary=True)
    c.button(24, 484, 342, 'Export session')
    c.button(24, 540, 342, 'Delete session', danger=True)
    note(c, 616, 'Durable on device. Works offline.')
    return c


def packet_row(c, y, line, sub):
    c.text(44, y, line, 13, weight=600, mono=True)
    c.text(44, y + 20, sub, 12, c.c['muted'], mono=True)
    return c


def frame_e():
    c = phone('Packets', '1,284 in this session', 'Sessions')
    c.rect(24, 156, 342, 44, c.c['raised'], 8, c.c['border'])
    c.text(40, 184, 'Search host, port, protocol', 14, c.c['muted'])
    c.pill(24, 214, 'TCP')
    c.pill(96, 214, 'UDP')
    c.pill(168, 214, 'IPv6')
    c.pill(240, 214, 'TLS')
    c.panel(24, 252, 342, 96, 'Filters')
    c.text(44, 310, 'Protocol TCP, Port 443', 14)
    c.text(44, 334, 'App label: Maps (inferred)', 14, c.c['muted'])
    c.panel(24, 360, 342, 276, 'Packet list')
    packet_row(c, 418, '09:41:02  TCP  443  1,240 B', '2001:db8::a1 - 2001:db8::b2')
    packet_row(c, 462, '09:41:01  UDP  53  96 B', '2001:db8::a1 - 2001:db8::53')
    packet_row(c, 506, '09:41:00  TCP  443  512 B', '2001:db8::a1 - 2001:db8::b2')
    packet_row(c, 550, '09:40:58  TCP  80  1,024 B', '2001:db8::a1 - 203.0.113.34')
    packet_row(c, 594, '09:40:55  UDP  123  48 B', '2001:db8::a1 - 2001:db8::123')
    c.button(24, 660, 342, 'Open selected packet', primary=True)
    return c


def frame_f():
    c = phone('Packet detail', '#482 - IPv6 / TCP', 'Sessions')
    c.panel(24, 156, 342, 118, 'Provenance')
    c.text(44, 214, 'Interface: utun2 (virtual)', 14)
    c.text(44, 238, 'Reconstructed from tunnel flow', 14, c.c['muted'])
    c.text(44, 262, 'Attribution is inferred, not proven', 13, c.c['warn'])
    c.panel(24, 286, 342, 150, 'Headers')
    c.text(44, 344, 'Src  2001:db8::a1, port 443', 13, mono=True)
    c.text(44, 368, 'Dst  2001:db8::b2, port 443', 13, mono=True)
    c.text(44, 392, 'Len  1,240 B, TTL 64', 13, mono=True)
    c.text(44, 416, 'Flags  PSH, ACK', 13, mono=True)
    c.panel(24, 448, 342, 96, 'TLS')
    c.text(44, 506, 'TLS 1.3, encrypted', 15, weight=600)
    c.text(44, 530, 'Payload hidden, never decrypted', 14, c.c['muted'])
    c.panel(24, 556, 342, 84)
    c.text(44, 584, 'App: Maps, inferred, not proven', 14, c.c['warn'])
    c.text(44, 606, 'Inferred from endpoint/time evidence', 13, c.c['muted'])
    c.text(44, 628, 'Dst 2001:db8::b2:443 at 09:41:02', 12, mono=True)
    c.button(24, 652, 342, 'Copy summary', primary=True)
    note(c, 724, 'Summary only. No payload export.')
    return c


def frame_g():
    c = phone('Export', 'Wireshark-ready files', 'Sessions')
    c.panel(24, 156, 342, 220, 'Formats')
    c.text(44, 214, 'PCAPNG', 15, weight=600)
    c.text(44, 234, 'Full packet bytes, 4.2 MB', 13, c.c['muted'])
    c.text(44, 258, 'JSON', 15, weight=600)
    c.text(44, 278, 'Packet summaries, 180 KB', 13, c.c['muted'])
    c.text(44, 302, 'CSV', 15, weight=600)
    c.text(44, 322, 'Packet summaries, 96 KB', 13, c.c['muted'])
    c.text(44, 346, 'ZIP bundle', 15, weight=600)
    c.text(44, 366, 'All formats, 4.4 MB', 13, c.c['muted'])
    c.panel(24, 388, 342, 118, 'Send to')
    c.text(44, 446, 'Files, On My iPhone', 14)
    c.text(44, 470, 'AirDrop, nearby Mac', 14)
    c.text(44, 494, 'Share sheet, any app', 14)
    c.button(24, 530, 342, 'Export bundle', primary=True)
    c.button(24, 598, 342, 'Export PCAPNG only')
    note(c, 674, 'Original bytes and gaps preserved.')
    return c


def frame_h():
    c = phone('Pair Host', 'Optional, phone works alone', 'Host')
    c.panel(24, 156, 342, 248, 'Scan Host QR')
    c.rect(125, 204, 140, 140, '#FFFFFF', 12)
    c.rect(135, 214, 30, 30, '#17212E')
    c.rect(205, 214, 30, 30, '#17212E')
    c.rect(135, 284, 30, 30, '#17212E')
    c.rect(175, 254, 20, 20, '#17212E')
    c.rect(205, 284, 30, 30, '#17212E')
    c.text(44, 372, 'Sample SHA-256 9f:3a:41:7c:..:71', 12, mono=True)
    c.text(44, 396, 'Sample QR. Scan with this phone.', 13, c.c['muted'])
    c.panel(24, 416, 342, 96, 'One-time secret')
    c.text(44, 474, 'Code  482 913', 20, weight=700)
    c.text(44, 498, 'Expires in 05:00', 13, c.c['muted'])
    c.panel(24, 524, 342, 84)
    c.text(44, 552, 'Allow Host to control capture', 14, weight=600)
    c.text(44, 576, 'Off. No control until you allow it.', 13, c.c['muted'])
    c.button(24, 632, 342, 'Pair', primary=True)
    note(c, 708, 'Phone works without Host.')
    return c


def frame_i():
    c = phone('No sessions yet', 'Import or start a capture', 'Sessions', 'light')
    c.panel(24, 156, 342, 140, 'Start here')
    c.text(44, 214, 'No captures stored on device.', 14)
    c.text(44, 238, 'Import a file or start a capture.', 14, c.c['muted'])
    c.text(44, 262, 'Sample data only in mockups.', 13, c.c['muted'])
    c.panel(24, 308, 342, 132, 'Import')
    c.text(44, 366, 'PCAP, .pcap files', 14)
    c.text(44, 390, 'PCAPNG, .pcapng files', 14)
    c.text(44, 414, 'ZIP bundle, PacketFlow export', 14)
    c.button(24, 464, 342, 'Start capture', primary=True)
    c.button(24, 532, 342, 'Import file')
    note(c, 608, 'Files stay on this device.')
    return c


def frame_j():
    c = phone('Enable capture', 'System permission needed', 'Capture')
    c.pill(24, 156, 'Not enabled', 'warn')
    c.panel(24, 196, 342, 220, 'Setup steps')
    c.text(44, 254, '1  Request VPN permission', 15, weight=600)
    c.text(44, 278, 'In-app; iOS approves it', 13, c.c['muted'])
    c.text(44, 318, '2  Allow PacketFlow tunnel', 15, weight=600)
    c.text(44, 342, 'System approval prompt', 13, c.c['muted'])
    c.text(44, 382, '3  Existing VPN conflicts', 15, weight=600)
    c.text(44, 406, 'Pause it before you start', 13, c.c['muted'])
    c.panel(24, 428, 342, 96, 'What this allows')
    c.text(44, 486, 'Captures stay local unless shared.', 14)
    c.text(44, 510, 'Internet traffic forwards normally.', 14, c.c['muted'])
    c.button(24, 548, 342, 'Request VPN permission', primary=True)
    note(c, 624, 'You can revoke it any time.')
    return c


def frame_k():
    c = phone('Recorder status', 'Forwarding stays responsive', 'Capture')
    c.panel(24, 156, 342, 118, 'Recorder backlog')
    c.text(44, 214, 'Queue  1,240 / 2,048', 16, weight=600)
    c.rect(44, 232, 302, 10, c.c['raised'], 5)
    c.rect(44, 232, 184, 10, c.c['accent'], 5)
    c.text(44, 262, '61% full', 13, c.c['muted'])
    c.panel(24, 286, 342, 96, 'Gap')
    c.text(44, 344, 'Gap: 38 packets lost', 15, c.c['warn'])
    c.text(44, 368, 'Dropped copies are counted.', 13, c.c['muted'])
    c.panel(24, 394, 342, 118, 'Priority')
    c.text(44, 452, 'Forwarding first', 14, weight=600)
    c.text(44, 476, 'Bounded queue: 2,048 max', 14, c.c['muted'])
    c.text(44, 500, 'Forwarding continues, never waits', 14, c.c['muted'])
    c.button(24, 536, 342, 'Resume recording', primary=True)
    note(c, 612, 'Counters keep counting during gaps.')
    return c


def frame_l():
    c = phone('Connection', 'Offline source stays durable', 'Host')
    c.panel(24, 156, 342, 118, 'Host link')
    c.text(44, 214, 'Host disconnected', 15, c.c['warn'], 600)
    c.text(44, 238, 'Reconnecting, retry 2 of 5', 14)
    c.text(44, 262, 'Last seen 09:41', 13, c.c['muted'])
    c.panel(24, 286, 342, 118, 'Unsupported forwarding')
    c.text(44, 344, 'Protocol 47 kept, not forwarded', 14)
    c.text(44, 368, 'Unknown IP traffic is retained', 14, c.c['muted'])
    c.panel(24, 416, 342, 96, 'Offline source')
    c.text(44, 474, 'Saved on device, 12 MB', 15, weight=600)
    c.text(44, 498, 'Durable until you export or delete', 13, c.c['muted'])
    c.button(24, 536, 342, 'Retry now', primary=True)
    c.button(24, 604, 342, 'Work offline')
    note(c, 680, 'Capture continues without Host.')
    return c


def frame_m():
    c = phone('Settings', 'Storage and recording limits', 'Sessions')
    c.panel(24, 156, 342, 118, 'Storage')
    c.text(44, 214, 'Used  148 MB of 500 MB', 16, weight=600)
    bar(c, 44, 232, 302, 30)
    c.text(44, 262, '30% used, 12 sessions stored', 13, c.c['muted'])
    c.panel(24, 286, 342, 140, 'Recording limits')
    c.text(44, 344, 'Max session  100 MB', 15)
    c.text(44, 372, 'Max duration  30 minutes', 15)
    c.text(44, 400, 'Auto-stop at limit  On', 15)
    c.panel(24, 438, 342, 96, 'Retention')
    c.text(44, 496, 'Keep until I delete', 15, weight=600)
    c.text(44, 520, 'Automatic deletion  Off', 13, c.c['muted'])
    c.button(24, 558, 342, 'Save settings', primary=True)
    note(c, 634, 'Limits apply before capture starts.')
    return c


def frame_n():
    c = phone('Paired device', 'MacBook Pro, paired 09:12', 'Host')
    c.panel(24, 156, 342, 118, 'Device')
    c.text(44, 214, 'MacBook Pro, macOS', 15, weight=600)
    c.text(44, 238, 'Last seen 09:41, local only', 14, c.c['muted'])
    c.text(44, 262, '192.0.2.10, sample address', 13, c.c['muted'], mono=True)
    c.panel(24, 286, 342, 124, 'Permissions')
    c.text(44, 344, 'View packets  On', 15)
    c.text(44, 372, 'Control capture  Off', 15)
    c.text(44, 396, 'No control until you allow it.', 13, c.c['muted'])
    c.panel(24, 422, 342, 96, 'Revoke and unpair')
    c.text(44, 480, 'Control is off already.', 14)
    c.text(44, 504, 'Unpair removes this device.', 13, c.c['muted'])
    c.button(24, 542, 342, 'Revoke control')
    c.button(24, 610, 342, 'Unpair device', danger=True)
    note(c, 686, 'Phone works without Host.')
    return c


def frame_o():
    c = phone('Export ready', 'Morning commute, 4.2 MB', 'Sessions')
    c.panel(24, 156, 342, 118, 'Progress')
    c.text(44, 214, 'PCAPNG  100% ready', 16, weight=600)
    bar(c, 44, 232, 302, 100)
    c.text(44, 262, '4.2 MB of 4.2 MB written', 13, c.c['muted'])
    c.panel(24, 286, 342, 96, 'Share failed')
    c.text(44, 344, 'File ready, not sent.', 14, c.c['warn'])
    c.text(44, 368, 'Try again or save on device.', 13, c.c['muted'])
    c.panel(24, 394, 342, 96, 'Original intact')
    c.text(44, 452, 'Session unchanged, 1,284 packets', 14, weight=600)
    c.text(44, 476, 'Gaps preserved, nothing rewritten', 13, c.c['muted'])
    c.button(24, 514, 342, 'Retry share', primary=True)
    c.button(24, 582, 342, 'Save to Files')
    note(c, 658, 'Retry shares the same file.')
    return c


def frame_p():
    c = phone('Storage full', 'Recording stopped, forwarding on', 'Capture')
    c.panel(24, 156, 342, 118, 'Storage full')
    c.text(44, 214, 'Used  500 MB of 500 MB', 16, c.c['warn'], 600)
    bar(c, 44, 232, 302, 100, c.c['warn'])
    c.text(44, 262, 'Recording stopped 09:41', 13, c.c['muted'])
    c.panel(24, 286, 342, 96, 'Forwarding')
    c.text(44, 344, 'Forwarding active', 15, weight=600)
    c.text(44, 368, 'Gap: 86 packets not recorded', 14, c.c['warn'])
    c.panel(24, 394, 342, 118, 'Free space safely')
    c.text(44, 452, 'Export oldest first', 14, weight=600)
    c.text(44, 476, 'Then delete it to free 4.2 MB', 14, c.c['muted'])
    c.text(44, 500, 'Forwarding is not affected', 13, c.c['muted'])
    c.button(24, 536, 342, 'Export oldest session', primary=True)
    c.button(24, 604, 342, 'Delete oldest session', danger=True)
    note(c, 680, 'Delete only after export.')
    return c


def main():
    capture = [('A Sessions home', frame_a()), ('B Investigation setup', frame_b()), ('C Live capture', frame_c()), ('D Stopped saved session', frame_d())]
    inspect = [('E Packet list and filters', frame_e()), ('F Packet detail', frame_f()), ('G Export', frame_g()), ('H Pair Host', frame_h())]
    states = [('I Empty and import', frame_i()), ('J Network Extension setup', frame_j()), ('K Recorder backlog and gap', frame_k()), ('L Reconnection and offline', frame_l())]
    settings = [('M Settings and limits', frame_m()), ('N Paired device detail', frame_n()), ('O Export progress and retry', frame_o()), ('P Storage full and recovery', frame_p())]
    write_sheet(str(OUT / '03-Feed-Capture.svg'), capture, columns=2)
    write_sheet(str(OUT / '04-Feed-Inspect-Export.svg'), inspect, columns=2)
    write_sheet(str(OUT / '05-Feed-States.svg'), states, columns=2)
    write_sheet(str(OUT / '08-Feed-Settings-Recovery.svg'), settings, columns=2)
    print('feed: 16 frames, 4 sheets')


if __name__ == '__main__':
    main()
