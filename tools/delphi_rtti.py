#!/usr/bin/env python3
"""Recover Delphi run-time type information from the runner's PE image.

The GameMaker 8.1 runner is a Delphi binary, so it carries its own class
metadata. Every class has a virtual method table (VMT); the dword at V-76
points at V itself, V-44 at a Pascal short string holding the class name,
V-40 the instance size, V-36 the parent VMT (0 for TObject), V-60 the type
info, V-52 the published method table and V-56 the published field table.
The virtual method pointers start at V.

Recovering this gives three things the decompilation needs:

  * the class tree with real names, so VCL and engine internals stop looking
    anonymous;
  * every vtable entry as a function pointer, which exposes functions the
    disassembler may not create because nothing calls them directly;
  * published property and method names, which name the fields they touch.

Note for readers of the output: the engine's own classes (CInstance, CSprite,
CRoom and friends) declare no virtual methods at all, so their vtables are
empty and their code arrives as static calls with only a FUN_ address. The
instance sizes recovered here are still exact, and they are what the port's
structs are sized against.

Usage:
    delphi_rtti.py <pe-file> <ghidra-functions.csv> <out-dir>

Outputs (in <out-dir>):
    delphi_classes.csv          one row per class
    delphi_classes.json         full detail, including vtables and tables
    delphi_vtable_methods.csv   one row per (class, vtable slot)
    delphi_missed_functions.txt vtable targets Ghidra did not analyse
    pascal_strings.csv          identifier-shaped short strings across the image
"""

import csv
import json
import os
import struct
import sys

from pereader import Image

VMT_SELF = -76
VMT_TYPEINFO = -60
VMT_FIELDTABLE = -56
VMT_METHODTABLE = -52
VMT_CLASSNAME = -44
VMT_INSTANCESIZE = -40
VMT_PARENT = -36
VMT_SIZE = 76  # bytes of header before the first virtual method


class DelphiImage(Image):
    def scan_vmt_candidates(self):
        """Every dword equal to its own address plus 76 is a vmtSelfPtr."""
        out = []
        for s in self.secs:
            if not s['init']:
                continue
            for off in range(0, s['rawsize'] - 3, 4):
                va = s['va'] + off
                if struct.unpack_from('<I', self.d, s['raw'] + off)[0] == va + VMT_SIZE:
                    out.append(va + VMT_SIZE)
        return sorted(set(out))


def identifierish(t):
    if not (3 <= len(t) <= 64):
        return False
    if not (t[0].isalpha() or t[0] == '_'):
        return False
    return all(c.isalnum() or c == '_' for c in t)


def read_method_table(img, va):
    """Published methods: word count, then (dword address, byte len, chars)."""
    if not va:
        return None
    n = img.word(va)
    if n is None or n == 0 or n > 512:
        return None
    off = va + 2
    out = []
    for _ in range(n):
        addr = img.dword(off)
        if addr is None or not img.in_exec(addr):
            return None
        ln = img.raw(off + 4, 1)
        if not ln:
            return None
        ln = ln[0]
        if not (1 <= ln <= 128):
            return None
        raw = img.raw(off + 5, ln)
        if raw is None:
            return None
        try:
            name = raw.decode('latin1')
        except Exception:
            return None
        if not identifierish(name):
            return None
        out.append({'name': name, 'address': '0x%08x' % addr})
        off += 5 + ln
    return out


def read_field_table(img, va):
    """Published fields: word count, then (word offset, byte len, name).
    Best effort - the layout is only partly documented, so anything that fails
    validation is left out rather than guessed."""
    if not va:
        return None
    n = img.word(va)
    if n is None or n == 0 or n > 512:
        return None
    off = va + 2
    out = []
    for _ in range(n):
        if img.word(off) is None:
            return None
        off += 2
        ln = img.raw(off, 1)
        if not ln:
            return None
        ln = ln[0]
        if not (1 <= ln <= 128):
            return None
        raw = img.raw(off + 1, ln)
        if raw is None:
            return None
        try:
            name = raw.decode('latin1')
        except Exception:
            return None
        if not identifierish(name):
            return None
        out.append({'name': name, 'raw_offset': '0x%08x' % off})
        off += 1 + ln
    return out


