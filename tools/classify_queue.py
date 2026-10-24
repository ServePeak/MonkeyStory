#!/usr/bin/env python3
"""Classify the reachable-but-unexamined queue.

The ledger says which runner functions nobody has looked at; the reachability
pass says which of those the game can reach. This says what each of the rest
*is*, so the queue reads as "platform code the port replaces" against "engine
code whose behaviour the port reproduces", rather than as one number.

    classify_queue.py decompile/out docs/queue.md

The evidence per function is the mix of what it calls and the strings it
mentions:

  * a callee named `T*` is a Delphi/VCL method (the runner's own UI toolkit),
  * a callee in an imported namespace (`USER32.DLL`, `GDI32.DLL`, ...) is the
    platform,
  * a callee named `FUN_*` is the runner's own code,
  * the strings it references name the subsystem (`Music file name too long`,
    `Loading ...`, `Direct3D`, ...).
"""

import csv
import os
import re
import sys
from collections import Counter, defaultdict

# The runner's own text that names a subsystem, most specific first.
PATTERNS = [
    ("audio (MCI / sndPlaySound)", r"music|sound|MCI|WAVE|volume|sndPlaySound"),
    ("image codec (VCL)", r"jpeg|png |gif|tiff|bitmap|bmp|deflate|zlib|image"),
    ("VCL UI (forms, dialogs)", r"T[A-Z][a-zA-Z]+|dialog|button|window|menu|font|canvas|scrollbar|listbox|combobox"),
    ("data loading / decoder", r"Loading|Invalid|corrupt|unexpected|resource|sprite|background|room |object "),
    ("GML interpreter", r"variable|function|argument|script|compile|syntax|unknown|expected"),
    ("drawing / D3D", r"Direct3D|surface|texture|render|blend|viewport|vertex"),
    ("file I/O", r"file|open|write|read|directory|path"),
    ("registry / system", r"registry|SOFTWARE\\\\|System|Windows"),
]


def addr(text):
    t = text.lower().replace("0x", "")
    return "0x" + t.rjust(8, "0")


