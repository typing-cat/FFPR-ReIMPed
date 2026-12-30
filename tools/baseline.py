#!/usr/bin/env python3
"""Shows that tidying the code changed nothing (CODEREFERENCE.md, Changing code).

  python3 -I tools/baseline.py record           play everything with the program as it is and keep what it did
  python3 -I tools/baseline.py check [--quick | --spot]  play it again and compare; exit code 1 when anything differs
  python3 -I tools/baseline.py look OLD PIECE …  where the pictures of a program OLD and ours part, in every item of these pieces
                                                 (`ff2/scripts-003`), with both pictures side by side
  check says for each piece whether only pictures differ or what is done, too.
  The first two take games (1 to 6) and kinds (robot scripts maps fights selftest) to do only those.

What is kept, for each piece: the trace (scripts, flags, blows), each sound asked
for, and a checksum of every picture (FFPR_DIGEST). Runs count frames, never
seconds, and the dice start the same, so the same program always gives the
same output. --quick takes the robots and a sixth of the rest, --spot the self-tests
and every fortieth piece (a minute or two), for one small step.
Kept in reference/baseline (never in git), with the program that made it: to
see a difference, play the piece named with both. FFPR_BIN names the program,
FFPR_KEPT another folder (to compare with a program other than the last release's).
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
from lib import APP, binary, data, scripts, table, workers  # noqa: E402

KEPT = os.environ.get("FFPR_KEPT") or os.path.normpath(os.path.join(APP, "..", "reference", "baseline"))
KINDS = ("robot", "scripts", "maps", "fights", "selftest")
WORKERS = workers()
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


def look(old, names):
    """For each item (a scene, a map, a fight) the first picture that differs,
    counted from the item's own beginning. OLD must know FFPR_DIGEST=each."""
    into = os.path.join(KEPT, "look")
    os.makedirs(into, exist_ok=True)
    todo = [p for p in pieces([1, 2, 3, 4, 5, 6], KINDS) if p[0] in names]

    def items(out):
        got, now = {}, "start"
        for l in out.decode("utf-8", "replace").splitlines():
            if l.startswith("ITEM "):
                now = l[5:].strip()
            elif l.startswith("picture "):
                got.setdefault(now, []).append(l.split()[1:])
        return got

    def one(piece):
        name, n, orders, env, secs = piece
        each = {**env, "FFPR_DIGEST": "each"}
        a, b = (items(play(e, (name, n, orders, each, secs))) for e in (old, binary()))
        first, told = {}, []
        for i in a:
            for k, (x, y) in enumerate(zip(a[i], b.get(i, []))):
                if x[1] != y[1]:
                    first[i] = (x[0], y[0], k)
                    break
            else:
                if len(a[i]) != len(b.get(i, [])):
                    told.append(f"{name} {i}: same pictures, but {len(a[i])} against {len(b.get(i, []))}")
        if first:
            with tempfile.TemporaryDirectory(prefix="look-") as tmp:
                for side, e in enumerate((old, binary())):
                    d = os.path.join(tmp, str(side))
                    os.makedirs(d)
                    play(e, (name, n, orders, {**each, "FFPR_FRAMES": d + ":" + ",".join(f[side] for f in first.values())}, secs))
                for i, f in first.items():
                    p = os.path.join(into, f"{name}-{i}.png".replace("/", "-"))
                    pair = [os.path.join(tmp, str(s), f[s] + ".png") for s in (0, 1)]
                    # both pictures, and what differs between them
                    subprocess.run(["magick", *pair, "(", *pair, "-compose", "difference", "-composite", "-auto-level", ")", "+append", p], check=False)
                    told.append(f"{name} {i}: from picture {f[2]}   {p}")
        return told
    with ThreadPoolExecutor(WORKERS) as pool:
        for told in pool.map(one, todo):
            print("\n".join(told), flush=True)


def main():
    args = sys.argv[1:]
    if len(args) > 2 and args[0] == "look":
        return look(args[1], args[2:])
    if not args or args[0] not in ("record", "check"):
        sys.exit(__doc__)
    quick = "--quick" in args
    games = [int(a) for a in args if a.isdigit()] or [1, 2, 3, 4, 5, 6]
    kinds = [a for a in args if a in KINDS] or KINDS
    todo = list(pieces(games, kinds))
    if quick:
        todo = [p for k, p in enumerate(todo) if "robot" in p[0] or "selftest" in p[0] or k % 6 == 0]
    if "--spot" in args:
        todo = [p for k, p in enumerate(todo) if "selftest" in p[0] or k % 40 == 7]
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
                    deeds = [re.sub(rb"(?m)^frame .*\n", b"", o) for o in (was, out)]
                    what = "pictures only" if deeds[0] == deeds[1] else "deeds too, " + first_difference(*deeds)
                    bad.append(f"{piece[0]}: {what}; {first_difference(was, out)}")
    for b in bad[:40]:
        print("  " + b)
    if len(bad) > 40:
        print("  and " + " ".join(b.split(":")[0] for b in bad[40:]))
    for s in slow:
        print("  too slow: " + s)
    if bad:
        print(f"  {sum('pictures only' in b for b in bad)} of them in pictures only; in deeds too: " + " ".join(b.split(":")[0] for b in bad if "pictures only" not in b))
    did = "recorded" if args[0] == "record" else f"{len(todo) - len(bad)} the same, {len(bad)} different"
    print(f"{len(todo)} pieces {did}, {time.time() - began:.0f} s")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
