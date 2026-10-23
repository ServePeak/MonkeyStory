#!/usr/bin/env python3
"""Derive the instance field map from the runner's own variable accessors.

GameMaker's per-instance variables (x, y, hspeed, alarm, sprite_index and the
rest) are registered by one init function with a getter and a setter per name:

    FUN_00525c08("xprevious", GETTER, SETTER, writable);

The getter is a small routine that copies the field into a 24-byte GML value:
`mov [ecx], edx` (the type tag), then two `mov edx, [eax+off]` for the low and
high halves of the double, or a single dword for an integer field. So the field
offsets the port must use are not a matter of reading decompiled C and guessing
which pointer is which - they are literally what the accessors read.

Two names are registered through pointers rather than literals (`&DAT_0052559c`
is "x"), so those are resolved out of the image.

    instance_fields.py <pe-image> <instance-init.c> <out-csv>

Writes: name, getter, setter, writable, offset, width_bytes, raw_getter_head
"""

import csv
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pereader import Image

REGISTER = re.compile(
    r'FUN_00525c08\(\s*(?:"((?:[^"\\]|\\.)*)"|&?(?:DAT|UNK|s)_([0-9a-fA-F]+))\s*,\s*'
    r'(&?LAB_[0-9a-fA-F]+|&?FUN_[0-9a-fA-F]+|0x[0-9a-fA-F]+)\s*,\s*'
    r'(&?LAB_[0-9a-fA-F]+|&?FUN_[0-9a-fA-F]+|0x[0-9a-fA-F]+)\s*,\s*([0-9]+)\s*\)')


def addr(text):
    text = text.strip().lstrip('&')
    m = re.match(r'(?:LAB|FUN|DAT|UNK|s)_([0-9a-fA-F]+)$', text)
    if m:
        return int(m.group(1), 16)
    return int(text, 0)


def field_read(img, getter):
    """Decode the first `mov edx, [eax+off]` in a getter."""
    body = img.raw(getter, 40)
    if body is None:
        return None, None, ''
    for i in range(len(body) - 6):
        # mov edx, [eax+disp8]  = 8b 50 xx
        if body[i] == 0x8B and body[i + 1] == 0x50:
            return body[i + 2], 4, body[:16].hex(' ')
        # mov edx, [eax+disp32] = 8b 90 xx xx xx xx
        if body[i] == 0x8B and body[i + 1] == 0x90:
            disp = int.from_bytes(body[i + 2:i + 6], 'little')
            return disp, 4, body[:16].hex(' ')
        # mov eax, [eax+disp8]  = 8b 40 xx   (some getters use eax)
        if body[i] == 0x8B and body[i + 1] == 0x40:
            return body[i + 2], 4, body[:16].hex(' ')
    return None, None, body[:16].hex(' ')


def main():
    if len(sys.argv) != 4:
        print(__doc__)
        return 2
    pe, init_c, out_csv = sys.argv[1], sys.argv[2], sys.argv[3]
    img = Image(pe)
    text = open(init_c, errors='replace').read()

    rows = []
    for m in REGISTER.finditer(text):
        name = m.group(1)
        if name is None:
            name = img.cstring(int(m.group(2), 16)) or ('ptr_' + m.group(2))
        getter = addr(m.group(3))
        setter = addr(m.group(4))
        writable = int(m.group(5))
        off, width, head = field_read(img, getter)
        # a double is read as two dwords: report the offset and the span
        span = 8 if (off is not None and _reads_high(img, getter, off)) else 4
        rows.append((name, getter, setter, writable, off, span, head))

    with open(out_csv, 'w', newline='') as fh:
        wr = csv.writer(fh)
        wr.writerow(['name', 'getter', 'setter', 'writable', 'offset', 'span_bytes', 'getter_head'])
        for name, getter, setter, w, off, span, head in rows:
            wr.writerow([name, '0x%08x' % getter, '0x%08x' % setter, w,
                         '0x%x' % off if off is not None else '', span, head])
    print('registered instance variables: %d' % len(rows))
    known = [r for r in rows if r[4] is not None]
    print('with a decoded offset: %d' % len(known))
    try:
        for name, getter, setter, w, off, span, head in sorted(known, key=lambda r: r[4]):
            print('  %-22s +0x%-4x %2d bytes  getter 0x%08x  writable %d'
                  % (name, off, span, getter, w))
    except BrokenPipeError:
        # the CSV is already written; being piped into head is not an error
        pass
    return 0


def _reads_high(img, getter, off):
    """True when the next read is the high dword of a double at off+4."""
    body = img.raw(getter, 40)
    if body is None:
        return False
    for i in range(len(body) - 6):
        if body[i] == 0x8B and body[i + 1] in (0x50, 0x40, 0x90):
            d = body[i + 2] if body[i + 1] != 0x90 else int.from_bytes(body[i + 2:i + 6], 'little')
            if d == off:
                continue
            return d == off + 4
    return False


if __name__ == '__main__':
    sys.exit(main())
