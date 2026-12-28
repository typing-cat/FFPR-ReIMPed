#!/usr/bin/env python3
"""Shows that tidying the code changed nothing (docs/GUIDE.md, Tidying the code).

  python3 -I tools/baseline.py record           play everything with the program as it is and keep what it did
  python3 -I tools/baseline.py check [--quick]  play it again and compare; exit code 1 when anything differs
  Both take games (1 to 6) and kinds (robot scripts maps fights selftest) to do only those.

What is kept, for each piece: the trace (scripts, flags, blows), each sound asked
for, and a checksum of every picture (FFPR_DIGEST). Runs count frames, never
seconds, and the dice start the same, so the same program always gives the
same output. --quick takes the robots and a sixth of the rest.
Kept in reference/baseline (never in git), with the program that made it: to
see a difference, play the piece named with both. FFPR_BIN names the program.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from compression import zstd
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import APP, binary, data, scripts, table  # noqa: E402

KEPT = os.path.normpath(os.path.join(APP, "..", "reference", "baseline"))
KINDS = ("robot", "scripts", "maps", "fights", "selftest")
WORKERS = int(os.environ.get("WORKERS") or max(2, (os.cpu_count() or 4) - 4))
ENV = {"FFPR_TRACE": "1", "FFPR_TRACE_SE": "1", "FFPR_DIGEST": "1"}
HERO = ["strong", "undying", "auto 1", "frail"]


def folder(n, name):
    """Where a map's files are; a few rows of the tables have none."""
    name = name.lower()
    return data(n, "map", "_".join(name.split("_")[:2]), name)


def pieces(games, kinds):
    """(name, game, tour orders or None, environment, seconds at most)"""
    for n in games:
        if "robot" in kinds:
            for seed in (1, 2):
                yield f"ff{n}/robot-{seed}", n, None, {"FFPR_STORY": "60000", "FFPR_SEED": str(seed)}, 900
        if "selftest" in kinds:
            yield f"ff{n}/selftest", n, "selftest", {}, 600
        lists = []
        if "scripts" in kinds:
            names = sorted({b for b, _ in scripts(n) if not b.startswith("sc_b_")})
            lists.append(("scripts", names, 10, lambda i: [*HERO, f"script {i}", "wait 2", "until walk 5000"]))
        if "maps" in kinds:
            ids = [r["id"] for r in table(n, "map") if os.path.exists(os.path.join(folder(n, r["map_name"]), "tilemap.json"))]
            lists.append(("maps", ids, 20, lambda i: [f"goto {i} 1", "wait 2", "until walk 1200", "wait 60", "where"]))
        if "fights" in kinds:
            ids = [r["id"] for r in table(n, "monster_party")][::8]
            lists.append(("fights", ids, 10, lambda i: ["strong", "until walk 1200", "undying", "auto 1", f"battle {i}", "await battle 600", "wait 1200", "foehp 1", "wait 1200", "fell 0", "until walk 6000", "where"]))
        for kind, items, each, orders in lists:
            for k in range(0, len(items), each):
                some = items[k:k + each]
                yield f"ff{n}/{kind}-{k // each:03}", n, [o for i in some for o in (f"say ITEM {i}", *orders(i))], {}, 900


def play(exe, piece):
    name, n, orders, env, secs = piece
    env = {**os.environ, **ENV, **env}
    env.pop("FFPR_SHOTS", None)
    cmd = [exe, "--play", str(n)]
    with tempfile.TemporaryDirectory(prefix="baseline-") as tmp:
        if orders == "selftest":
            cmd += ["--self-test", os.path.join(tmp, "out.json")]
        elif orders:
            env["FFPR_TOUR"] = os.path.join(tmp, "tour")
            with open(env["FFPR_TOUR"], "w", encoding="utf-8") as f:
                f.write("\n".join(orders) + "\n")
            cmd += ["--at", "1:1"]
        try:
            r = subprocess.run(cmd, cwd=APP, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=secs)
            out = r.stdout + f"\nexit {r.returncode}\n".encode()
        except subprocess.TimeoutExpired as e:
            out = (e.stdout or b"") + b"\nTOO SLOW\n"
        # a crash names its thread and line, which moving code changes
        out = re.sub(rb"thread '(\w+)' \(\d+\) panicked at [^\n]*", rb"thread '\1' panicked", out)
        return out.replace(tmp.encode(), b"TMP")


def first_difference(a, b):
    a, b = a.splitlines(), b.splitlines()
    item = ""
    for k in range(max(len(a), len(b))):
        x, y = (v[k] if k < len(v) else b"(ended)" for v in (a, b))
        if x.startswith(b"ITEM"):
            item = x.decode()
        if x != y:
            return f"{item} line {k + 1}\n      was {x[:150].decode('utf-8', 'replace')}\n      now {y[:150].decode('utf-8', 'replace')}"


def main():
    args = sys.argv[1:]
    if not args or args[0] not in ("record", "check"):
        sys.exit(__doc__)
    quick = "--quick" in args
    games = [int(a) for a in args if a.isdigit()] or [1, 2, 3, 4, 5, 6]
    kinds = [a for a in args if a in KINDS] or KINDS
    todo = list(pieces(games, kinds))
    if quick:
        todo = [p for k, p in enumerate(todo) if "robot" in p[0] or "selftest" in p[0] or k % 6 == 0]
    # the longest first, so nobody waits for one at the end
    todo.sort(key=lambda p: ("robot" not in p[0], "selftest" not in p[0], "scripts" not in p[0]))
    exe, began, bad, slow = binary(), time.time(), [], []
    with tempfile.TemporaryDirectory(prefix="baseline-bin-") as own, ThreadPoolExecutor(WORKERS) as pool:
        # a copy, so building meanwhile disturbs nothing
        exe = shutil.copy2(exe, os.path.join(own, "ffpr-reimped"))
        if args[0] == "record":
            os.makedirs(KEPT, exist_ok=True)
            shutil.copy2(exe, os.path.join(KEPT, "program"))
        for piece, out in zip(todo, pool.map(lambda p: play(exe, p), todo)):
            path = os.path.join(KEPT, piece[0] + ".zst")
            if out.endswith(b"TOO SLOW\n"):
                slow.append(piece[0])
            if args[0] == "record":
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "wb") as f:
                    f.write(zstd.compress(out))
            elif not os.path.exists(path):
                bad.append(f"{piece[0]}: not recorded")
            else:
                with open(path, "rb") as f:
                    was = zstd.decompress(f.read())
                if was != out:
                    bad.append(f"{piece[0]}: {first_difference(was, out)}")
    for b in bad[:40]:
        print("  " + b)
    for s in slow:
        print("  too slow: " + s)
    did = "recorded" if args[0] == "record" else f"{len(todo) - len(bad)} the same, {len(bad)} different"
    print(f"{len(todo)} pieces {did}, {time.time() - began:.0f} s")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
