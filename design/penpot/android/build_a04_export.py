from pathlib import Path
from androidkit import android, note, system_dialog, write_sheet, W, H

FILE_NAME = 'packetflow-2026-12-05.pcapng'
SHA_SHORT = '9f2c41ab...e7d3a9'

def frame_a():
    c = android('Export options', 'Session 4.2 MB, 1284 packets', back=True)
    c.text(20, 156, 'FORMAT', 12, c.c['muted'], 600)
    c.panel(20, 168, 372, 118)
    c.circle(44, 200, 7, c.c['accent'])
    c.text(64, 205, 'PCAPNG', 16, weight=600)
    c.pill(260, 188, 'Default')
    c.text(64, 228, 'Full packet data with comments', 13, c.c['muted'])
    c.line(40, 244, 372, 244)
    c.circle(44, 266, 7, c.c['muted'])
    c.text(64, 271, 'PCAP', 16, weight=600)
    c.text(200, 271, 'Classic format', 13, c.c['muted'])
    c.text(20, 322, 'FILE', 12, c.c['muted'], 600)
    c.panel(20, 334, 372, 148)
    c.text(40, 366, 'File name', 13, c.c['muted'])
    c.text(40, 390, FILE_NAME, 14, mono=True)
    c.line(40, 404, 372, 404)
    c.text(40, 432, 'Estimated size', 13, c.c['muted'])
    c.text(40, 456, '4.2 MB', 16, weight=600)
    c.text(240, 456, '1284 packets', 14, c.c['muted'])
    c.text(20, 518, 'OPTIONS', 12, c.c['muted'], 600)
    c.panel(20, 530, 372, 96)
    c.text(40, 566, 'Include gaps as comments', 15, weight=600)
    c.text(40, 590, 'Gaps are counted, not hidden', 13, c.c['muted'])
    c.rect(312, 544, 60, 28, c.c['accent'], 15)
    c.circle(356, 558, 10, c.c['bg'])
    note(c, 654, 'Original capture timestamps kept.')
    c.button(20, 700, 372, 'Export', primary=True)
    return c

def frame_b():
    c = android('Save to', nav=False)
    c.items = [i for i in c.items if 'PacketFlow Feed' not in i]
    c.text(20, 156, 'CHOOSE A LOCATION', 12, c.c['muted'], 600)
    c.panel(20, 168, 372, 360)
    c.text(40, 206, 'Downloads', 16, weight=600)
    c.text(40, 230, 'On this device', 13, c.c['muted'])
    c.text(340, 214, '>', 16, c.c['muted'])
    c.line(40, 248, 372, 248)
    c.text(40, 286, 'Cloud folder', 16, weight=600)
    c.text(40, 310, 'Drive-like storage', 13, c.c['muted'])
    c.text(340, 294, '>', 16, c.c['muted'])
    c.line(40, 328, 372, 328)
    c.text(40, 366, 'Recent', 16, weight=600)
    c.text(40, 390, 'Downloads - This week', 13, c.c['muted'])
    c.line(40, 408, 372, 408)
    c.text(40, 440, FILE_NAME, 14, mono=True)
    c.button(40, 470, 332, 'Save', primary=True)
    note(c, 560, 'System picker - file is saved only after you choose.')
    note(c, 586, 'Export uses Storage Access Framework.')
    return c

def frame_c():
    c = android('Exporting', FILE_NAME, back=True)
    c.text(20, 156, 'PROGRESS', 12, c.c['muted'], 600)
    c.panel(20, 168, 372, 220)
    c.text(40, 210, '62%', 20, weight=700)
    c.text(280, 210, '2.6 of 4.2 MB', 13, c.c['muted'])
    c.rect(40, 232, 332, 12, c.c['raised'], 7)
    c.rect(40, 232, 206, 12, c.c['accent'], 7)
    c.text(40, 272, 'Bytes written', 13, c.c['muted'])
    c.text(40, 296, '2726298 bytes', 14, mono=True)
    c.text(40, 330, 'Packets written', 13, c.c['muted'])
    c.text(40, 354, '796 of 1284 packets', 14, mono=True)
    note(c, 424, 'Gaps are counted and shown in the file.')
    note(c, 450, 'Forwarding stays responsive while export runs.')
    c.button(20, 700, 372, 'Cancel')
    return c

def frame_d():
    c = android('Export finished', FILE_NAME, back=True)
    c.panel(20, 168, 372, 120)
    c.circle(52, 204, 16, c.c['good'])
    c.text(44, 211, 'OK', 12, c.c['bg'], 700)
    c.text(84, 204, 'Export complete', 16, weight=600)
    c.text(84, 228, '4.2 MB, 1284 packets', 13, c.c['muted'])
    c.text(84, 252, '3 gaps noted as comments', 13, c.c['muted'])
    c.text(20, 324, 'FILE', 12, c.c['muted'], 600)
    c.panel(20, 336, 372, 148)
    c.text(40, 372, 'File name', 13, c.c['muted'])
    c.text(40, 396, FILE_NAME, 14, mono=True)
    c.line(40, 410, 372, 410)
    c.text(40, 438, 'SHA-256', 13, c.c['muted'])
    c.text(40, 462, SHA_SHORT, 14, mono=True)
    note(c, 516, 'Opens in Wireshark and other PCAPNG tools.')
    note(c, 542, 'Saved to Downloads on this device.')
    c.button(20, 700, 180, 'Share', primary=True)
    c.button(212, 700, 180, 'Open folder')
    return c

def main():
    frames = [
        ('A04-A Export options', frame_a()),
        ('A04-B Save to (Android system picker)', frame_b()),
        ('A04-C Exporting', frame_c()),
        ('A04-D Export finished', frame_d()),
    ]
    out = Path(__file__).resolve().parent / 'A04-Android-Export.svg'
    write_sheet(str(out), frames, columns=2)
    print('Wrote A04-Android-Export.svg with 4 frames')

if __name__ == '__main__':
    main()
