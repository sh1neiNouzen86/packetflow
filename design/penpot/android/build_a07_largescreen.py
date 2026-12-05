'''A07 large-screen Android concepts for PacketFlow.
Tablet and foldable layouts, 840 by 900 frames.
Synthetic sample data only.
'''
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from renderkit import Canvas, write_sheet
W, H = 840, 900
RAIL_W = 80
NAV = ['Capture', 'Sessions', 'Host']
def status_and_rail(c, active):
    c.text(20, 25, '9:41', 14, weight=600)
    c.text(W - 132, 25, 'VPN  5G  100%', 12, c.c['muted'])
    c.line(0, 36, W, 36)
    c.rect(0, 36, RAIL_W, H - 36, c.c['surface'])
    c.line(RAIL_W, 36, RAIL_W, H)
    for i, label in enumerate(NAV):
        y = 110 + i * 84
        on = label == active
        if on:
            c.rect(8, y - 26, 64, 56, c.c['raised'], 7)
        c.circle(40, y - 6, 5, c.c['accent'] if on else c.c['muted'])
        c.text(40 - len(label) * 3, y + 18, label, 12, c.c['accent'] if on else c.c['muted'], 600 if on else 400)
    return c
def base(title, subtitle, active):
    c = Canvas(W, H, title, 'dark')
    c.rect(0, 0, W, H, c.c['bg'], 12, c.c['border'])
    status_and_rail(c, active)
    c.text(100, 70, 'PacketFlow Feed', 13, c.c['muted'], 600)
    c.text(100, 104, title, 27, weight=700)
    if subtitle:
        c.text(100, 128, subtitle, 13, c.c['muted'])
    return c
def packet_line(c, x, y, line):
    c.text(x, y, line, 11, c.c['muted'], mono=True)
    return c
def session_card(c, x, y, name, meta, app, kind):
    c.rect(x, y, 268, 140, c.c['raised'], 12, c.c['border'])
    c.text(x + 16, y + 28, name, 15, weight=600)
    c.text(x + 16, y + 52, meta, 12, c.c['muted'])
    c.pill(x + 16, y + 72, app, kind)
    c.text(x + 16, y + 118, 'Tap to open packets', 12, c.c['muted'])
    return c
def frame_a():
    c = base('Sessions', 'Tablet - sessions on the left, packets on the right', 'Sessions')
    c.panel(100, 150, 300, 560, 'Sessions')
    session_card(c, 116, 200, 'example.com', '10:41  -  128 packets', 'Reported by Android', 'blue')
    session_card(c, 116, 356, 'example.net', '10:38  -  64 packets', 'Labelled by you', 'accent')
    session_card(c, 116, 512, '203.0.113.7', '10:35  -  41 packets', 'Unknown app', 'muted')
    c.panel(420, 150, 400, 560, 'Packets')
    packet_line(c, 436, 200, '10:41:02 TCP 192.0.2.14:443 1240 B')
    packet_line(c, 436, 234, '10:41:03 TCP 203.0.113.7:51234 512 B')
    packet_line(c, 436, 268, '10:41:04 UDP 198.51.100.23:53 96 B')
    packet_line(c, 436, 302, '10:41:05 TCP 192.0.2.31:443 840 B')
    packet_line(c, 436, 336, '10:41:06 UDP 203.0.113.44:123 48 B')
    packet_line(c, 436, 370, '10:41:07 TCP 2001:db8::1:443 1024 B')
    packet_line(c, 436, 404, '10:41:08 TCP 192.0.2.14:443 640 B')
    packet_line(c, 436, 438, '10:41:09 UDP 198.51.100.9:53 112 B')
    c.rect(436, 500, 368, 56, c.c['raised'], 8, c.c['warn'])
    c.text(452, 524, 'Gap: 2 packets not recorded', 13, c.c['warn'], 600)
    c.text(452, 544, 'Forwarding stayed responsive', 12, c.c['muted'])
    c.text(436, 592, 'Scope: this session only', 12, c.c['muted'])
    c.text(436, 612, 'Synthetic sample data', 12, c.c['muted'])
    c.button(436, 640, 180, 'Open session', primary=True)
    return c
def frame_b():
    c = base('Packet detail', 'Foldable unfolded - detail on the left, payload on the right', 'Sessions')
    c.panel(100, 150, 380, 560, 'Packet detail')
    rows = [('Source', '192.0.2.14:443'), ('Destination', '203.0.113.7:51234'), ('Protocol', 'TCP'), ('Size', '1,240 B'), ('Time', '10:41:02'), ('Host', 'example.com')]
    for i, row in enumerate(rows):
        y = 210 + i * 56
        c.text(120, y, row[0], 12, c.c['muted'])
        c.text(120, y + 22, row[1], 14, mono=True)
    c.pill(120, 552, 'Reported by Android', 'blue')
    c.text(120, 610, 'User label: Work laptop', 12, c.c['muted'])
    c.text(120, 634, 'Unknown stays Unknown app', 12, c.c['muted'])
    c.panel(500, 150, 320, 560, 'Payload')
    c.text(520, 200, 'TLS payload', 15, weight=600)
    c.text(520, 226, 'Shown as encrypted,', 13, c.c['muted'])
    c.text(520, 246, 'never decrypted.', 13, c.c['muted'])
    c.rect(520, 270, 288, 120, c.c['raised'], 8, c.c['border'])
    c.text(536, 300, 'TLS 1.3  encrypted', 12, mono=True)
    c.text(536, 326, '1,240 bytes', 12, mono=True)
    c.text(536, 352, 'No plaintext shown', 12, c.c['muted'])
    c.text(520, 430, 'TCP over IPv4 forwarded', 13, c.c['muted'])
    c.text(520, 454, 'Other IP kept in capture', 13, c.c['muted'])
    c.button(520, 620, 180, 'Export packet')
    return c
