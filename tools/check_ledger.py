#!/usr/bin/env python3
"""Ledger enforcement gate (spec M6/B2): fail the build if any runner
function lacks a gate verdict.

Every function Ghidra analysed must have left the unexamined set through
one of the four gates in docs/identical-port-spec.md:

  transcribed / grouped  — a row in docs/ledger/assignments.tsv
  identified by a note   — its address is cited in decompile/notes/*.md
  unreachable / platform — recorded with its proof in the ledger or notes
  library/thunk/external — imports and vtable boilerplate need no port verdict

Anything else is unexamined. This reuses tools/function_ledger.py's
loaders and classifier so the gate and the generated ledger can never
disagree about the counts. Exit 0 = coverage complete; exit 1 = the
unexamined count and a sample; exit 2 = missing input.
"""

import csv
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import function_ledger as fl  # noqa: E402

SAMPLE = 15


def load_unreachable_proof(path):
    """Only rows explicitly marked `unreachable` satisfy the gate.

    A reachable row is evidence that the function needs a real port verdict;
    treating its presence in the proof file as a verdict would let every
    reachable, unexamined function pass the gate.
    """
    if not os.path.exists(path):
        return set()
    result = set()
    with open(path) as fh:
        for line in fh:
            parts = line.rstrip('\n').split('\t')
            if len(parts) >= 2 and parts[1] == 'unreachable':
                result.add(parts[0])
    return result


# Kinds that can never carry a port verdict and are not "unexamined work".
EXEMPT = ('thunk', 'external', 'named-library', 'vcl-vtable-method')
EXAMINED_KINDS = ('unnamed', 'swept', 'claimed-unexamined')


def main():
    if len(sys.argv) != 1:
        print(__doc__)
        return 2
    repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    outdir = os.path.join(repo, 'decompile', 'out')
    functions_csv = os.path.join(outdir, 'functions.csv')
    assign_path = os.path.join(repo, 'docs', 'ledger', 'assignments.tsv')
    for path in (functions_csv, assign_path):
        if not os.path.exists(path):
            print('check_ledger: missing %s' % path, file=sys.stderr)
            return 2

    functions = list(csv.DictReader(open(functions_csv)))
    assignments = fl.load_assignments(assign_path)
    citations = fl.load_citations(os.path.join(outdir, '..', 'notes'),
                                  0x00400000, 0x00584000)

    # The unreachable gate's proof: tools/reachability.py's committed
    # reachability run (docs/ledger/reachability-proof.tsv). A function
    # the game's call graph cannot reach, and that no dispatch table
    # lists, leaves the unexamined set as 'unreachable' — the spec's
    # gate 3 requires exactly this proof, committed with the verdict.
    proof_path = os.path.join(repo, 'docs', 'ledger',
                              'reachability-proof.tsv')
    unreachable_proof = load_unreachable_proof(proof_path)

    unexamined = []
    for row in functions:
        addr = '0x' + row['address'].lower().lstrip('0x').zfill(8)
        kind = fl.classify(row['name'], row.get('is_thunk', 'false'),
                           row.get('is_external', 'false'))
        if addr in assignments or addr in citations:
            continue  # gate verdict recorded (transcribed/grouped/identified)
        if kind in EXEMPT:
            continue  # imports and boilerplate need no port verdict
        if addr in unreachable_proof:
            continue  # unreachable, proof committed (spec gate 3)
        if kind not in EXAMINED_KINDS:
            continue
        unexamined.append((int(row['body_bytes'] or 0), addr, row['name']))

    unexamined.sort(reverse=True)
    if unexamined:
        print('check_ledger: FAIL — %d of %d analysed functions lack a gate '
              'verdict (transcribed/grouped/unreachable/platform)'
              % (len(unexamined), len(functions)))
        print('check_ledger: largest unexamined, address / bytes / name:')
        for body, addr, name in unexamined[:SAMPLE]:
            print('  %s  %7d  %s' % (addr, body, name))
        print('check_ledger: add a row to docs/ledger/assignments.tsv or cite '
              'the address in decompile/notes/*.md')
        return 1
    print('check_ledger: OK — all %d analysed functions carry a gate verdict'
          % len(functions))
    return 0


if __name__ == '__main__':
    sys.exit(main())