def main():
    out_dir, target = sys.argv[1], sys.argv[2]
    funcs = {}
    for row in csv.DictReader(open(os.path.join(out_dir, "functions.csv"))):
        try:
            funcs[addr(row["address"])] = (row["name"], int(row["body_bytes"] or 0))
        except ValueError:
            continue

    # Callee mix per caller.
    calls = defaultdict(Counter)
    for row in csv.DictReader(open(os.path.join(out_dir, "calls.csv"))):
        caller = addr(row["caller"])
        callee = row["callee_name"]
        if callee.startswith("T") and callee[1:2].isupper():
            calls[caller]["vcl"] += 1
        elif callee.startswith("FUN_") or callee.startswith("orphan_") or callee.startswith("split_"):
            calls[caller]["engine"] += 1
        else:
            calls[caller]["import"] += 1

    # One representative string per function.
    strings = defaultdict(list)
    for row in csv.DictReader(open(os.path.join(out_dir, "string_xrefs.csv"))):
        entry = addr(row["function_entry"])
        strings[entry].append(row["string"])

    # The reachable set, from the same roots the reachability pass uses.
    roots = {
        "0x0053e810", "0x0053e53c", "0x0053dcf8", "0x0053e270", "0x0053a8b4", "0x00539bb4",
        "0x004b20b0", "0x004b1ffc", "0x00528cbc", "0x005294cc", "0x0052a240", "0x004b012c",
        "0x004adf44", "0x00481884", "0x004a7414",
    }
    edges = defaultdict(list)
    for row in csv.DictReader(open(os.path.join(out_dir, "calls.csv"))):
        callee = row["callee_name"]
        if callee.startswith(("FUN_", "orphan_", "split_")):
            edges[addr(row["caller"])].append(addr(row["callee"]))
    seen, queue = set(), list(roots)
    while queue:
        at = queue.pop()
        if at in seen:
            continue
        seen.add(at)
        queue.extend(n for n in edges.get(at, ()) if n not in seen)

    assigned = set()
    tsv = os.path.join(os.path.dirname(target), "ledger", "assignments.tsv")
    if os.path.exists(tsv):
        for line in open(tsv):
            if not line.startswith("#") and line.strip():
                assigned.add(addr(line.split("\t")[0]))

    identified = set()
    notes = os.path.join(os.path.dirname(os.path.dirname(target)), "decompile", "notes")
    if os.path.isdir(notes):
        for name in os.listdir(notes):
            text = open(os.path.join(notes, name), errors="ignore").read().lower()
            for m in re.finditer(r"fun_([0-9a-f]{6,8})", text):
                identified.add(addr(m.group(1)))

    todo = sorted(
        (a for a in seen if a in funcs and a not in assigned and a not in identified),
        key=lambda a: -funcs[a][1],
    )

    # The module a *known* function belongs to labels the functions next to it:
    # the runner is one Delphi image, and its subsystems sit in address blocks.
    modules = {}
    if os.path.exists(tsv):
        for line in open(tsv):
            if line.startswith("#") or not line.strip():
                continue
            parts = line.split("\t")
            if parts and parts[0]:
                modules[addr(parts[0])] = parts[1]
    # The subsystem notes name functions too, with the subsystem in the file
    # name, so they label their address blocks as well.
    if os.path.isdir(notes):
        for name in os.listdir(notes):
            if not name.endswith(".md"):
                continue
            subsystem = name.split(".")[0].replace("subsystem-", "").replace("_", "-")
            text = open(os.path.join(notes, name), errors="ignore").read()
            for m in re.finditer(r"FUN_([0-9a-fA-F]{6,8})", text):
                modules.setdefault(addr(m.group(1)), "note:" + subsystem)

    # Every 16 KB page gets the module most of its known functions belong to.
    page_modules = defaultdict(Counter)
    for a, module in modules.items():
        page_modules[int(a, 16) >> 14][module] += 1
    page_label = {page: counter.most_common(1)[0][0] for page, counter in page_modules.items()}

    buckets = defaultdict(list)
    for a in todo:
        mix = calls.get(a, Counter())
        text = " ".join(strings.get(a, []))
        kind = None
        for label, pattern in PATTERNS:
            if re.search(pattern, text):
                kind = label
                break
        if kind is None:
            page = int(a, 16) >> 14
            if page in page_label:
                kind = "near " + page_label[page]
            else:
                engine = mix.get("engine", 0)
                vcl = mix.get("vcl", 0)
                imp = mix.get("import", 0)
                if vcl + imp > engine:
                    kind = "platform helper (no strings)"
                else:
                    kind = "unlabelled engine code (no strings)"
        buckets[kind].append((a, funcs[a][1], mix, " | ".join(strings.get(a, [])[:2])))

    lines = ["# The unexamined queue, classified\n"]
    lines.append("Reached from the runner's entry points, unnamed, with no module and no note:")
    lines.append("**{} functions, {} bytes**. Each is grouped by the subsystem its own strings and"
                 .format(len(todo), sum(funcs[a][1] for a in todo)))
    lines.append("callees name, which separates the platform code this port replaces from the")
    lines.append("engine code whose behaviour it reproduces in Rust.\n")
    lines.append("| group | functions | bytes |")
    lines.append("| --- | --- | --- |")
    for label, members in sorted(buckets.items(), key=lambda kv: -len(kv[1])):
        lines.append("| {0} | {1} | {2} |".format(label, len(members), sum(m[1] for m in members)))
    lines.append("")
    for label, members in sorted(buckets.items(), key=lambda kv: -len(kv[1])):
        lines.append("## {0} ({1})\n".format(label, len(members)))
        lines.append("| address | bytes | calls (engine/vcl/import) | strings |")
        lines.append("| --- | --- | --- | --- |")
        for a, size, mix, text in members[:40]:
            lines.append("| `{0}` | {1} | {2}/{3}/{4} | {5} |".format(
                a, size, mix.get("engine", 0), mix.get("vcl", 0), mix.get("import", 0),
                text.replace("|", "/")[:90],
            ))
        if len(members) > 40:
            lines.append("| ... | | | {0} more |".format(len(members) - 40))
        lines.append("")

    with open(target, "w") as f:
        f.write("\n".join(lines) + "\n")
    print("classified {0} functions into {1} groups".format(len(todo), len(buckets)))
    for label, members in sorted(buckets.items(), key=lambda kv: -len(kv[1])):
        print("  {0}: {1} ({2} bytes)".format(label, len(members), sum(m[1] for m in members)))


if __name__ == "__main__":
    main()
