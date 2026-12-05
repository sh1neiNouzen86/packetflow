# A02 Android permissions, 4 frames, dark
from pathlib import Path
from androidkit import android, note, system_dialog, write_sheet, W, H

def frame_a():
    c = android('Permissions', 'Step 1 of 2  /  VPN consent', active='Capture')
    c.panel(20, 148, 372, 300, 'Why Android asks first')
    c.text(40, 208, 'PacketFlow records traffic', 14)
    c.text(40, 230, 'through a VPN that runs', 14)
    c.text(40, 252, 'only on this device. Android', 14)
    c.text(40, 274, 'asks for your approval', 14)
    c.text(40, 296, 'before any packet is', 14)
    c.text(40, 318, 'recorded.', 14)
    c.text(40, 380, 'Only you can approve it.', 16, weight=600)
    c.text(40, 410, 'PacketFlow cannot turn the', 14, c.c['muted'])
    c.text(40, 432, 'VPN on by itself.', 14, c.c['muted'])
    c.text(20, 500, 'The VPN stays local.', 16, weight=600)
    c.text(20, 530, 'No traffic is sent to a server', 14, c.c['muted'])
    c.text(20, 552, 'to approve it, and you can', 14, c.c['muted'])
    c.text(20, 574, 'stop it at any time.', 14, c.c['muted'])
    c.button(20, 740, 372, 'Continue', primary=True)
    return c

def frame_b():
    c = android('Permissions', 'Step 1 of 2  /  VPN consent', active='Capture')
    system_dialog(c, 300, 'Connection request', ['PacketFlow wants to set up a', 'VPN connection that allows it', 'to monitor network traffic.'], ['Cancel', 'OK'])
    note(c, 540, 'This is an Android system step,')
    note(c, 562, 'not a PacketFlow screen.')
    note(c, 600, 'Tap OK to allow the local VPN.')
    return c

def frame_c():
    c = android('Permissions', 'Step 2 of 2  /  Notifications', active='Capture')
    c.panel(20, 148, 372, 180, 'Why notifications?')
    c.text(40, 208, 'Capture runs as a foreground', 14)
    c.text(40, 230, 'service. Android 13 and later', 14)
    c.text(40, 252, 'asks before it can show the', 14)
    c.text(40, 274, 'capture notification.', 14)
    c.rect(28, 360, 356, 220, c.c['raised'], 24, c.c['border'], name='system-dialog')
    c.text(52, 404, 'Allow PacketFlow to send', 20, weight=600)
    c.text(52, 428, 'you notifications?', 20, weight=600)
    c.text(52, 462, 'Android 13 and later needs this', 14, c.c['muted'])
    c.text(52, 484, 'permission for the', 14, c.c['muted'])
    c.text(52, 506, 'foreground-service notice.', 14, c.c['muted'])
    dont = 'Don' + chr(39) + 't allow'
    c.text(208, 556, dont, 14, c.c['accent'], 600)
    c.text(330, 556, 'Allow', 14, c.c['accent'], 600)
    note(c, 624, 'The capture notification lets')
    note(c, 646, 'you stop capture at any time.')
    return c

def frame_d():
    c = android('Permissions', 'VPN already active', active='Capture')
    c.panel(20, 148, 372, 300, 'Another VPN is active')
    c.text(40, 208, 'Only one VPN can run at a', 14)
    c.text(40, 230, 'time. PacketFlow cannot', 14)
    c.text(40, 252, 'start capture while another', 14)
    c.text(40, 274, 'VPN is active.', 14)
    c.text(40, 308, 'If Always-on VPN is set', 14, c.c['muted'])
    c.text(40, 330, 'elsewhere, it blocks capture', 14, c.c['muted'])
    c.text(40, 352, 'until you turn it off.', 14, c.c['muted'])
    c.pill(20, 480, 'Only one VPN at a time', 'warn')
    c.text(20, 540, 'Open VPN settings to turn', 14)
    c.text(20, 562, 'off the other VPN, then', 14)
    c.text(20, 584, 'return here to continue.', 14)
    c.button(20, 700, 372, 'Open VPN settings', primary=True)
    c.button(20, 756, 372, 'Not now')
    return c

def main():
    frames = [('A02-A Before VPN consent', frame_a()), ('A02-B System VPN consent (Android system UI)', frame_b()), ('A02-C Notification permission', frame_c()), ('A02-D Another VPN is active', frame_d())]
    out = Path(__file__).resolve().parent / 'A02-Android-Permissions.svg'
    write_sheet(str(out), frames, columns=2)
    print('wrote ' + str(out) + ' 4 frames')

if __name__ == '__main__':
    main()
