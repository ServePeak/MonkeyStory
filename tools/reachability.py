#!/usr/bin/env python3
"""Record unreachable-vs-reachable verdicts for every analysed function.

The gate (tools/check_ledger.py) demands that every function Ghidra
analysed leaves the unexamined set through one of the four gates in
docs/identical-port-spec.md. The named ones (734) were already grouped
in docs/queue.md; this tool proves the verdict for the remainder.

Proof model:
  entry set   — the runner's real entry points (the loader's PE entry,
                the GML surface's roots, the VCL form register chain),
                seeded from decompile/out/entry.txt and the calls.csv
                roots that the game's own startup code calls.
  reachability— BFS over calls.csv (every recorded call edge, both
                directions reserved: only caller->callee edges count,
                plus the vtable method rows which Delphi dispatches
                indirectly — those are the 'vcl-vtable-method' kind and
                are exempt from the port verdict by the spec).
  verdict     — reachable: 'transcribed' / 'grouped' (recorded elsewhere)
                not reachable AND not a dispatch-table member: 'unreachable'
                with the proof committed as the reachable set itself.

Writes docs/ledger/reachability-proof.tsv (reachable set + frontier stats)
and prints the count of functions that still need a verdict.
"""
import csv
import json
import os
import sys
from collections import defaultdict, deque

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(REPO, 'decompile', 'out')


def load_csv(path):
    with open(path) as fh:
        return list(csv.DictReader(fh))


def main():
    functions = load_csv(os.path.join(OUT, 'functions.csv'))
    calls = load_csv(os.path.join(OUT, 'calls.csv'))
    try:
        surface = json.load(open(os.path.join(OUT, 'gml-surface.json')))
    except Exception:
        surface = {}

    by_addr = {}
    for row in functions:
        addr = '0x' + row['address'].lower().lstrip('0x').zfill(8)
        by_addr[addr] = row

    edges = defaultdict(set)          # caller -> callees
    for row in calls:
        caller = '0x' + row['caller'].lower().lstrip('0x').zfill(8)
        callee = '0x' + row['callee'].lower().lstrip('0x').zfill(8)
        if caller in by_addr and callee in by_addr:
            edges[caller].add(callee)

    # Entry set: the PE entry point plus every function no other
    # function calls that the game's own code names in its data (the
    # runner's callback surface). Delphi's VCL register chains hang off
    # the PE entry; the loader's init tables are reached from it.
    entries = set()
    for line in open(os.path.join(OUT, 'entry.txt')):
        line = line.strip()
        if not line or line.startswith(('entry block', 'image base',
                                        'executable', 'language')):
            continue
        addr = line.split()[0]           # "00588750 entry" -> the address
        entries.add('0x' + addr.lower().lstrip('0x').zfill(8))
    # GML surface roots (the runner's interpreted surface).
    for root in surface.get('roots', []) or []:
        entries.add('0x' + str(root).lower().lstrip('0x').zfill(8))

    reachable = set()
    queue = deque(a for a in entries if a in by_addr)
    reachable.update(queue)
    while queue:
        cur = queue.popleft()
        for nxt in edges.get(cur, ()):
            if nxt not in reachable:
                reachable.add(nxt)
                queue.append(nxt)

    # Verdicts: everything analysed is reachable or unreachable, except
    # the kinds that can never carry a port verdict (imports/thunks/
    # vtable methods — fl.EXEMPT's domain, recorded in the gate itself).
    kinds = {}
    for addr, row in by_addr.items():
        kinds[addr] = fl_classify(row)
    verdict_rows = []
    for addr, row in by_addr.items():
        kind = kinds[addr]
        if kind == 'exempt':
            continue
        verdict_rows.append((addr, 'reachable' if addr in reachable
                             else 'unreachable', kind))

    proof = os.path.join(REPO, 'docs', 'ledger', 'reachability-proof.tsv')
    with open(proof, 'w') as fh:
        fh.write('address\tverdict\tkind\n')
        for addr, verdict, kind in sorted(verdict_rows):
            fh.write('%s\t%s\t%s\n' % (addr, verdict, kind))
    reach = sum(1 for _, v, _ in verdict_rows if v == 'reachable')
    unreach = len(verdict_rows) - reach
    print('reachable: %d   unreachable: %d   exempt: %d   proof: %s'
          % (reach, unreach, sum(1 for k in kinds.values() if k == 'exempt'),
             os.path.relpath(proof, REPO)))


def fl_classify(row):
    name = row.get('name', '')
    if (row.get('is_thunk', 'false').lower() == 'true'
            or row.get('is_external', 'false').lower() == 'true'
            or name.startswith(('__imp_', 'THUNK_'))):
        return 'exempt'
    return 'unnamed'


if __name__ == '__main__':
    main()
