#!/usr/bin/env python3
"""Checks that the code keeps to CODEREFERENCE.md; exit code 1 when it doesn't.

  python3 -I tools/discipline.py            everything, with rustfmt and clippy
  python3 -I tools/discipline.py --quick    only what is read here, a second
  python3 -I tools/discipline.py --numbers  the numbers alone, for the audit

Exceptions are in discipline.toml: rule, place (`file` or `file fn`), how much, why.
One that is no longer needed, or allows more than there is, fails too: the list only shrinks.
"""
import collections
import glob
import os
import re
import subprocess
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import APP  # noqa: E402

FN_LINES = 150
FILE_LINES = 1000
SAME_LINES = 7
# Each may use itself and those before it. The rest is the running game: one group.
LAYERS = ["base", "import", "draw", "fx", "device", "data", "rules", "world"]
GROUP = ["game", "field", "script", "battle", "screens", "opera"]
TOP = ["lib", "main"]
# One game's own files: they may know which game it is.
OWN = re.compile(r"(^|/)(one|two|three|four|five|six)(_\w+)?\.rs$")
# (a name built from the number is no question)
GAME = re.compile(r"^(?!.*format!).*\bd\.game\b|\bgame\s*[!=]=\s*\d|match [\w.]*\bgame\b|matches!\([\w.]*\bgame\b")
SWITCHES = "base/switches.rs"
UNSAFE = ("device/", "base/crew.rs", "base/clock.rs")


def sources():
    out = {}
    for p in sorted(glob.glob(os.path.join(APP, "src", "**", "*.rs"), recursive=True)):
        with open(p, encoding="utf-8") as f:
            out[os.path.relpath(p, os.path.join(APP, "src"))] = f.read().split("\n")
    return out


def code(line):
    """The line without its comment."""
    return re.sub(r"(^|\s)//.*", "", line)


def functions(lines):
    """(name, first line, length) of each."""
    for i, line in enumerate(lines):
        m = re.match(r'(\s*)(?:pub(?:\([^)]*\))? )?(?:const |unsafe |extern "C" )*fn (\w+)', line)
        if not m or line.rstrip().endswith(("}", ";")):
            continue
        end = next((k for k in range(i + 1, len(lines)) if lines[k].startswith(m[1] + "}")), i)
        yield m[2], i + 1, end - i + 1


def layer(name):
    return name.split("/")[0].removesuffix(".rs")


def upward(src):
    """Uses of a folder that stands above the one using it."""
    for f, lines in src.items():
        a = layer(f)
        if a in TOP or a == "testing":
            continue
        for i, line in enumerate(lines, 1):
            for many, one in re.findall(r"crate::(?:\{([^}]*)\}|(\w+))", code(line)):
                for b in (x.strip().split("::")[0] for x in (many.split(",") if many else [one])):
                    high = b == "testing" or a in LAYERS and (b in GROUP or b in LAYERS and LAYERS.index(b) > LAYERS.index(a))
                    if high:
                        yield f, i, b


def repeated(src):
    """Places where so many lines are the same as elsewhere."""
    seen = collections.defaultdict(list)
    dull = {"", "}", "{", "};", ")", "});", "})", "},", "_ => {}", "return;", "continue;"}
    for f, lines in src.items():
        kept = [(i, re.sub(r"\s+", " ", code(x).strip())) for i, x in enumerate(lines, 1)]
        kept = [x for x in kept if x[1] not in dull and not x[1].startswith(("use ", "#["))]
        for k in range(len(kept) - SAME_LINES + 1):
            part = kept[k:k + SAME_LINES]
            seen["\n".join(x[1] for x in part)].append((f, part[0][0]))
    last = {}
    for places in seen.values():
        if len(places) > 1:
            key = tuple(f for f, _ in places)
            # (the next lines of the same place are not another one)
            if key not in last or abs(places[0][1] - last[key]) > 3 * SAME_LINES:
                yield places
            last[key] = places[0][1]


def findings():
    """rule -> {place: (how much, where)}"""
    src = sources()
    out = collections.defaultdict(dict)

    def add(rule, place, n, where):
        was = out[rule].get(place, (0, where))
        out[rule][place] = (was[0] + n, was[1])

    for f, lines in src.items():
        if len(lines) > FILE_LINES:
            add("file", f, len(lines), f)
        for name, at, n in functions(lines):
            if n > FN_LINES:
                add("function", f"{f} {name}", n, f"{f}:{at}")
        if "/" not in f and layer(f) not in TOP:
            add("flat", f, 1, f)
        for i, line in enumerate(lines, 1):
            line = code(line)
            if GAME.search(line) and not OWN.search(f) and layer(f) != "testing":
                add("game", f, 1, f"{f}:{i}")
            if "env::var" in line and f != SWITCHES:
                add("switch", f, 1, f"{f}:{i}")
            if re.search(r"\bunsafe\b", line) and not f.startswith(UNSAFE):
                add("unsafe", f, 1, f"{f}:{i}")
            if re.match(r"\s*(pub(\([^)]*\))? )?static .*(Atomic|Mutex|RwLock|Cell)", line) and layer(f) not in ("base", "device", "testing"):
                add("global", f, 1, f"{f}:{i}")
    for f, i, b in upward(src):
        add("layer", f"{f} {b}", 1, f"{f}:{i}")
    for places in repeated(src):
        add("same", places[0][0], 1, " = ".join(f"{f}:{i}" for f, i in places[:3]))
    return src, out


def compare(out):
    """What is wrong, measured against the exceptions."""
    with open(os.path.join(APP, "tools", "discipline.toml"), "rb") as f:
        allowed = {(a["rule"], a["place"]): a for a in tomllib.load(f).get("allow", [])}
    for rule, places in out.items():
        for place, (n, where) in places.items():
            a = allowed.pop((rule, place), None)
            if a is None:
                yield f"{rule}: {where} ({n})"
            elif n > a.get("most", 1):
                yield f"{rule}: {where} has {n}, allowed are {a.get('most', 1)}"
            elif n < a.get("most", 1):
                yield f"{rule}: {place} is down to {n}: lower `most` in discipline.toml"
    for rule, place in allowed:
        yield f"{rule}: {place} needs no exception any more: take it out of discipline.toml"


def cargo(*what):
    r = subprocess.run(["cargo", *what], cwd=APP, capture_output=True, text=True, check=False)
    return [] if r.returncode == 0 else [f"cargo {what[0]}: " + "\n".join((r.stdout + r.stderr).strip().split("\n")[-25:])]


def main():
    src, out = findings()
    longest = [n for lines in src.values() for _, _, n in functions(lines)]
    print(f"{len(src)} files, {sum(map(len, src.values()))} lines; functions over 150 lines: {sum(n > 150 for n in longest)}, over 100: {sum(n > 100 for n in longest)};",
          "; ".join(f"{k} {len(v)}" for k, v in sorted(out.items())))
    if "--numbers" in sys.argv:
        return
    wrong = list(compare(out))
    if "--quick" not in sys.argv:
        wrong += cargo("fmt", "--check")
        wrong += cargo("clippy", "-q", "--all-targets", "--", "-D", "warnings")
    print("\n".join(wrong) or "fine")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
