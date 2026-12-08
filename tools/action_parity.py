#!/usr/bin/env python3
"""The behaviour surface, and whether the port covers it.

The game's objects carry no GML: every event is drag-and-drop actions. So the
surface the port has to cover is exactly

  * the actions the object events use (`mkdata --actions`),
  * the identifiers the scripts and room creation code call (`mkdata --calls`).

This joins those against the runtime's own dispatch table (the action names
quoted in `crates/gmrt/src/*.rs`) and against the runner's builtin table
(`decompile/out/builtins.csv`, which gives the handler address of each name).

    action_parity.py <game.exe> [--check] [--write docs/action-surface.md]

`--check` exits non-zero when an action or a called identifier the game uses has
no implementation, which is the regression guard for the port's surface.
"""

import csv
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MK = os.path.join(ROOT, "target", "release", "mkdata")
RUNTIME_SOURCES = ["builtins.rs", "events.rs", "world.rs", "draw.rs", "audio.rs", "save.rs", "view.rs"]
BUILTIN_TABLE = os.path.join(ROOT, "decompile", "out", "builtins.csv")


def run(*args):
    return subprocess.run([MK, *args], check=True, capture_output=True, text=True).stdout


def implemented():
    """Every name the runtime can dispatch, read out of its own source."""
    names = set()
    for source in RUNTIME_SOURCES:
        path = os.path.join(ROOT, "crates", "gmrt", "src", source)
        if not os.path.exists(path):
            continue
        text = open(path).read()
        # Only a dispatch arm counts as an implementation. Sweeping every
        # quoted identifier in the file also counts names that appear in
        # comments or as string values, which let the check pass on a name
        # the runtime never actually dispatches.
        names.update(re.findall(r'"([a-z_][a-z0-9_]*)"\s*(?:\||=>)', text))
    return names


def handlers():
    table = {}
    if os.path.exists(BUILTIN_TABLE):
        for row in csv.DictReader(open(BUILTIN_TABLE)):
            table[row["name"]] = (row["handler"], row["argc"])
    return table


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    game = sys.argv[1]
    check = "--check" in sys.argv
    write = None
    if "--write" in sys.argv:
        write = sys.argv[sys.argv.index("--write") + 1]

    # A statement keyword is followed by `(` too, and is not a call.
    keywords = {
        "switch", "if", "while", "for", "repeat", "with", "do", "else", "until",
        "case", "return", "var", "globalvar", "exit", "break", "continue", "default",
    }
    # A call resolves to the game's own script first, then to the runtime's
    # builtins, then to a resource name (a sprite or sound constant).
    available = implemented()
    available.update(n.strip() for n in run(game, "--scripts").splitlines() if n.strip())
    table = handlers()

    actions = []
    for line in run(game, "--actions").splitlines():
        parts = line.split("\t")
        if len(parts) >= 3 and parts[0]:
            actions.append((parts[0], int(parts[1]), parts[2]))
    calls = []
    for line in run(game, "--calls").splitlines():
        parts = line.split("\t")
        if len(parts) >= 3 and parts[0] not in keywords:
            calls.append((parts[0], int(parts[1]), parts[2]))

    missing_actions = [a for a in actions if a[0] not in available]
    missing_calls = [c for c in calls if c[0] not in available]

    lines = []
    lines.append("# The behaviour surface\n")
    kinds = {}
    for line in run(game, "--action-kinds").splitlines():
        parts = line.split("\t")
        if len(parts) == 4:
            kinds[parts[1]] = (int(parts[2]), int(parts[3]))
    total = sum(v[0] for v in kinds.values())
    named = sum(v[1] for v in kinds.values())
    lines.append("An object's behaviour is not only its drag-and-drop actions: an event's")
    lines.append("records are {0} in all, and the record's kind field says what each is.\n".format(total))
    lines.append("| record kind | records | named |")
    lines.append("| --- | --- | --- |")
    for kind, (count, with_name) in sorted(kinds.items(), key=lambda kv: -kv[1][0]):
        lines.append("| {0} | {1} | {2} |".format(kind, count, with_name))
    lines.append("\nThe {0} named actions are the behaviour on the first table below; the {1} code\n"
                 "actions carry GML in their first text parameter, and an assignment's target and\n"
                 "value are GML too, so both are scanned for calls along with the scripts and the\n"
                 "room creation code.\n".format(
                     named,
                     kinds.get("code action", (0, 0))[0],
                 ))
    lines.append("| | count | implemented |")
    lines.append("| --- | --- | --- |")
    lines.append("| drag-and-drop actions | {0} | {1} |".format(len(actions), len(actions) - len(missing_actions)))
    lines.append("| code calls | {0} | {1} |".format(len(calls), len(calls) - len(missing_calls)))
    lines.append("\n## Actions the objects use\n")
    lines.append("| action | uses | runner handler | implemented |")
    lines.append("| --- | --- | --- | --- |")
    for name, uses, _site in sorted(actions, key=lambda a: -a[1]):
        handler = table.get(name, ("?", "?"))[0]
        lines.append("| `{0}` | {1} | `{2}` | {3} |".format(
            name, uses, handler, "yes" if name in available else "**no**"))
    lines.append("\n## Code the scripts and room creation run\n")
    lines.append("| call | uses | implemented |")
    lines.append("| --- | --- | --- |")
    for name, uses, _site in sorted(calls, key=lambda c: -c[1]):
        lines.append("| `{0}` | {1} | {2} |".format(name, uses, "yes" if name in available else "**no**"))
    text = "\n".join(lines) + "\n"

    if write:
        with open(write, "w") as f:
            f.write(text)
        print("wrote", write)
    if missing_actions or missing_calls:
        print("actions with no implementation:")
        for name, uses, site in missing_actions:
            print("  {0} ({1} uses), e.g. {2}".format(name, uses, site))
        print("calls with no implementation:")
        for name, uses, site in missing_calls:
            print("  {0} ({1} uses), e.g. {2}".format(name, uses, site))
        return 1 if check else 0
    print("surface covered: {0} actions, {1} calls".format(len(actions), len(calls)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
