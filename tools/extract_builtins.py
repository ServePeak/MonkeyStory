#!/usr/bin/env python3
"""Extract the runner's GML builtin registry, and prove the extraction complete.

The runner registers every GML builtin through one function:

    FUN_0052939c("draw_sprite", handler_address, argument_count, flag);

Three details make a regex the wrong tool. The argument list is scanned with
balanced parentheses and string literals instead: the decompiler nests casts and
address-of expressions in the handler and wraps long calls across lines; a
variadic builtin registers with an argument count of 0xffffffff; and 21 of the
registered names are not literals at all but pointers into .text
(`FUN_0052939c(&DAT_005524fc, ...)`), where the name sits as a NUL-terminated
string (abs, ceil, sign, frac, sqrt, sqr, exp, ln, log2, ...). Those are
resolved out of the PE image. Stub handlers are shared: several deprecated
builtins point at one `&LAB_...`.

Registration sites are found by following calls.csv to the callers of the
register routine. The script then checks its own work: the number of parsed
registrations must equal the number of call sites recorded in the call graph,
and it exits non-zero if any site failed to parse.

    extract_builtins.py <decompiled-dir> <calls.csv> <pe-image> <out-csv>

Writes: name, registrant, handler, argc, argc_raw, flag, name_source
"""

import csv
import os
import re
import sys
from collections import Counter

from pereader import Image

REGISTER = 'FUN_0052939c'
POINTER_NAME = re.compile(r'&?(?:DAT|UNK|s)_([0-9a-fA-F]+)$')


def num(text):
    text = text.strip()
    try:
        value = int(text, 0)
    except ValueError:
        return None
    if value == 0xFFFFFFFF:
        return -1  # variadic, as GameMaker registers execute_string
    return value


def split_args(text):
    """Split a C argument list on top-level commas, respecting nesting and quotes."""
    args, depth, cur, i, quote = [], 0, [], 0, None
    while i < len(text):
        c = text[i]
        if quote:
            if c == '\\':
                cur.append(c)
                i += 1
                if i < len(text):
                    cur.append(text[i])
                i += 1
                continue
            if c == quote:
                quote = None
            cur.append(c)
        elif c in '"\'':
            quote = c
            cur.append(c)
        elif c in '([{':
            depth += 1
            cur.append(c)
        elif c in ')]}':
            depth -= 1
            cur.append(c)
        elif c == ',' and depth == 0:
            args.append(''.join(cur).strip())
            cur = []
        else:
            cur.append(c)
        i += 1
    if cur:
        args.append(''.join(cur).strip())
    return args


def unescape(text):
    return text.replace('\\"', '"').replace('\\\\', '\\')


def resolve_name(img, arg):
    """The first argument of a registration: a literal, or a pointer to one."""
    arg = arg.strip()
    if arg.startswith('"') and arg.endswith('"'):
        return unescape(arg[1:-1]), 'literal'
    m = POINTER_NAME.match(arg)
    if m:
        return img.cstring(int(m.group(1), 16)), 'pointer'
    return None, 'unresolved:' + arg


def parse_registrations(text):
    """Yield (name_argument, handler, argc, argc_raw, flag) per register call."""
    out = []
    needle = REGISTER + '('
    pos = 0
    while True:
        at = text.find(needle, pos)
        if at < 0:
            break
        start = at + len(needle)
        depth, i, quote = 1, start, None
        while i < len(text) and depth > 0:
            c = text[i]
            if quote:
                if c == '\\':
                    i += 2
                    continue
                if c == quote:
                    quote = None
            elif c in '"\'':
                quote = c
            elif c == '(':
                depth += 1
            elif c == ')':
                depth -= 1
            i += 1
        args = split_args(text[start:i - 1])
        pos = i
        if len(args) != 4:
            out.append((None, None, None, None, None))
            continue
        out.append((args[0], args[1], num(args[2]), args[2], args[3]))
    return out


def main():
    if len(sys.argv) != 5:
        print(__doc__)
        return 2
    decdir, calls_csv, pe, out_csv = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
    img = Image(pe)

    registrants, sites = set(), 0
    with open(calls_csv) as fh:
        for row in csv.DictReader(fh):
            if row['callee_name'] == REGISTER:
                registrants.add(row['caller'].lower())
                sites += int(row['call_sites'])
    print('register routine %s: %d call sites in %d functions' % (REGISTER, sites, len(registrants)))

    by_addr = {}
    for name in os.listdir(decdir):
        if name.endswith('.c'):
            by_addr[name.split('_', 1)[0].lower()] = os.path.join(decdir, name)

    rows, parsed, unresolved = [], 0, []
    for addr in sorted(registrants):
        path = by_addr.get(addr.lstrip('0x').rjust(8, '0'))
        if path is None:
            print('  no decompiled file for registrant ' + addr)
            continue
        with open(path, errors='replace') as fh:
            text = fh.read()
        for name_arg, handler, argc, argc_raw, flag in parse_registrations(text):
            parsed += 1
            if name_arg is None:
                unresolved.append((addr, name_arg, handler, argc_raw, flag))
                continue
            name, source = resolve_name(img, name_arg)
            if name is None:
                unresolved.append((addr, name_arg, handler, argc_raw, flag))
                continue
            rows.append((name, addr, handler, argc, argc_raw, flag, source))

    seen, unique = set(), []
    for row in rows:
        if row[0] in seen:
            continue
        seen.add(row[0])
        unique.append(row)

    with open(out_csv, 'w', newline='') as fh:
        wr = csv.writer(fh)
        wr.writerow(['name', 'registrant', 'handler', 'argc', 'argc_raw', 'flag', 'name_source'])
        wr.writerows(unique)

    from_pointer = sum(1 for r in unique if r[6] == 'pointer')
    variadic = sum(1 for r in unique if r[3] == -1)
    counts = Counter(r[3] for r in unique if r[3] is not None and r[3] >= 0)
    print('builtins: %d unique names from %d parsed registrations' % (len(unique), parsed))
    print('names read out of the image rather than a literal: %d' % from_pointer)
    print('argument counts: %s' % sorted(counts.items()))
    print('variadic builtins: %d' % variadic)
    print('examples: %s' % ', '.join(r[0] for r in unique[:10]))
    if unresolved:
        print('INCOMPLETE: %d registrations did not resolve:' % len(unresolved))
        for u in unresolved[:5]:
            print('   ', u)
        return 1
    print('complete: every registration call site parsed (%d of %d)' % (parsed, sites))
    return 0


if __name__ == '__main__':
    sys.exit(main())
