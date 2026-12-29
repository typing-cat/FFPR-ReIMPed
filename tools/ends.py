#!/usr/bin/env python3
"""Where every scene of a game leaves the party, by an older program and by ours.

  python3 -I tools/ends.py OLD GAME [--secs S] [SCENE ...]

Plays each scene by itself in both and compares place, level, way, ride and party
afterwards. Pictures may differ for a good reason; where the party stands must not.
OLD is a program that is known to play through (the last release's).
"""
import os
import sys
import time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import binary, scripts, tour, workers  # noqa: E402

EACH = 6


def main():
    args, secs = sys.argv[1:], 280.0
    if "--secs" in args:
        k = args.index("--secs")
        secs = float(args[k + 1])
        del args[k:k + 2]
    if len(args) < 2:
        sys.exit(__doc__)
    old, n, only = args[0], int(args[1]), args[2:]
    names = only or sorted({b for b, _ in scripts(n) if not b.startswith("sc_b_")})
    chunks = [names[k:k + EACH] for k in range(0, len(names), EACH)]
    end = time.time() + secs

    def play(job):
        exe, some = job
        left = end - time.time()
        if left < 5:
            return {}
        orders = ["until walk 1200", "undying", "auto 1", "frail", "strong"]
        for s in some:
            orders += [f"say ITEM {s}", f"script {s}", "wait 2", "until walk 9000", "wait 30", "where", "slots"]
        _, out = tour(n, orders, "21:1" if n == 6 else "1:1", timeout=min(left, 200), exe=exe)
        got, now = {}, ""
        for l in out.splitlines():
            if l.startswith("ITEM "):
                now = l[5:].strip()
                got[now] = ["never came to its end"]
            elif now and l.startswith("at "):
                got[now] = [l.split(", wears")[0]]
            elif now and l.startswith("slot"):
                got[now].append(l)
        return got
    jobs = [(e, c) for c in chunks for e in (old, binary())]
    with ThreadPoolExecutor(workers()) as pool:
        res = list(pool.map(play, jobs))
    a, b = {}, {}
    for k, r in enumerate(res):
        (b if k % 2 else a).update(r)
    both = [s for s in names if s in a and s in b]
    bad = [s for s in both if a[s] != b[s]]
    for s in bad:
        for x, y in zip(a[s], b[s]):
            if x != y:
                print(f"{s}:\n    was {x[:170]}\n    now {y[:170]}")
    hung = [s for s in both if a[s] == b[s] == ["never came to its end"]]
    if hung:
        print("end in neither:", " ".join(hung))
    print(f"FF{n}: {len(both) - len(bad) - len(hung)} scenes end alike, {len(bad)} differ, {len(names) - len(both)} not reached")


if __name__ == "__main__":
    main()
