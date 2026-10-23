#!/usr/bin/env python3
"""Derive the instance field map from the runner's own variable accessors.

GameMaker's per-instance variables (x, y, hspeed, alarm, sprite_index and the
rest) are registered by one init function with a getter and a setter per name:

    FUN_00525c08("xprevious", GETTER, SETTER, writable);

The getter copies the field into a 24-byte GML value, and once the accessors are
decompiled (decompile/ghidra/scripts/OrphanCode.java claims them, because nothing
calls them directly and they sit outside every function body) the field it reads
is right there in the C:

    *(double *)(param_1 + 0x50) = ...        a double field
    *(double *)(param_3 + 2) = (double)*(int *)(param_1 + 8);   an int field

Reading the decompiled C rather than the instruction bytes matters: an
int-to-double conversion compiles to no plain `mov`, so a byte-pattern search
misses it or, worse, matches a later load and reports the wrong offset - which is
how `sprite_index` first came out at +0x10 when it is at +0x08.

    instance_fields.py <pe-image> <instance-init.c> <decompiled-dir> <out-csv>

Writes: name, getter, setter, writable, offset, kind, getter_file
"""

import csv
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pereader import Image

SYMBOL = r'(?:&?(?:[A-Za-z]+_)?[0-9a-fA-F]{6,8})'
REGISTER = re.compile(
    r'FUN_00525c08\(\s*(?:"((?:[^"\\]|\\.)*)"|&?(?:DAT|UNK|s)_([0-9a-fA-F]+))\s*,\s*'
    r'(' + SYMBOL + r')\s*,\s*(' + SYMBOL + r')\s*,\s*([0-9]+)\s*\)')

# In the decompiled getter the instance is the first parameter. Offsets appear
# as hex or, for small ones, as plain decimals (`param_1 + 8`).
OFF = r'(0x[0-9a-fA-F]+|[0-9]+)'
FIELDS = [
    (re.compile(r'\*\((?:double|float) \*\)\(param_1 \+ ' + OFF + r'\)'), 'double field'),
    (re.compile(r'\*\(int \*\)\(param_1 \+ ' + OFF + r'\)'), 'int field'),
    (re.compile(r'\*\((?:double|int|undefined4) \*\)\(param_1 \+ ' + OFF + r'\)'), 'field'),
    (re.compile(r'\(param_1 \+ ' + OFF + r'\)'), 'reads a field'),
]


def addr(text):
    text = text.strip().lstrip('&')
    m = re.match(r'(?:[A-Za-z]+_)?(0x[0-9a-fA-F]+|[0-9a-fA-F]{6,8})$', text)
    return int(m.group(1), 16) if m else int(text, 0)


def getter_source(decompiled_dir, at):
    prefix = '%08x_' % at
    for name in os.listdir(decompiled_dir):
        if name.startswith(prefix):
            return os.path.join(decompiled_dir, name), open(
                os.path.join(decompiled_dir, name), errors='replace').read()
    return None, None


def main():
    if len(sys.argv) != 5:
        print(__doc__)
        return 2
    pe, init_c, decdir, out_csv = sys.argv[1:5]
    img = Image(pe)
    text = open(init_c, errors='replace').read()

    rows, missing = [], []
    for m in REGISTER.finditer(text):
        name = m.group(1)
        if name is None:
            name = img.cstring(int(m.group(2), 16)) or ('ptr_' + m.group(2))
        getter, setter = addr(m.group(3)), addr(m.group(4))
        path, source = getter_source(decdir, getter)
        offset, kind = None, 'getter not decompiled'
        if source:
            kind = 'computed or indirect'
            for pattern, label in FIELDS:
                hit = pattern.search(source)
                if hit:
                    offset = int(hit.group(1), 0)
                    kind = label
                    break
        else:
            missing.append('0x%08x' % getter)
        rows.append((name, getter, setter, int(m.group(5)), offset, kind, path))

    with open(out_csv, 'w', newline='') as fh:
        wr = csv.writer(fh)
        wr.writerow(['name', 'getter', 'setter', 'writable', 'offset', 'kind', 'getter_file'])
        for name, getter, setter, w, off, kind, path in sorted(
                rows, key=lambda r: (r[4] is None, r[4] if r[4] is not None else 0)):
            wr.writerow([name, '0x%08x' % getter, '0x%08x' % setter, w,
                         '0x%x' % off if off is not None else '', kind,
                         os.path.basename(path) if path else ''])

    decoded = [r for r in rows if r[4] is not None]
    print('registered instance variables: %d' % len(rows))
    print('with a field offset read from the decompiled getter: %d' % len(decoded))
    if missing:
        print('getters not decompiled: %d (%s)' % (len(missing), ', '.join(missing[:4])))
    try:
        for name, getter, setter, w, off, kind, path in sorted(decoded, key=lambda r: r[4]):
            print('  %-22s +0x%-5x %-20s writable %d' % (name, off, kind, w))
    except BrokenPipeError:
        pass
    return 0


if __name__ == '__main__':
    sys.exit(main())
