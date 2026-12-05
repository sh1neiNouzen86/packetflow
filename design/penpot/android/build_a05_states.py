from pathlib import Path
from androidkit import android, note, system_dialog, write_sheet, W, H

def frame_a():
    c = android('Sessions', '', active='Sessions', theme='light')
    c.panel(20, 160, 372, 200, 'No sessions yet')
    c.text(40, 230, 'Capture live traffic or import', 14, c.c['muted'])
    c.text(40, 254, 'a capture file to begin.', 14, c.c['muted'])
    c.text(40, 282, 'Capture uses the system VPN consent.', 13, c.c['muted'])
    c.button(20, 400, 372, 'Start capture', primary=True)
    c.button(20, 460, 372, 'Import file')
    note(c, 530, 'Only one VPN can be active at a time.')
    return c

def frame_b():
    c = android('Live capture', '', active='Capture', theme='dark')
    c.rect(20, 150, 372, 76, c.c['surface'], 12, c.c['warn'])
    c.text(40, 182, 'Recorder falling behind', 16, c.c['warn'], 600)
    c.text(40, 206, 'Forwarding stays responsive.', 14, c.c['muted'])
    c.panel(20, 246, 372, 180, 'Live session')
    c.text(40, 310, '192.0.2.10 -> 203.0.113.8', 13, mono=True)
    c.text(40, 334, '198.51.100.4 -> 192.0.2.20', 13, mono=True)
    c.pill(40, 360, 'TCP', kind='blue')
    c.pill(110, 360, 'Reported by Android', kind='muted')
    c.text(20, 470, 'Recorder queue', 14, weight=600)
    c.text(340, 470, '87%', 14, c.c['warn'], 600)
    c.rect(20, 486, 372, 12, c.c['raised'], 7)
    c.rect(20, 486, 324, 12, c.c['warn'], 7)
    c.text(20, 530, 'Dropped from recording: 1,284 packets', 14, c.c['warn'])
    c.text(20, 560, 'Forwarding: good', 14, c.c['good'], 600)
    return c

def frame_c():
    c = android('Sessions', '', active='Sessions', theme='dark')
    c.rect(20, 160, 372, 210, c.c['surface'], 12, c.c['warn'])
    c.text(40, 196, 'Storage low', 16, c.c['warn'], 600)
    c.text(40, 232, '180 MB left', 20, weight=700)
    c.text(40, 260, 'Recording will stop at 100 MB.', 14, c.c['muted'])
    c.text(40, 284, 'Forwarding continues.', 14, c.c['good'])
    c.button(20, 400, 372, 'Free space', primary=True)
    c.button(20, 460, 372, 'Change limit')
    note(c, 530, 'Free space or raise the limit to keep recording.')
    return c

def frame_d():
    c = android('Sessions', '', active='Sessions', theme='dark')
    c.rect(20, 160, 372, 210, c.c['surface'], 12, c.c['bad'])
    c.text(40, 196, 'Storage full', 16, c.c['bad'], 600)
    c.text(40, 232, 'Recording stopped', 20, weight=700)
    c.text(40, 260, 'VPN forwarding still on.', 14, c.c['muted'])
    c.text(40, 284, 'Free space to resume recording.', 14, c.c['muted'])
    c.button(20, 400, 372, 'Stop VPN', danger=True)
    c.button(20, 460, 372, 'Keep forwarding')
    note(c, 530, 'Forwarding continues until you stop the VPN.')
    return c

def main():
    frames = [
        ('A05-A Empty (light)', frame_a()),
        ('A05-B Recorder falling behind', frame_b()),
        ('A05-C Storage low', frame_c()),
        ('A05-D Storage full', frame_d()),
    ]
    out = Path(__file__).resolve().parent / 'A05-Android-States.svg'
    write_sheet(out, frames, columns=2)
    print('Wrote A05-Android-States.svg with 4 frames')

if __name__ == '__main__':
    main()
