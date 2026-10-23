#!/usr/bin/env python3
"""Reachability from the runner's entry points, to rank the remaining work.

The ledger says what is ported and what nobody has looked at. This says which of
the unexamined functions the game's own execution can actually reach: a breadth
first walk over the call graph from the engine's entry points, staying inside
unnamed engine code (FUN_*/orphan_*), which drops the VCL and Windows noise that
a plain "unexamined" count includes.

    reachability.py decompile/out docs/decompile-coverage.md

The result is written as a section of the ledger: how many engine functions are
reachable, how many of those are already ported or identified, and the largest
unexamined ones that are reachable, which is the work queue in call order.
"""

import csv
import os
import sys
from collections import defaultdict, deque

# Entry points: the main loop, the frame, the room loader, the event dispatcher,
# the GML VM, and the object loader. Each is documented in decompile/notes/.
ROOTS = {
    "0x0053e810",  # the main loop
    "0x0053e53c",  # one frame: step phases and draw
    "0x0053dcf8",  # room load
    "0x0053e270",  # room teardown
    "0x0053a8b4",  # step-family dispatch
    "0x00539bb4",  # collision phase
    "0x004b20b0",  # event dispatch for one instance
    "0x004b1ffc",  # event list execution
    "0x00528cbc",  # run a CCode
    "0x005294cc",  # resolve an action/function name
    "0x0052a240",  # CAction loader
    "0x004b012c",  # object loader
    "0x004adf44",  # room loader
    "0x00481884",  # data unshuffle
    "0x004a7414",  # data file open
}


def addr(text):
    t = text.lower().replace("0x", "")
    return "0x" + t.rjust(8, "0")


def engine(name):
    return name.startswith("FUN_") or name.startswith("orphan_") or name.startswith("split_")


def main():
    out_dir, ledger = sys.argv[1], sys.argv[2]
    funcs = {}
    for row in csv.DictReader(open(os.path.join(out_dir, "functions.csv"))):
        try:
            funcs[addr(row["address"])] = (row["name"], int(row["body_bytes"] or 0))
        except ValueError:
            continue
    edges = defaultdict(list)
    for row in csv.DictReader(open(os.path.join(out_dir, "calls.csv"))):
        caller = addr(row["caller"])
        callee = addr(row["callee"])
        if engine(row["callee_name"]):
            edges[caller].append(callee)
    seen = set()
    queue = deque(r for r in ROOTS if r in funcs)
    while queue:
        add = queue.popleft()
        if add in seen:
            continue
        seen.add(add)
        for nxt in edges.get(add, ()):
            if nxt not in seen:
                queue.append(nxt)

    assigned = set()
    tsv = os.path.join(os.path.dirname(ledger), "ledger", "assignments.tsv")
    for line in open(tsv):
        if line.startswith("#"):
            continue
        parts = line.strip().split("\t")
        if parts and parts[0]:
            assigned.add(addr(parts[0]))

    identified = set()
    notes_dir = os.path.join(os.path.dirname(os.path.dirname(ledger)), "decompile", "notes")
    if os.path.isdir(notes_dir):
        for name in os.listdir(notes_dir):
            if not name.endswith(".md"):
                continue
            text = open(os.path.join(notes_dir, name), errors="ignore").read().lower()
            import re
            for line in text.splitlines():
                for token in line.replace("`", " ").replace("(", " ").replace(")", " ").split():
                    if token.startswith("0x") and len(token) >= 8:
                        identified.add(addr(token[:10]))
                for m in re.finditer(r"fun_([0-9a-f]{6,8})", line):
                    identified.add(addr(m.group(1)))

    reachable = [a for a in seen if a in funcs]
    ported = [a for a in reachable if a in assigned]
    known = [a for a in reachable if a in identified and a not in assigned]
    todo = [a for a in reachable if a not in assigned and a not in identified]
    todo.sort(key=lambda a: -funcs[a][1])

    # Cluster the unexamined work by the subsystem its callees belong to, so the
    # queue reads as "renderer: n, VM: n, ..." rather than one number.
    def cluster(a):
        callees = edges.get(a, ())
        names = [funcs[c][0] for c in callees if c in funcs]
        joined = " ".join(names)
        if "00528" in " ".join(c[-4:] for c in callees) or "00526" in " ".join(c[-4:] for c in callees):
            return "GML VM"
        if any(c.startswith("0x004a2") or c.startswith("0x004a3") or c.startswith("0x004a4") for c in callees):
            return "renderer"
        if any(c.startswith("0x004b0") or c.startswith("0x004b1") or c.startswith("0x004b2") for c in callees):
            return "event/instance runtime"
        if any(c.startswith("0x00481") or c.startswith("0x004a7") for c in callees):
            return "data/format"
        if any(c.startswith("0x0053") for c in callees):
            return "game loop"
        if any(c.startswith("0x0051") or c.startswith("0x0054") or c.startswith("0x0055") for c in callees):
            return "builtins/audio/dialog"
        return "other engine"

    groups = defaultdict(list)
    for a in todo:
        groups[cluster(a)].append(a)

    lines = []
    lines.append("\n## Reachable engine code\n")
    lines.append("Breadth-first from the engine's entry points, following only unnamed engine")
    lines.append("functions, which drops the VCL and Windows call graph.\n")
    lines.append("| | functions | bytes |")
    lines.append("| --- | --- | --- |")
    lines.append(f"| reachable | {len(reachable)} | {sum(funcs[a][1] for a in reachable)} |")
    lines.append(f"| ported | {len(ported)} | |")
    lines.append(f"| identified by a note | {len(known)} | |")
    lines.append(f"| **reachable, unexamined** | **{len(todo)}** | **{sum(funcs[a][1] for a in todo)}** |")
    lines.append("\nBy the subsystem their callees belong to:\n")
    lines.append("| cluster | functions |")
    lines.append("| --- | --- |")
    for name, group in sorted(groups.items(), key=lambda kv: -len(kv[1])):
        lines.append(f"| {name} | {len(group)} |")
    lines.append("\nLargest reachable functions with no module and no note:\n")
    lines.append("| address | bytes | name |")
    lines.append("| --- | --- | --- |")
    for a in todo[:40]:
        name, size = funcs[a]
        lines.append(f"| `{a}` | {size} | {name} |")
    lines.append("\n... and %d more, all listed in `docs/decompile-coverage.md.full.txt`." % max(0, len(todo) - 40))

    with open(ledger, "a") as f:
        f.write("\n".join(lines) + "\n")
    print(f"reachable {len(reachable)} engine functions: {len(ported)} ported, {len(known)} identified, {len(todo)} unexamined")


if __name__ == "__main__":
    main()
