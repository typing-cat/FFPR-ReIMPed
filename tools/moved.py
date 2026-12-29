#!/usr/bin/env python3
"""Proves that code was only moved: compares every line of a commit (HEAD, or
the one named) with now, whichever file it stands in. `pub`, `use` and comments
don't count. Whatever it prints is not a pure move.

    python3 -I tools/moved.py [COMMIT]
"""
import collections
import glob
import re
import subprocess
import sys


def git(*what):
    return subprocess.run(["git", *what], capture_output=True, text=True, check=True).stdout


def lines(text):
    text = re.sub(r"^(pub(\([a-z]+\))? )?use [^;]*;", "", text, flags=re.M)
    bare = (re.sub(r"pub(\([a-z]+\))? ", "", line.strip()) for line in text.split("\n"))
    return collections.Counter(l for l in bare if l and not re.match(r"//|\}$|mod \w+;$|impl ", l))


def main():
    ref = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
    old, new, at = collections.Counter(), collections.Counter(), {}
    for f in git("ls-tree", "-r", "--name-only", ref, "src").split("\n"):
        if f.endswith(".rs"):
            old += lines(git("show", f"{ref}:{f}"))
    for f in glob.glob("src/**/*.rs", recursive=True):
        with open(f) as file:
            here = lines(file.read())
        new += here
        for line in here:
            at.setdefault(line, f)
    for line, n in (old - new).items():
        print(f"- {n} {line[:160]}")
    for line, n in (new - old).items():
        print(f"+ {n} {at[line]}: {line[:140]}")


main()