def frame_c():
    c = base('Live capture', 'Tablet - live capture with counted gaps', 'Capture')
    c.panel(100, 150, 720, 300, 'Live capture')
    c.circle(128, 200, 5, c.c['good'])
    c.text(144, 206, 'Capturing', 16, weight=600)
    c.pill(260, 188, 'VPN active', 'good')
    c.text(120, 270, '1,284', 20, weight=700)
    c.text(120, 294, 'Packets forwarded', 12, c.c['muted'])
    c.text(360, 270, '1,282', 20, weight=700)
    c.text(360, 294, 'Packets recorded', 12, c.c['muted'])
    c.text(600, 270, '2', 20, weight=700)
    c.text(600, 294, 'Not recorded (gaps)', 12, c.c['muted'])
    c.text(120, 340, 'Recording may fall behind. Gaps are counted and shown.', 13, c.c['muted'])
    c.text(120, 364, 'Forwarding stays responsive.', 13, c.c['muted'])
    c.text(120, 388, 'Capture uses VpnService. Accept the system VPN consent to start.', 13, c.c['muted'])
    c.text(120, 412, 'Only one VPN active at a time.', 13, c.c['muted'])
    c.panel(100, 470, 720, 240, 'Recent packets')
    packet_line(c, 120, 520, '10:41:02 TCP 192.0.2.14:443 1240 B')
    packet_line(c, 120, 554, '10:41:03 TCP 203.0.113.7:51234 512 B')
    packet_line(c, 120, 588, '10:41:04 UDP 198.51.100.23:53 96 B')
    packet_line(c, 120, 622, '10:41:05 TCP 192.0.2.31:443 840 B')
    c.button(100, 740, 140, 'Stop', danger=True)
    c.button(256, 740, 140, 'Pause')
    c.text(100, 820, 'Android 13+ needs POST_NOTIFICATIONS for the foreground-service notification.', 12, c.c['muted'])
    return c
def frame_d():
    c = base('Export', 'Tablet - export with the system Save to picker', 'Sessions')
    c.panel(100, 150, 380, 420, 'Export session')
    c.text(120, 210, 'Format', 12, c.c['muted'])
    c.pill(120, 226, 'PCAPNG', 'accent')
    c.pill(220, 226, 'PCAP', 'blue')
    c.text(120, 290, 'Include packet payloads (encrypted)', 13)
    c.text(120, 318, 'Include session notes', 13)
    c.text(120, 346, 'Include gap report', 13)
    c.text(120, 390, 'TLS payloads stay encrypted.', 13, c.c['muted'])
    c.panel(500, 150, 320, 420, 'Destination')
    c.text(520, 210, 'System Save to picker', 15, weight=600)
    c.text(520, 236, 'Storage Access Framework', 13, c.c['muted'])
    c.text(520, 262, 'Choose a folder. No file is', 13, c.c['muted'])
    c.text(520, 282, 'written without your choice.', 13, c.c['muted'])
    c.text(520, 330, 'Or share with the share sheet.', 13, c.c['muted'])
    c.panel(100, 590, 720, 120, 'Export progress')
    c.text(120, 652, 'Preparing export', 14, weight=600)
    c.text(700, 652, '75%', 14, weight=600)
    c.rect(120, 672, 680, 12, c.c['raised'], 5)
    c.rect(120, 672, 510, 12, c.c['accent'], 5)
    c.text(120, 712, '3.1 MB of 4.2 MB', 12, c.c['muted'])
    c.button(100, 740, 160, 'Export', primary=True)
    c.button(276, 740, 160, 'Share')
    c.text(100, 820, 'Export is a design concept. No file is written until you choose a location.', 12, c.c['muted'])
    return c
def main():
    frames = [('A07-A Tablet sessions + packets', frame_a()), ('A07-B Foldable unfolded packet detail', frame_b()), ('A07-C Tablet live capture', frame_c()), ('A07-D Tablet export', frame_d())]
    write_sheet(str(Path(__file__).resolve().parent / 'A07-Android-Large-Screen.svg'), frames, columns=2)
    print('A07-Android-Large-Screen.svg: 4 frames')
if __name__ == '__main__':
    main()
