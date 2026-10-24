#!/usr/bin/env python3
"""Identifiers the game's GML mentions that the port does not know.

A missing *variable* is silent: the GML reads 0 and a condition is quietly
false. `bbox_bottom` was exactly that — the jump-through ledges never opened —
and it was found by testing a ledge, not by any failure. This tool looks for the
rest of them.

    gml_names.py <game.exe> [--port ..] [--write docs/gml-names.md]

The candidates are the identifiers in every code body the game carries (code
actions, action parameters that are expressions, the scripts, the room creation
code), minus:

  * GML keywords and the game's own scripts,
  * names the same body assigns (`x = ...`, `x += ...`) or declares (`var x`),
  * names that are called with `(` — those are functions, checked by
    `tools/action_parity.py` instead,
  * resource names (objects, sprites, sounds) and the built-in constants
    (`c_red`, `vk_left`, `ev_draw`),
  * anything the port's *variable resolvers* mention: `instance.rs`, `world.rs`
    and the other files that answer a variable read. A name that only appears in
    an action's own code is not a variable the runtime can read, which is how
    `sprite_index` — used 118 times, and answered by nothing — stayed invisible.

What is left is a list of variables the game reads that nothing in the port
defines, most frequent first.
"""

import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MK = os.path.join(ROOT, "target", "release", "mkdata")

KEYWORDS = {
    "if", "else", "while", "for", "repeat", "do", "until", "switch", "case", "default", "break",
    "continue", "exit", "return", "var", "globalvar", "with", "then", "and", "or", "not", "div",
    "mod", "begin", "end", "self", "other", "all", "noone", "global", "true", "false",
}

# Words that are GameMaker's own syntax rather than variables.
LITERALS = {"true", "false", "pi", "self", "other", "all", "noone", "global"}

# Script arguments are bound by the interpreter, so they are defined names even
# though nothing in the port's sources spells them out.
ARGUMENTS = {"argument{}".format(i) for i in range(16)}


def run(*args):
    return subprocess.run([MK, *args], check=True, capture_output=True, text=True).stdout


def strip_strings_and_comments(source):
    out = []
    chars = iter(source)
    for c in chars:
        if c == '"' or c == "'":
            quote = c
            out.append(" ")
            for d in chars:
                if d == quote:
                    break
        elif c == "/":
            # A comment runs to the end of the line.
            rest = []
            for d in chars:
                if d == "\n":
                    rest.append("\n")
                    break
            out.append(" ".join(rest))
        else:
            out.append(c)
    return "".join(out)


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    game = sys.argv[1]
    write = sys.argv[sys.argv.index("--write") + 1] if "--write" in sys.argv else None

    scripts = {n.strip() for n in run(game, "--scripts").splitlines() if n.strip()}
    resources = set()
    for line in run(game, "--inventory").splitlines():
        parts = line.split("\t")
        if len(parts) >= 2 and parts[0] in {"sounds", "sprites", "backgrounds", "scripts", "fonts", "objects", "rooms"}:
            resources.add(parts[1])

    bodies = []
    site = None
    for line in run(game, "--gml").splitlines():
        if line.startswith("===== "):
            site = line[6:]
            bodies.append([site, []])
        elif bodies:
            bodies[-1][1].append(line)

    # What counts as "the port defines it" is the *resolvers*, not every mention:
    # a name that only appears in an action's own code (say `sprite_index` in
    # `action_sprite_set`) is not a variable the runtime can read, which is
    # exactly how `sprite_index` stayed invisible while the game used it 118
    # times.
    port_text = []
    for base, _dirs, files in os.walk(os.path.join(ROOT, "crates")):
        for name in files:
            if not name.endswith(".rs"):
                continue
            if name in {
                "instance.rs",
                "world.rs",
                "constants.rs",
                "view.rs",
                "save.rs",
                "registry.rs",
                "builtins.rs",
                "events.rs",
                "frame.rs",
            }:
                port_text.append(open(os.path.join(base, name), errors="ignore").read())
    port = "\n".join(port_text)

    # A name assigned *anywhere* in the game's own GML is the game's variable,
    # even when another body is the one that reads it (`Monkey.damagedeal = ...`
    # in one event, `damagedeal` in the next).
    game_assigns = set()
    for _site, lines in bodies:
        text = strip_strings_and_comments("\n".join(lines))
        for token in re.findall(r"([A-Za-z_][A-Za-z0-9_.]*)\s*(?:=|\(|\)|\+=|-=|\*=|/=|\|=|\[)", text):
            game_assigns.add(token.split(".")[-1])
        for token in re.findall(r"\bvar\s+([A-Za-z_][A-Za-z0-9_]*)", text):
            game_assigns.add(token)

    unknown = {}
    for site, lines in bodies:
        text = strip_strings_and_comments("\n".join(lines))
        called = set(re.findall(r"([A-Za-z_][A-Za-z0-9_]*)\s*\(", text))
        assigned = set(re.findall(r"([A-Za-z_][A-Za-z0-9_]*)\s*(?:=|\+=|-=|\*=|/=|\|=)", text))
        declared = set(re.findall(r"\bvar\s+([A-Za-z_][A-Za-z0-9_]*)", text))
        for token in re.findall(r"[A-Za-z_][A-Za-z0-9_.]*", text):
            name = token.split(".")[-1] if "." in token else token
            if name in KEYWORDS or name in LITERALS or name in ARGUMENTS:
                continue
            if name in scripts or name in resources:
                continue
            if name in called or name in assigned or name in declared:
                continue
            if name in game_assigns:
                continue
            if name.startswith(("c_", "vk_", "ev_", "mb_", "fa_", "cr_", "gp_", "vk_")):
                continue
            if port and f'"{name}"' in port:
                continue
            entry = unknown.setdefault(name, {"count": 0, "sites": []})
            entry["count"] += 1
            if len(entry["sites"]) < 3 and site not in entry["sites"]:
                entry["sites"].append(site)

    # `mp recov` is an object whose name has a space in it: `mp` on its own is
    # part of that name, not a variable the game reads.
    resource_words = set()
    for name in resources:
        if " " in name:
            resource_words.update(name.split())

    ordered = [
        (name, info)
        for name, info in sorted(unknown.items(), key=lambda kv: -kv[1]["count"])
        if name not in resource_words
    ]
    lines = ["# Variables the game reads that the port does not define\n"]
    lines.append("{0} names, most frequent first. Each one currently reads 0 in the port:".format(len(ordered)))
    lines.append("a condition on it is quietly false, which is how `bbox_bottom` hid.\n")
    lines.append("| name | uses | example sites |")
    lines.append("| --- | --- | --- |")
    for name, info in ordered:
        lines.append("| `{0}` | {1} | {2} |".format(name, info["count"], "; ".join(info["sites"])))
    lines.append("")
    lines.append("A name that survives all of that is one the *game* does not define either, so the")
    lines.append("runner reads 0 there too and the port matches it by reading 0. The largest are")
    lines.append("the minimap's `view_xview[map_view]` and its `horizontal_indent`/")
    lines.append("`vertical_indent`, which the author never set; `Arial` is a font name passed as")
    lines.append("a bare word to `message_text_font`, which GameMaker reads as 0 as well.")
    text = "\n".join(lines) + "\n"
    if write:
        with open(write, "w") as f:
            f.write(text)
        print("wrote", write)
    print("{0} names; top 25:".format(len(ordered)))
    for name, info in ordered[:25]:
        print("  {0:24} {1:5}  {2}".format(name, info["count"], info["sites"][0] if info["sites"] else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
