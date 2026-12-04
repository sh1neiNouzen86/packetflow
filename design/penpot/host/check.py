import xml.etree.ElementTree as ET
from pathlib import Path
base = Path(__file__).resolve().parent
for name in ['06-Host-macOS.svg', '07-Host-Linux.svg', '09-Host-Pairing-Settings.svg']:
    p = base / name
    root = ET.parse(p).getroot()
    tags = {}
    for el in root.iter():
        t = el.tag.split('}', 1)[-1]
        tags[t] = tags.get(t, 0) + 1
    frames = [el.get('id') for el in root.iter() if el.tag.split('}', 1)[-1] == 'g']
    empty = sum(1 for el in root.iter() if el.tag.split('}', 1)[-1] == 'text' and not (el.text or '').strip())
    print(name, 'ok', 'size', p.stat().st_size, 'tags', tags, 'empty_text', empty)
    print('frames', len(frames), frames)
