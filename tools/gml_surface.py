#!/usr/bin/env python3
"""Measure the GML surface this game actually uses.

The container and its records are decoded by tools/unshuffle_inventory.py. This
walks every decoded record, pulls out the runs of text, and measures what the
game's own code requires of the interpreter:

  * how much GML there is and in how many blobs;
  * every builtin name the code calls, split into the runner's registry
    (decompile/out/builtins.csv) and names it does not know (game scripts and
    variables);
  * every language construct the parser must handle, with counts.

Two traps this file exists to avoid. GameMaker 8's control flow does not need
parentheses - the game writes `if Monkey.firstjob=1` and `do { } until x` - so
patterns that require `if(` measure nothing. And an object's events hold both
inline GML strings and drag-and-drop actions stored by name (`action_kill_object`),
so a call-shaped name is not evidence of a builtin call by itself: the registry
cross-check is what separates them.

    gml_surface.py <exe> <builtins.csv> [--out-md FILE] [--out-json FILE]
"""

import collections
import csv
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import unshuffle_inventory as ui

PRINTABLE = set(range(32, 127)) | {9, 10, 13}
CALL = re.compile(r'\b([a-z][a-z0-9_]*)\s*\(')
KEYWORDS = {
    'if', 'else', 'while', 'for', 'do', 'until', 'repeat', 'switch', 'case',
    'default', 'break', 'continue', 'exit', 'return', 'with', 'var', 'globalvar',
    'and', 'or', 'not', 'xor', 'div', 'mod', 'then', 'begin', 'end', 'function',
    'self', 'other', 'all', 'noone', 'global', 'local', 'argument',
}

# GameMaker 8 syntax: control flow without required parentheses, `&&`/`||` as
# alternatives to and/or, `<>` as well as `!=`.
CONSTRUCTS = [
    (r'\bwith\s*\(', 'with (instance scope)'),
    (r'\bvar\s+[a-z_]', 'var declaration'),
    (r'\bglobalvar\b', 'globalvar declaration'),
    (r'\bargument[0-9]+\b', 'argumentN'),
    (r'\bargument_count\b', 'argument_count'),
    (r'\bself\b', 'self'),
    (r'\bother\b', 'other'),
    (r'\ball\b', 'all'),
    (r'\bnoone\b', 'noone'),
    (r'\bglobal\.[a-z_]', 'global. access'),
    (r'\bif\b', 'if'),
    (r'\belse\b', 'else'),
    (r'\bwhile\b', 'while'),
    (r'\bfor\b', 'for'),
    (r'\bdo\b', 'do'),
    (r'\buntil\b', 'until'),
    (r'\brepeat\b', 'repeat'),
    (r'\bswitch\b', 'switch'),
    (r'\bcase\b', 'case'),
    (r'\bdefault\b', 'default'),
    (r'\bbreak\b', 'break'),
    (r'\bcontinue\b', 'continue'),
    (r'\bexit\b', 'exit'),
    (r'\breturn\b', 'return'),
    (r'\[[^\]]*\]', 'array subscript'),
    (r'[a-z_][a-z0-9_]*\.[a-z_]', 'member access (dot)'),
    (r'\+\+|--', 'increment/decrement'),
    (r'\+=|-=|\*=|/=|\|=|&=', 'compound assignment'),
    (r'&&|\|\|', 'logical operators && ||'),
    (r'\band\b|\bor\b|\bnot\b|\bxor\b', 'logical operators and/or/not/xor'),
    (r'\bdiv\b|\bmod\b', 'div and mod'),
    (r'<>|!=', 'not-equal'),
    (r'<<|>>', 'bit shifts'),
    (r'\bbit_and\b|\bbit_or\b|\bbit_xor\b', 'bitwise builtins'),
]

# These describe the text itself, so they are counted before comments and
# string contents are stripped - afterwards there is nothing left to count.
TEXT_FEATURES = [
    (r'//', 'line comment'),
    (r'/\*', 'block comment'),
    (r"'", 'single-quoted string'),
    (r'@"', 'verbatim string'),
    (r'"[^"\n]*"', 'double-quoted string'),
]


def text_runs(data, minimum=8):
    out = []
    cur = bytearray()
    for b in data:
        if b in PRINTABLE:
            cur.append(b)
        else:
            if len(cur) >= minimum:
                out.append(bytes(cur))
            cur = bytearray()
    if len(cur) >= minimum:
        out.append(bytes(cur))
    return out


