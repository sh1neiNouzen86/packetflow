from androidkit import android, note, system_dialog, write_sheet, W, H


def row(c, y, label, value, kind=None):
    c.text(40, y, label, 14)
    vx = 372 - len(value) * 7
    c.text(vx, y, value, 14, c.c[kind] if kind else c.c['muted'])
    return c


def row_mono_right(c, y, label, value, kind=None):
    c.text(40, y, label, 14)
    vx = round(372 - len(value) * 8.4)
    c.text(vx, y, value, 14, c.c[kind] if kind else c.c['muted'], mono=True)
    return c


def divider(c, y):
    c.line(40, y, 372, y)
    return c


def frame_a():
    c = android('Settings', 'Storage, notifications and theme', active='Host')
    c.panel(20, 140, 372, 168, 'Storage')
    row(c, 198, 'Storage limit', '2 GB')
    divider(c, 212)
    row(c, 238, 'Max session size', '500 MB')
    divider(c, 252)
    row(c, 278, 'Keep sessions for', '30 days')
    c.panel(20, 324, 372, 132, 'Notifications')
    row(c, 382, 'Capture notifications', 'On', 'good')
    divider(c, 396)
    row(c, 422, 'Session finished alerts', 'On', 'good')
    c.panel(20, 472, 372, 132, 'Theme')
    row(c, 530, 'Theme', 'System')
    divider(c, 544)
    c.text(40, 570, 'Follows the system theme.', 13, c.c['muted'])
    note(c, 640, 'Captures are stored on this device only.')
    return c


def frame_b():
    c = android('Pair Host', 'Pair with your computer', active='Host', back=True)
    c.panel(20, 140, 372, 220, 'Pairing code')
    c.text(146, 232, '482 913', 28, weight=700, mono=True)
    c.text(40, 282, 'Confirm the same code', 14, c.c['muted'])
    c.text(40, 306, 'on your computer.', 14, c.c['muted'])
    c.text(40, 336, 'Code expires in 10 minutes.', 13, c.c['muted'])
    c.panel(20, 380, 372, 132, 'No host needed')
    c.text(40, 438, 'Your phone captures and stores', 14, c.c['muted'])
    c.text(40, 462, 'sessions on its own. Pairing only', 14, c.c['muted'])
    c.text(40, 486, 'streams them to your computer.', 14, c.c['muted'])
    c.button(20, 580, 372, 'Cancel')
    note(c, 660, 'Pairing uses your local network only.')
    return c


def frame_c():
    c = android('Paired Host', 'Linux laptop', active='Host', back=True)
    c.panel(20, 140, 372, 216, 'Linux laptop')
    c.pill(300, 162, 'Paired', 'good')
    row(c, 218, 'Paired', 'Today, 09:12')
    divider(c, 232)
    row(c, 258, 'Last stream', 'Today, 09:40')
    divider(c, 272)
    row(c, 298, 'Host address', '192.0.2.10')
    c.text(40, 330, 'Streams stay on your local network.', 13, c.c['muted'])
    c.panel(20, 376, 372, 108, 'Streaming')
    c.text(40, 434, 'Last session streamed', 14)
    c.text(40, 458, '12 MB to this host.', 14, c.c['muted'])
    c.button(20, 560, 372, 'Unpair', danger=True)
    note(c, 640, 'Unpairing stops streaming. Captures stay here.')
    return c


def frame_d():
    c = android('Recover session', 'Interrupted capture', active='Sessions', back=True)
    c.panel(20, 140, 372, 232, 'Interrupted session')
    c.text(40, 198, 'The app was stopped by Android.', 14)
    c.text(40, 222, 'A partial capture file was found.', 14, c.c['muted'])
    divider(c, 244)
    row_mono_right(c, 272, 'Packets recoverable', '1,032', 'good')
    divider(c, 286)
    row_mono_right(c, 312, 'File size', '4.2 MB')
    divider(c, 326)
    row_mono_right(c, 352, 'Stopped', 'Today, 04:58')
    c.button(20, 420, 372, 'Recover', primary=True)
    c.button(20, 480, 372, 'Discard', danger=True)
    note(c, 560, 'Recover keeps the file. Discard deletes it.')
    return c


def main():
    frames = [
        ('A06-A Settings', frame_a()),
        ('A06-B Pair Host', frame_b()),
        ('A06-C Paired Host detail', frame_c()),
        ('A06-D Recover interrupted session', frame_d()),
    ]
    write_sheet('A06-Android-Settings.svg', frames, columns=2)


if __name__ == '__main__':
    main()
