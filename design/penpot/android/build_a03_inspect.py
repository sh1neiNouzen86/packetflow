from androidkit import android, note, system_dialog, write_sheet, W, H


def frame_a():
    c = android('Packet list', subtitle='Session 12:04 - 1,248 packets', active='Sessions')
    c.rect(20, 140, 372, 44, c.c['raised'], 8, c.c['border'])
    c.text(36, 168, 'Filter packets', 14, c.c['muted'])
    x = 20
    for chip in ['TCP', 'UDP', 'DNS', 'QUIC']:
        c.pill(x, 200, chip, 'accent')
        x += 72
    rows = [
        ('12:04:01  192.0.2.10:443 -> 203.0.113.5', 'TCP  1,248 B  example.com'),
        ('12:04:02  198.51.100.23:53 -> 192.0.2.10', 'DNS  128 B  example.net'),
        ('12:04:02  203.0.113.8:443 -> 192.0.2.10', 'QUIC  892 B  example.com'),
        ('12:04:03  192.0.2.10:123 -> 198.51.100.7', 'UDP  96 B  example.net'),
        ('12:04:05  2001:db8::1 -> 2001:db8::2', 'TCP  2,048 B  example.com'),
        ('12:04:06  203.0.113.12:80 -> 192.0.2.10', 'TCP  512 B  example.net'),
        ('12:04:07  198.51.100.44:53 -> 192.0.2.10', 'UDP  96 B  example.com'),
        ('12:04:08  192.0.2.10:443 -> 203.0.113.20', 'QUIC  1,104 B  example.com'),
    ]
    y = 248
    for line1, line2 in rows:
        c.rect(20, y, 372, 52, c.c['surface'], 12, c.c['border'])
        c.text(32, y + 20, line1, 12, mono=True)
        c.text(32, y + 38, line2, 12, c.c['muted'])
        y += 62
    note(c, 772, 'Showing 8 of 1,248 packets')
    return c


def frame_b():
    c = android('Packet detail', subtitle='12:04:01  TCP  1,248 B', active='Sessions', back=True)
    c.panel(20, 140, 372, 168, 'IPv6 header')
    y = 196
    for line in ['Source: 2001:db8::1', 'Destination: 2001:db8::2', 'Next header: TCP (6)', 'Payload length: 1,208 B', 'Hop limit: 64']:
        c.text(40, y, line, 13, mono=True)
        y += 22
    c.panel(20, 324, 372, 182, 'TCP header')
    y = 380
    for line in ['Source port: 443', 'Destination port: 51234', 'Sequence: 1,024,881', 'Acknowledgement: 2,048,112', 'Flags: PSH, ACK', 'Window: 65,535']:
        c.text(40, y, line, 13, mono=True)
        y += 22
    c.panel(20, 522, 372, 176, 'Payload')
    y = 578
    for line in ['0000  16 03 01 00 c8 01 00 00 c4 03 03', '0010  5a 3f 9c 11 82 4d 77 20 9e 1b 44', '0020  a7 02 6d 91 f3 08 5c 19 d4 2e 77']:
        c.text(40, y, line, 12, mono=True)
        y += 22
    c.text(40, 662, 'Encrypted - not decrypted', 14, c.c['warn'], 600)
    c.text(40, 686, 'TLS payload shown as encrypted.', 13, c.c['muted'])
    c.button(20, 726, 372, 'Export packet')
    return c


def frame_c():
    c = android('Flows by app', subtitle='TCP and UDP only', active='Sessions', back=True)
    flows = [
        ('Browser', '42 flows  1.2 MB  example.com', 'Reported by Android', 'blue'),
        ('Mail', '18 flows  312 KB  example.net', 'Labelled by you', 'accent'),
        ('Video', '9 flows  4.8 MB  example.com', 'Reported by Android', 'blue'),
        ('Unknown', '27 flows  96 KB  example.net', 'Unknown app', 'muted'),
    ]
    y = 140
    for name, detail, badge, kind in flows:
        c.rect(20, y, 372, 104, c.c['surface'], 12, c.c['border'])
        c.text(40, y + 30, name, 16, weight=600)
        c.text(40, y + 54, detail, 13, c.c['muted'])
        c.pill(40, y + 68, badge, kind)
        y += 118
    c.panel(20, 626, 372, 110, 'Scope note')
    c.text(40, 684, 'Attribution covers TCP and UDP only.', 13, c.c['muted'])
    c.text(40, 708, 'Attribution is not proof of the app.', 13, c.c['muted'])
    note(c, 772, 'Labels can be edited in flow detail.')
    return c


def frame_d():
    c = android('Gaps in this session', subtitle='Session 12:04', active='Sessions', back=True)
    c.rect(20, 140, 372, 72, c.c['raised'], 12, c.c['warn'])
    c.text(40, 168, '312 packets not recorded', 16, c.c['warn'], 600)
    c.text(40, 192, 'forwarding continued', 13, c.c['muted'])
    gaps = [
        ('12:04:11 - 12:04:14', '84 packets'),
        ('12:05:02 - 12:05:03', '31 packets'),
        ('12:06:47 - 12:06:52', '197 packets'),
    ]
    y = 232
    for interval, count in gaps:
        c.rect(20, y, 372, 56, c.c['surface'], 12, c.c['border'])
        c.text(40, y + 24, interval, 13, mono=True)
        c.text(40, y + 44, count, 13, c.c['muted'])
        y += 72
    c.panel(20, 464, 372, 140, 'Why gaps happen')
    c.text(40, 522, 'Recording may fall behind during bursts.', 13, c.c['muted'])
    c.text(40, 546, 'Forwarding stays responsive.', 13, c.c['muted'])
    c.text(40, 570, 'Gaps are counted and shown here.', 13, c.c['muted'])
    note(c, 640, 'Total gaps in this session: 312 packets')
    return c


def build():
    frames = [
        ('A03-A Packet list', frame_a()),
        ('A03-B Packet detail', frame_b()),
        ('A03-C Flows by app', frame_c()),
        ('A03-D Gaps in this session', frame_d()),
    ]
    write_sheet('A03-Android-Inspect.svg', frames, columns=2)


if __name__ == '__main__':
    build()