def main():
    if len(sys.argv) != 4:
        print(__doc__)
        return 2
    pe, funcs_csv, outdir = sys.argv[1], sys.argv[2], sys.argv[3]
    os.makedirs(outdir, exist_ok=True)

    img = DelphiImage(pe)
    functions = {}
    with open(funcs_csv) as fh:
        for row in csv.DictReader(fh):
            try:
                functions[int(row['address'], 16)] = row['name']
            except (KeyError, ValueError):
                pass
    print('image base 0x%08x, %d Ghidra functions' % (img.base, len(functions)))

    vmts = img.scan_vmt_candidates()
    print('vmt self-pointer candidates: %d' % len(vmts))

    classes = []
    for v in vmts:
        cn = img.dword(v + VMT_CLASSNAME)
        name = img.shortstring(cn) if cn else None
        if name is None or not identifierish(name):
            continue
        ti = img.dword(v + VMT_TYPEINFO)
        ti_name = img.shortstring(ti + 1) if ti else None
        size = img.dword(v + VMT_INSTANCESIZE)
        parent = img.dword(v + VMT_PARENT)
        nxt = None
        for w in vmts:
            if w > v:
                nxt = w
                break
        slot_limit = ((nxt - VMT_SIZE) - v) // 4 if nxt else None
        methods = []
        i = 0
        while True:
            if slot_limit is not None and i >= slot_limit:
                break
            m = img.dword(v + 4 * i)
            if m is None or not img.in_exec(m):
                break
            methods.append(m)
            i += 1
            if i > 2048:
                break
        classes.append({
            'vmt': v,
            'name': name,
            'typeinfo_name': ti_name,
            'instance_size': size,
            'parent_vmt': parent,
            'vtable_slots_by_adjacency': slot_limit,
            'methods': methods,
            'published_methods': read_method_table(img, img.dword(v + VMT_METHODTABLE)),
            'published_fields': read_field_table(img, img.dword(v + VMT_FIELDTABLE)),
        })

    by_vmt = {c['vmt']: c for c in classes}
    for c in classes:
        p = c['parent_vmt']
        c['parent_name'] = by_vmt[p]['name'] if p in by_vmt else (None if p == 0 else 'unknown:0x%08x' % p)

    missed = set()
    for c in classes:
        for m in c['methods']:
            if m not in functions:
                missed.add(m)

    with open(os.path.join(outdir, 'delphi_classes.csv'), 'w', newline='') as fh:
        wr = csv.writer(fh)
        wr.writerow(['vmt', 'name', 'parent', 'instance_size', 'methods', 'slots_by_adjacency',
                     'published_methods', 'published_fields'])
        for c in sorted(classes, key=lambda c: c['name'].lower()):
            wr.writerow(['0x%08x' % c['vmt'], c['name'], c['parent_name'] or '', c['instance_size'],
                         len(c['methods']),
                         c['vtable_slots_by_adjacency'] if c['vtable_slots_by_adjacency'] is not None else '',
                         len(c['published_methods']) if c['published_methods'] else 0,
                         len(c['published_fields']) if c['published_fields'] else 0])

    with open(os.path.join(outdir, 'delphi_vtable_methods.csv'), 'w', newline='') as fh:
        wr = csv.writer(fh)
        wr.writerow(['vmt', 'class', 'slot', 'address', 'ghidra_name', 'published_name'])
        for c in classes:
            pub = {}
            for pm in (c['published_methods'] or []):
                pub[int(pm['address'], 16)] = pm['name']
            for i, m in enumerate(c['methods']):
                wr.writerow(['0x%08x' % c['vmt'], c['name'], i, '0x%08x' % m,
                             functions.get(m, ''), pub.get(m, '')])

    with open(os.path.join(outdir, 'delphi_missed_functions.txt'), 'w') as fh:
        for m in sorted(missed):
            fh.write('0x%08x\n' % m)

    with open(os.path.join(outdir, 'delphi_classes.json'), 'w') as fh:
        json.dump({
            'image': pe,
            'image_base': '0x%08x' % img.base,
            'vmt_candidates': len(vmts),
            'classes': [{
                **{k: v for k, v in c.items() if k != 'methods'},
                'vmt': '0x%08x' % c['vmt'],
                'parent_vmt': '0x%08x' % c['parent_vmt'] if c['parent_vmt'] else None,
                'methods': ['0x%08x' % m for m in c['methods']],
            } for c in classes],
        }, fh, indent=1)

    # Identifier-shaped Pascal short strings anywhere in initialized sections:
    # Delphi stores class, type and property names this way.
    found = []
    for s in img.secs:
        if not s['init']:
            continue
        for off in range(0, s['rawsize'] - 4):
            ln = img.d[s['raw'] + off]
            if not (3 <= ln <= 64):
                continue
            raw = img.d[s['raw'] + off + 1:s['raw'] + off + 1 + ln]
            if len(raw) != ln:
                continue
            try:
                t = raw.decode('latin1')
            except Exception:
                continue
            if identifierish(t):
                found.append(('0x%08x' % (s['va'] + off), t))
    with open(os.path.join(outdir, 'pascal_strings.csv'), 'w', newline='') as fh:
        wr = csv.writer(fh)
        wr.writerow(['address', 'string'])
        wr.writerows(found)

    named = sum(1 for c in classes if c['parent_name'])
    print('classes recovered: %d (%d with a known parent)' % (len(classes), named))
    print('vtable targets Ghidra has no function for: %d' % len(missed))
    print('identifier-shaped short strings: %d' % len(found))
    print('examples: %s' % ', '.join(sorted(c['name'] for c in classes)[:15]))
    return 0


if __name__ == '__main__':
    sys.exit(main())
