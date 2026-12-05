#!/usr/bin/env python3
# check.py: rebuild sheets, then validate every SVG in this folder.
# Fails (exit 1) on any disallowed color, font size, font family,
# non-synthetic IP literal, or banned word. Prints one line per sheet.
import sys
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET
import ipaddress

BASE = Path(__file__).resolve().parent
sys.path.insert(0, str(BASE.parent))
from renderkit import DARK, LIGHT, FONT, MONO

ALLOWED_COLORS = set()
for values in (DARK, LIGHT):
    for value in values.values():
        ALLOWED_COLORS.add(value.upper())
for value in ('#E8E9EA', '#5D6B7A', '#17212E'):
    ALLOWED_COLORS.add(value.upper())
ALLOWED_SIZES = {10, 11, 12, 13, 14, 15, 16, 17, 20, 22, 27, 28, 30}
ALLOWED_FONTS = {FONT, MONO}
BANNED = ['verified', 'proven', 'tested on device', 'network extension', 'decrypted']
ALLOWED_V4 = [ipaddress.IPv4Network('192.0.2.0/24'), ipaddress.IPv4Network('198.51.100.0/24'), ipaddress.IPv4Network('203.0.113.0/24')]
ALLOWED_V6 = [ipaddress.IPv6Network('2001:db8::/32')]

def local_name(tag):
    return tag.rsplit('}', 1)[-1]

def describe(elem):
    tag = local_name(elem.tag)
    eid = elem.get('id')
    if eid:
        return tag + '#' + eid
    return tag

def fail(violations, path, elem, reason):
    violations.append(str(path.name) + ' ' + describe(elem) + ' ' + reason)

def check_color(value, path, elem, violations):
    v = value.strip().upper()
    if v not in ALLOWED_COLORS:
        fail(violations, path, elem, 'color ' + value.strip())

def check_size(value, path, elem, violations):
    v = value.strip()
    if v.endswith('px'):
        v = v[:-2]
    try:
        size = int(float(v))
    except ValueError:
        fail(violations, path, elem, 'font-size ' + value.strip())
        return
    if float(v) != size or size not in ALLOWED_SIZES:
        fail(violations, path, elem, 'font-size ' + value.strip())

def check_family(value, path, elem, violations):
    if value.strip() not in ALLOWED_FONTS:
        fail(violations, path, elem, 'font-family ' + value.strip())

def check_style(style, path, elem, violations):
    for part in style.split(';'):
        if ':' not in part:
            continue
        key, value = part.split(':', 1)
        key = key.strip().lower()
        if key in ('fill', 'stroke'):
            check_color(value, path, elem, violations)
        elif key == 'font-size':
            check_size(value, path, elem, violations)
        elif key == 'font-family':
            check_family(value, path, elem, violations)

def scan_text(text, path, elem, violations):
    raw = text.lower().split()
    words = []
    for token in raw:
        token = token.strip('.,;:!?()[]{}')
        if token:
            words.append(token)
    for i in range(len(words)):
        for phrase in BANNED:
            parts = phrase.split(' ')
            if words[i:i + len(parts)] == parts:
                start = i - 3
                if start < 0:
                    start = 0
                negated = False
                for w in words[start:i]:
                    if w in ('not', 'never', 'no'):
                        negated = True
                if not negated:
                    fail(violations, path, elem, 'banned word ' + phrase)
    i = 0
    n = len(text)
    while i < n:
        if text[i].isdigit():
            j = i
            while j < n and (text[j].isdigit() or text[j] == '.'):
                j += 1
            token = text[i:j].strip('.')
            if token.count('.') == 3:
                try:
                    addr = ipaddress.IPv4Address(token)
                except ValueError:
                    fail(violations, path, elem, 'bad IPv4 ' + token)
                else:
                    if not any(addr in net for net in ALLOWED_V4):
                        fail(violations, path, elem, 'IPv4 ' + token)
            i = j
        else:
            i += 1
    i = 0
    while i < n:
        ch = text[i]
        if ch.isdigit() or ch in 'abcdefABCDEF:':
            j = i
            while j < n and (text[j].isdigit() or text[j] in 'abcdefABCDEF:'):
                j += 1
            token = text[i:j].strip(':.,;')
            if token.count(':') >= 2:
                try:
                    addr = ipaddress.IPv6Address(token)
                except ValueError:
                    pass
                else:
                    if not any(addr in net for net in ALLOWED_V6):
                        fail(violations, path, elem, 'IPv6 ' + token)
            i = j
        else:
            i += 1

def check_svg(path):
    violations = []
    try:
        tree = ET.parse(path)
    except ET.ParseError as exc:
        violations.append(str(path.name) + ' parse error ' + str(exc))
        return 0, 0, violations
    root = tree.getroot()
    elements = list(root.iter())
    frames = 0
    for child in root:
        if local_name(child.tag) == 'g' and child.get('id'):
            frames += 1
    for elem in elements:
        for attr in ('fill', 'stroke'):
            value = elem.get(attr)
            if value is not None:
                check_color(value, path, elem, violations)
        value = elem.get('font-size')
        if value is not None:
            check_size(value, path, elem, violations)
        value = elem.get('font-family')
        if value is not None:
            check_family(value, path, elem, violations)
        style = elem.get('style')
        if style:
            check_style(style, path, elem, violations)
        for text in (elem.text, elem.tail):
            if text:
                scan_text(text, path, elem, violations)
    return frames, len(elements), violations

def main():
    build_ok = True
    for builder in sorted(BASE.glob('build_*.py')):
        result = subprocess.run([sys.executable, str(builder)], cwd=str(BASE), capture_output=True, text=True)
        if result.returncode != 0:
            build_ok = False
            print('BUILD FAIL ' + builder.name)
            if result.stderr.strip():
                print(result.stderr.strip())
            if result.stdout.strip():
                print(result.stdout.strip())
    sheets = sorted(BASE.glob('*.svg'))
    if not sheets:
        print('no sheets')
        return 1 if not build_ok else 0
    ok = build_ok
    for sheet in sheets:
        frames, count, violations = check_svg(sheet)
        for item in violations:
            print('FAIL ' + item)
        status = 'PASS' if not violations else 'FAIL'
        if violations:
            ok = False
        print(sheet.name + ': frames=' + str(frames) + ' elements=' + str(count) + ' ' + status)
    return 0 if ok else 1

if __name__ == '__main__':
    sys.exit(main())