def strip_literals(text):
    """Remove comments and string contents, keeping token boundaries.

    Words inside strings and comments are the main source of nonsense in these
    counts: "do" inside a message, "if" inside a comment. Removing them leaves
    the code the parser actually sees.
    """
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c == '/' and i + 1 < n and text[i + 1] == '/':
            j = text.find('\n', i)
            i = n if j < 0 else j
            out.append(' ')
        elif c == '/' and i + 1 < n and text[i + 1] == '*':
            j = text.find('*/', i + 2)
            i = n if j < 0 else j + 2
            out.append(' ')
        elif c == '@' and i + 1 < n and text[i + 1] == '"':
            i += 2
            while i < n and text[i] != '"':
                i += 1
            i += 1
            out.append(' ')
        elif c in '"\'':
            q = c
            i += 1
            while i < n and text[i] != q:
                if text[i] == '\\':
                    i += 1
                i += 1
            i += 1
            out.append(' ')
        else:
            out.append(c)
            i += 1
    return ''.join(out)


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    exe, builtins_csv = sys.argv[1], sys.argv[2]
    stream = ui.decode(exe, quiet=True)
    _, _, _, sections = ui.read_sections(stream)

    registry = {r['name'] for r in csv.DictReader(open(builtins_csv))}

    # Sections 4 (scripts), 7 (objects) and 8 (rooms) are the ones that hold
    # code: object events inline, scripts whole, rooms their creation code.
    CODE_SECTIONS = {4, 7, 8}
    raw_runs, all_runs, call_runs = 0, [], []
    for si, (version, at, records) in enumerate(sections):
        if si not in CODE_SECTIONS:
            continue
        for name, data, kind, ln in records:
            for run in text_runs(data):
                raw_runs += 1
                if b'(' not in run and b'=' not in run:
                    continue
                all_runs.append(run)
                if b'(' in run:
                    call_runs.append(run)
    raw_text = b'\n'.join(all_runs).decode('latin1')
    text = strip_literals(raw_text)
    calls = collections.Counter(CALL.findall(text))

    features = collections.Counter()
    for pattern, label in TEXT_FEATURES:
        features[label] = len(re.findall(pattern, raw_text))

    print('text runs in the code sections: %d, of which code-shaped: %d (%d bytes stripped); runs with a call: %d'
          % (raw_runs, len(all_runs), len(text), len(call_runs)))

    called = {n for n in calls if n not in KEYWORDS}
    known = sorted(n for n in called if n in registry)
    unknown = sorted(n for n in called if n not in registry)
    print('distinct names called: %d (runner builtins: %d, not: %d)'
          % (len(called), len(known), len(unknown)))
    print('names the registry does not know: %s' % ', '.join(unknown))
    print('most called: %s' % ', '.join('%s(%d)' % (n, calls[n]) for n in sorted(known, key=lambda n: -calls[n])[:16]))

    counts = collections.Counter()
    for pattern, label in CONSTRUCTS:
        counts[label] = len(re.findall(pattern, text, re.I))
    print('constructs the parser must handle:')
    for label, n in counts.most_common():
        print('   %-32s %7d' % (label, n))
    absent = [label for label, n in counts.items() if n == 0]
    print('never used by this game: %s' % ', '.join(absent))
    print('text features (counted before stripping): %s'
          % ', '.join('%s %d' % (k, v) for k, v in features.most_common()))

    if '--out-md' in sys.argv:
        path = sys.argv[sys.argv.index('--out-md') + 1]
        with open(path, 'w') as fh:
            fh.write('# The GML surface this game uses\n\n')
            fh.write('Measured from the decoded game data by `tools/gml_surface.py`.\n\n')
            fh.write('%d text runs, %d bytes; %d runs contain a call.\n\n'
                     % (len(all_runs), len(text), len(call_runs)))
            fh.write('## Builtins the game calls\n\n')
            fh.write('| builtin | calls |\n| --- | --- |\n')
            for n in sorted(known, key=lambda n: -calls[n]):
                fh.write('| `%s` | %d |\n' % (n, calls[n]))
            fh.write('\n## Names called that are not runner builtins\n\n')
            fh.write('Game scripts, and words a variable-access pattern looks like:\n\n')
            for n in unknown:
                fh.write('* `%s` (%d)\n' % (n, calls[n]))
            fh.write('\n## Language constructs\n\n')
            fh.write('| construct | occurrences |\n| --- | --- |\n')
            for label, n in counts.most_common():
                fh.write('| %s | %d |\n' % (label, n))
            fh.write('\nNever used by this game: %s.\n' % ', '.join(absent))
        print('written', path)
    if '--out-json' in sys.argv:
        path = sys.argv[sys.argv.index('--out-json') + 1]
        json.dump({
            'runs': len(all_runs),
            'bytes': len(text),
            'builtins': {n: calls[n] for n in known},
            'unresolved': {n: calls[n] for n in unknown},
            'constructs': dict(counts),
        }, open(path, 'w'), indent=1)
        print('written', path)
    return 0


if __name__ == '__main__':
    sys.exit(main())
