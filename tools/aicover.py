#!/usr/bin/env python3
"""Which lines of the monsters' scripts are ever carried out in ours: every
script fought once or more. What was reached is kept, so each run adds to it
and fights only for scripts that still miss something.

  python3 -I tools/aicover.py GAME WAY [SCRIPT_ID ...]   options: --secs S, --seed K
     stages  everyone taken down stage by stage      confused  the monsters confused, then berserk
     first   the parts one after another, the first standing first       last  the last first (each with time for what comes with time)
     moves   the party uses a move of every kind and element, and those the scripts name
     asked   what the missing tables ask for is brought about, over and over
     time    nobody falls for five minutes
     alone   one part is left standing for three minutes: the first, or with --seed K the Kth
     list    fights nothing: only the list
     new     forgets what was reached

Lists, script by script, the tables of moves that were never reached and the
question that leads to them. Not a bug by itself: many wait for an element, a
condition or a move the party never made here.
Writes reference/runs/ffN/ai-cover.txt (the list) and ai-cover.json (what was reached).
"""
import collections, json, os, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from runall import table

APP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get("FFPR_BIN", os.path.join(APP, "target/fast/ffpr-reimped"))
ASKS = ("Is", "Damaged", "Check")


def rest(frames):
    """Waits, and presses the messages away."""
    return [x for _ in range(frames // 150) for x in ("wait 150", "ok")]


def asked(n, scripts, lines, lacks, foes):
    """The orders that bring about what the missing tables of these scripts ask."""
    if not ABILITIES:
        for r in table(n, "ability"):
            if int(r["id"]) < 700 and r["battle_function_group_id"] != "0":
                ABILITIES.setdefault(("kind", r["type_id"]), r["id"])
                ABILITIES.setdefault(("element", r["attribute_id"]), r["id"])
        for r in table(n, "condition"):
            ABILITIES.setdefault(("type", r["condition_type"]), r["id"])
    out = []
    for s in scripts:
        ms = lines(s)
        for i in lacks(s):
            # the label the table stands under, and the questions leading there
            top = max([k for k in range(i) if ms[k]["label"]], default=0)
            for m in ms:
                iv, name = m["operands"]["iValues"], m["mnemonic"]
                if top not in iv[:5] and i not in iv[:5] or not iv[0]:
                    continue
                if name in ("IsRecevieAbility", "IsRecevieAbilitySystem"):
                    out.append([f"cast {iv[0]}"])
                elif name in ("IsReverseAttribute", "IsCounterTypeId") and ("element", str(iv[0])) in ABILITIES:
                    out.append([f"cast {ABILITIES['element', str(iv[0])]}"])
                elif name in ("IsCheckReceiveCommand", "IsReceiveCommand") and ("kind", str(iv[0])) in ABILITIES:
                    out.append([f"cast {ABILITIES['kind', str(iv[0])]}"])
                elif name == "IsCheckUnitStatus" and ("type", str(iv[1])) in ABILITIES:
                    out.append([f"mark {foes if iv[0] == 1 else 0} {ABILITIES['type', str(iv[1])]}"])
                elif name == "IsMyCondition":
                    out.append([f"mark {k} {iv[0]}" for k in range(foes)])
                elif name == "IsCheckHp" and iv[0]:
                    out.append([f"foehp {iv[0]}"])
    return ["undying 2", *rest(900)] + [x for _ in range(4 if len(out) < 8 else 2) for o in out for x in (*o, *rest(600))] + ["undying 1"]


ABILITIES = {}


def orders(way, party, places, seed):
    if way == "alone":
        keep = places[(seed - 1) % len(places)]
        return ["undying 2", *rest(900), *(f"fell {p}" for p in places if p != keep), *rest(10800), "undying 1"]
    if way == "time":
        return ["undying 2", *rest(18000), "undying 1"]
    if way == "stages":
        return [x for pc in (100, 75, 55, 40, 28, 18, 9, 3) for x in (f"foehp {pc}%", *rest(1200))]
    if way in ("first", "last"):
        there = places[::-1] if way == "last" else places
        return ["undying 2"] + rest(1800) + [x for p in there[:-1] for x in (f"fell {p}", *rest(2700))] + ["undying 1", "foehp 40%", *rest(900)]
    if way == "confused":
        return [x for c in (12, 70, 24) for u in (0, 1) for x in (f"mark {u} {c}", *rest(450))]
    moves = [1, 2, 3, 8, 9, 10, 40, 45, 54, 55, 56, 57, 66, 81, 132, 205, 206, 345, 41, 42, 43, 61, 99, 137, 124, 140, 164, 199, 218, 226, 242, 263]
    k = int(party) % len(moves)
    return [x for m in moves[k:] + moves[:k] for x in (f"cast {m}", "foehp 60%", *rest(300))]


def fight(n, party, seed, way, places, wanted):
    """The lines carried out in one fight, by script."""
    steps = ["strong", "undying", "auto 1", f"battle {party}", "await battle 600", *(wanted or orders(way, party, places, seed)), "foehp 1", "wait 900", "ok", "endbattle", "wait 200"]
    with tempfile.NamedTemporaryFile("w", suffix=".t") as f:
        f.write("\n".join(steps) + "\n")
        f.flush()
        env = dict(os.environ, FFPR_TOUR=f.name, FFPR_COVER="1", FFPR_SEED=str(seed))
        try:
            out = subprocess.run([BIN, "--play", str(n), "--at", "21:1" if n == 6 else "1:1"], env=env, capture_output=True, timeout=120).stderr
        except subprocess.TimeoutExpired as e:
            out = e.stderr or b""
    seen = collections.defaultdict(set)
    for l in out.decode(errors="replace").splitlines():
        if l.startswith("  lines "):
            k, rest = l[8:].split(" ", 1)
            seen[k].update(json.loads(rest))
    return seen


def main():
    args = sys.argv[1:]
    opt = {}
    while "--secs" in args or "--seed" in args:
        i = args.index("--secs" if "--secs" in args else "--seed")
        opt[args[i]] = int(args[i + 1])
        del args[i:i + 2]
    if not args:
        sys.exit(__doc__)
    n, way, only = int(args[0]), args[1] if len(args) > 1 else "list", set(args[2:])
    base = os.path.join(APP, "..", "reference", "runs", f"ff{n}", "ai-cover")
    seen = collections.defaultdict(set)
    if way != "new" and os.path.exists(base + ".json"):
        seen.update({k: set(v) for k, v in json.load(open(base + ".json")).items()})
    lines = lambda k: json.load(open(os.path.join(APP, "gamedata", f"ff{n}", "ai", names[k] + ".json")))["Mnemonics"]
    def missing(k):
        """The tables never reached, and the first move of each label without one."""
        out, bare = [], False
        for i, m in enumerate(lines(k)):
            name = m["mnemonic"]
            if name == "StartTable" or bare and "Act" in name and not name.startswith("Is"):
                bare = False
                if i not in seen[k]:
                    out.append(i)
            elif m["label"]:
                bare = True
        return out

    lacks = missing
    monsters = {r["id"]: r for r in table(n, "monster")}
    names = {r["id"]: r["script_name"].lower() for r in table(n, "monster_ai_script")}
    uses = {r["id"]: {monsters[r[f"monster{k}"]]["script_id"] for k in range(1, 10) if r.get(f"monster{k}", "0") != "0"} for r in table(n, "monster_party")}
    where = {r["id"]: [k for k in range(1, 10) if r.get(f"monster{k}", "0") != "0"] for r in table(n, "monster_party")}
    own = {r["id"]: r.get("script_name", "0") != "0" for r in table(n, "monster_party")}
    want = set().union(*uses.values())
    want = {w for w in want if w in names and (not only or w in only)}
    # fights with a script of their own first: that is where the bosses are
    left, chosen = set() if way in ("list", "new") else {w for w in want if lacks(w)}, []
    short = set(left)
    while left:
        p = max(uses, key=lambda p: (len(uses[p] & left) + 0.5 * own[p] * bool(uses[p] & left), -int(p)))
        chosen.append(p)
        left -= uses[p]
    t, done = time.time(), 0
    with ThreadPoolExecutor(max(1, (os.cpu_count() or 2) - 4)) as pool:
        def one(p):
            return None if time.time() - t > opt.get("--secs", 540) else fight(n, p, opt.get("--seed", 1), way, where[p], asked(n, uses[p] & short, lines, missing, len(where[p])) if way == "asked" else None)
        for r in pool.map(one, chosen):
            done += r is not None
            for k, v in (r or {}).items():
                seen[k] |= v
    json.dump({k: sorted(v) for k, v in seen.items()}, open(base + ".json", "w"))
    out, kinds = [], collections.Counter()
    for k in sorted(want, key=int):
        ms = lines(k)
        if not seen[k]:
            out.append(f"{k} {names[k]}: never ran")
            continue
        for i in missing(k):
            by = [(j, q) for j, q in enumerate(ms) if q["mnemonic"] not in ("Act", "LoopAct") and i - 3 <= (q["operands"]["iValues"] or [0])[0] <= i or q["mnemonic"].startswith(ASKS) and any(i - 3 <= v <= i for v in q["operands"]["iValues"][1:4])]
            by = [(j, q) for j, q in by if j != i][:2]
            asks = " / ".join(f"{q['mnemonic']} {q['operands']['iValues'][:4]}{'' if j in seen[k] else ' (not reached either)'}" for j, q in by) or "falls through"
            kinds[asks.split(" ")[0]] += 1
            out.append(f"{k} {names[k]} line {i}: {asks}")
    name = base + ".txt"
    open(name, "w").write("\n".join(out) + "\n")
    print(f"{len(want)} scripts in {len(chosen)} fights ({done} fought): {len(out)} tables never reached", dict(kinds.most_common(12)))
    print(os.path.normpath(name))


if __name__ == "__main__":
    main()
