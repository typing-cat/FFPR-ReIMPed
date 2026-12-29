#!/usr/bin/env python3
"""System 12 (docs/INTERACTIONS.md): plays what lies where two systems meet, and
lists what is never right (`src/base/watch.rs` looks at every picture).

  python3 -I tools/interact.py GAME CHECK [ITEM ...]

  deeds       A, B  each opening x form of the party x kind of move, both sides
  commands    C     the commands each hero is offered, against the data
  states      D     each condition on a hero and on a monster, over natural turns: a table to read
  words       E     each move with several effects, on foes that live, fall, are undead or a boss, and on heroes
  turns       F,G,H every formation's own turns
  buttons     B,C   every kind of command, by buttons pressed at random while everyone else goes on: nothing may hang or be lost
  lists       H     foes that share a name: one line or several
  leaving     K     every scene in which someone leaves, with that one in front: who leads then, and as whom
  walk        I     walking and running, on foot and in armor
  things      J     every map, stood beside its things; every save point
  scenes      K     every scene by itself, with the party of its own
  story       K,L   the story from its start, by the robot (--frames N, default 400000)
  parts       K,L   each part of the story from a set state, by the robot (--secs S for each, default 250)
  after       L     what a fight leaves behind

Options: --part K/N, --secs S (default 55), as in runall.py. Writes
reference/runs/ffN/interact-CHECK[-K].txt. The checks that ask for FFVI's own
rows (deeds, states, commands, walk, after) are written for VI only (`buttons` too).
"""
import functools
import os
import re
import sys
import time
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import runall  # noqa: E402
from lib import RUNS, binary, data, scripts, table, tour  # noqa: E402

import glob  # noqa: E402
import json  # noqa: E402

FOUR = ["party 1:40 5:40 6:40 3:40", "strong"]
OUT = ["endbattle", "wait 30", "until walk 1200"]
ROOM = "21:1"
HEROES = ("??????", "Terra", "Edgar", "Sabin", "Cyan")
FIRST = "Guard"         # monster 1
#   openings: 1 normal, 2 back attack, 3 surrounded, 4 side attack, 5 first strike
OPENINGS = {1: "normal", 2: "back", 3: "pincer", 4: "side", 5: "first"}
FORMS = {
    "foot": FOUR,
    "back-row": FOUR + ["row 1 back", "row 5 back"],
    "armor": ["party 1:40 31:40 32:40", "strong", "armor 6"],
    "alone": ["party 6:40", "strong"],
    "imp": FOUR,
    "trance": FOUR,
    "fallen": FOUR,
    "armor-fallen": ["party 1:40 31:40 32:40", "strong", "armor 6"],
}


def six(n):
    if n != 6:
        sys.exit("this check knows FFVI's rows only")


def moves(n):
    """One move for each kind and reach that a hero may make (Sketch, 611, has its own way: do-sketch)."""
    got = {}
    for r in table(n, "ability"):
        k = (r["type_id"], r["battle_renge_id"])
        if r["type_id"] not in ("34", "35", "3", "637", "639", "40", "41", "611") and r["battle_effect_asset_id"] not in ("0", ""):
            got.setdefault(k, r["id"])
    return list(got.values())


def deeds(n):
    six(n)
    by = defaultdict(list)
    for r in table(n, "monster_party"):
        foes = [k for k in range(1, 10) if r.get(f"monster{k}") not in ("0", "", None)]
        for o in OPENINGS:
            if r.get(f"battle_pattern{o}") == "1" and len(foes) >= (2 if o == 3 else 1) and r["script_name"] in ("", "None"):
                by[o].append((len(foes), r["id"]))
    all_moves = moves(n)
    items = {}
    for o, name in OPENINGS.items():
        for form, setup in FORMS.items():
            some = ["1", "218", "219", "220", "221", "222", "223", "224", "225", "31", "36"] if form == "armor" else all_moves if form == "foot" else ["1", "31", "36", "45", "8"]
            where = sorted(by[o])[len(by[o]) // 2:][:1] or sorted(by[o if o == 3 else 1])[-1:] or [(2, "2")]
            for part in range(0, len(some), 4):
                do = []
                for m in some[part:part + 4]:
                    do += [f"act {m} h1 f1", "wait 330", f"act {m} h2 f2", "wait 330"] if form != "alone" else [f"act {m} h1 f1", "wait 330"]
                on = {"imp": ["cond h1 13", "cond h2 13"], "trance": ["cond h1 56"], "fallen": ["cond h3 5"], "armor-fallen": ["cond h3 5"]}.get(form, [])
                items[f"{name}/{form}/{part // 4 + 1}"] = ["until walk 1200", *setup, "undying", f"opening {o}", f"battle {where[0][1]}", "await battle 600", "wait 240", *on, "wait 60", *do, "act 1 f1 h1", "wait 330", "act 1 f2 h2", "wait 330", *OUT]
    return items


def states(n):
    six(n)
    items = {}
    for r in table(n, "condition"):
        c = int(r["id"])
        if not 1 <= c <= 100:
            continue
        for who in ("h1", "f1"):
            items[f"{c}/{who}"] = ["until walk 1200", *FOUR, "undying", "auto 1", "foes 2 1 -40 0 4 40 30 4 0 -30", "battle 2", "await battle 600", "wait 200", "say SET", f"cond {who} {c}", "wait 1200", "state", *OUT]
    return items


def words(n):
    fg = {r["id"]: r for r in table(n, "function_group")} if n == 6 else {}
    items = {}
    for r in table(n, "ability"):
        f = fg.get(r["battle_function_group_id"], {})
        several = sum(f.get(f"function{k}_id", "0") not in ("0", "") for k in (1, 2, 3)) > 1
        if r["type_id"] in ("34", "35") or not (several or r["condition_group_id"] != "0"):
            continue
        a = r["id"]
        items[a] = ["until walk 1200", *FOUR, "undying", "battle 2", "await battle 600", "wait 200", "still 1",
                    f"act {a} h1 f1", "wait 330", f"act {a} h1 h2", "wait 330", "foehp 1", f"act {a} h1 f1", "wait 330", "still 0", *OUT]
    return items


def turns(n):
    items = {}
    for r in table(n, "monster_party"):
        items[r["id"]] = ["until walk 1200", *(FOUR if n == 6 else ["strong"]), "undying", f"battle {r['id']}", "await battle 600", "wait 1500", *OUT]
    return items


def walk(n):
    six(n)
    items = {}
    for form in ("foot", "armor"):
        for room, start in (("21", "21 1"), ("3", "3 1")):
            for run in ("", "back+"):
                do = [x for d in ("up", "down", "left", "right") * 2 for x in (f"hold {run}{d} 60", "wait 62")]
                items[f"{form}/{room}/{'run' if run else 'walk'}"] = ["until walk 1200", *FORMS[form], "nofight", f"goto {start}", "wait 30", *do]
    return items


def objects(n, name):
    for f in glob.glob(data(n, "map", "*", name.lower(), "entity_default.json")) + glob.glob(data(n, "map", "*", name, "entity_default.json")):
        with open(f, encoding="utf-8") as h:
            for l in json.load(h).get("layers", []):
                for o in l.get("objects", []):
                    p = {q["name"]: q["value"] for q in o.get("properties", [])}
                    yield int(p.get("object_type", 0) or 0), int(o["x"]) // 16, int(o["y"]) // 16 - (1 if "gid" in o else 0), p
        return


def things(n):
    items = {}
    for r in table(n, "map"):
        if r["map_name"] in ("", "None"):
            continue
        spots, saves = [], []
        for kind, x, y, _ in objects(n, r["map_name"]):
            if kind == 9:
                saves.append((x, y))
            elif kind in (0, 2, 3, 4):
                continue
            if not any(abs(x - a) < 8 and abs(y - b) < 6 for a, b in spots):
                spots.append((x, y))
        do = ["nofight"]
        for x, y in spots[:12]:
            do += [f"gotocell {r['id']} {x} {y + 1}", "wait 280"]
        for x, y in saves:
            do += [f"gotocell {r['id']} {x} {y}", "wait 20", "level", "say SAVEPOINT", "state"]
        if len(do) > 1:
            items[r["id"]] = do
    return items


def scenes(n):
    """Each scene on its own map, from the tile that begins it if there is one."""
    ids, items = {}, {}
    for r in table(n, "map"):
        ids.setdefault(r["map_name"].lower(), r["id"])
    names = {r["id"]: r["script_name"] for r in table(n, "script")}
    where = {}
    for name in ids:
        for kind, x, y, p in objects(n, name):
            where.setdefault((name, names.get(str(p.get("script_id", 0)))), (x, y))
    for b, f in scripts(n):
        if b.startswith("sc_b_"):
            continue
        name = os.path.basename(os.path.dirname(f)).lower()
        go = []
        if name in ids:
            x, y = where.get((name, b)) or next(((x, y) for kind, x, y, _ in objects(n, name) if kind == 3), None) or next(((x, y) for _, x, y, _ in objects(n, name)), (8, 8))
            go = [f"gotocell {ids[name]} {x} {y}", "wait 60"]
        items[b] = ["strong", "undying", "auto 1", "frail", *go, f"script {b}", "wait 2", "until walk 12000", "wait 200", "where"]
    return items


def after(n):
    six(n)
    items = {}
    # every lasting state, a party that is hurt, in armor, in other rows
    for c in range(1, 101):
        items[f"cond-{c}"] = ["until walk 1200", *FOUR, "undying", "say BEFORE", "state", "battle 2", "await battle 600", "wait 200", f"cond h2 {c}", "wait 90", "endbattle", "wait 60", "until walk 1200", "say BEHIND", "state", "battle 2", "await battle 600", "wait 200", *OUT]
    items["armor"] = ["until walk 1200", *FORMS["armor"], "say BEFORE", "state", "battle 2", "await battle 600", "wait 100", "endbattle", "wait 60", "until walk 1200", "say BEHIND", "state", "wait 60"]
    return items


def buttons(n):
    """Four heroes at a time, by random buttons, in Wait and in Active; then
    everyone is left to fight by themselves, and the fight must come to its end."""
    import random
    six(n)
    groups = {"armor": ["party 1:40 31:40 32:40", "armor 6"], "tools": ["party 5:40 6:40 3:40 1:40"], "gambler": ["party 10:40 4:40 8:40 9:40"], "wild": ["party 12:40 11:40 13:40 14:40"], "mimic": ["party 7:40 2:40 5:40 1:40"]}
    knows = [f"learn {a} {w}" for w in range(4) for a in (5, 6, 7, 21, 40, 45, 50)] + [f"learn {a} {w}" for w in range(4) for a in (*range(88, 116), *range(164, 172))]
    things = [f"item {i} 9" for i in (2, 3, 8, 22, *range(31, 39), 94, 159, 160)] + [f"beaten {m}" for m in (1, 2, 3, 9, 20, 78, 83, 90)]
    keys = ["ok"] * 9 + ["down"] * 4 + ["right"] * 3 + ["up"] * 2 + ["left"] * 2 + ["back"] * 3 + ["lt", "rt", "x"]
    out = {}
    for g, who in groups.items():
        for k in range(6):
            r = random.Random(f"{g}{k}")
            press = []
            for _ in range(220):
                press += [r.choice(keys), f"wait {r.choice((3, 8, 8, 15, 30, 60))}"]
            out[f"{g}/{k + 1}"] = ["until walk 1200", *who, "strong", "trance", *knows, *things, "esper 1", *([f"relic {(118, 119, 114, 99)[k % 4]}"] if k % 3 else []),
                                   f"set active {k % 2}", f"opening {k % 6}", "undying 2", f"battle {(475, 441, 3407, 20, 450, 436)[k]}", "await battle 900", *press,
                                   *["back", "wait 12"] * 5, "say LEFT", "undying 1", "frail", "auto 1", "until walk 9000", "auto 0", "say OVER"]
    return out


def leaving(n):
    """Every scene in which someone leaves the party, with that one in front:
    whoever leads afterwards must be seen, and as themselves."""
    said = {}
    for f in ("system", "story_cha", "story_mes"):
        for l in open(data(n, "message", f + "_ja.txt"), encoding="utf-8"):
            k, _, v = l.rstrip("\n").partition("\t")
            said.setdefault(k, v.strip())
    names = [(said.get(r["mes_id_name"], ""), r["id"]) for r in table(n, "character_status")]
    names += [(said.get(r["mes_id_name"], ""), r["character_id"]) for r in table(n, "character_default_name")]
    names = sorted({(a, b) for a, b in names if a and "?" not in a}, key=lambda x: -len(x[0]))
    out = {}
    for b, f in scripts(n):
        with open(f, encoding="utf-8") as h:
            ops = json.load(h).get("Mnemonics", [])
        gone = []
        for x in ops:
            t = " ".join(v for v in (x.get("operands") or {}).get("sValues", []) if v)
            if x["mnemonic"] == "SysCall" and ("離脱" in t or "控えに移動" in t) and "同行者" not in t:
                gone += [c for a, c in names if a in t][:1]
        gone = list(dict.fromkeys(gone))
        if gone:
            party = gone[:3] + [c for c in ("1", "2", "3", "4", "5", "6") if c not in gone][:max(1, 4 - len(gone))]
            out[b] = ["until walk 1200", "undying", "auto 1", "frail", "strong", "party " + " ".join(c + ":30" for c in party), f"script {b}", "wait 2", "until walk 9000", "wait 60", "where"]
    return out


CHECKS = {"leaving": leaving, "buttons": buttons, "deeds": deeds, "states": states, "words": words, "turns": turns, "walk": walk, "things": things, "scenes": scenes, "after": after}


def commands(n):
    """What `character_status` and `command.release_type` say, against what is offered."""
    six(n)
    cmd = {r["id"]: r for r in table(n, "command")}
    who = {r["id"]: [r[f"command_id{k}"] for k in range(1, 7) if r[f"command_id{k}"] != "0"] for r in table(n, "character_status")}
    form = {"foot": None, "armor": "53", "trance": "56"}
    items = {}
    for c, own in who.items():
        if not own or c == "14":     # (Umaro fights by himself)
            continue
        for f in form:
            if f == "trance" and c != "1":
                continue
            items[f"{c}/{f}"] = ["until walk 1200", f"party {c}:40", "strong", "trance", *(["armor 6"] if f == "armor" else []), "battle 2", "await battle 600", *(["wait 100", "cond h1 56"] if f == "trance" else []), "until command 900", "wait 30", *OUT]

    def wants(c, f):
        out = []
        for i in who[c]:
            r = cmd[i]
            t, v = r["release_type"], (r["release_value1"], r["release_value2"])
            if t == "3" and form[f] != v[0] or t == "5" and form[f] in v and form[f]:
                continue
            out.append(int(i))
        if (c, f) == ("1", "foot"):     # Trance (8) is learnt, not in her row; it stands second
            out.insert(1, 8)
        return out

    def judge(i, lines):
        c, f = i.split("/")
        got = [json.loads(l.split(" ", 2)[2]) for l in (x.strip() for x in lines) if l.startswith("offers " + c + " ")]
        want = wants(c, f)
        if not got:
            yield "nothing was offered"
        elif got[-1] != want:
            yield f"offers {got[-1]}, the data says {want}"
    return items, judge


@functools.cache
def names_of(n):
    return {b for b, _ in scripts(n)}


def told(kind, i, lines):
    """What the watcher and the program said about an item."""
    for l in lines:
        l = l.strip()
        if l.startswith("odd "):
            yield re.sub(r"\+-?[\d.]+,", "+n,", l[4:])
    # (some of the original's own scenes lead to scripts it doesn't have: named apart)
    known = names_of(GAME)
    for p in runall.problems(lines):
        gone = re.fullmatch(r"script (\S+) is missing", p)
        # (many maps have no set-up script of their own)
        if gone and gone[1] not in known and gone[1].startswith("sc_map_"):
            continue
        yield p if not gone or gone[1] in known else f"script {gone[1]} is in neither the files nor the data's list"
    if kind == "buttons" and "OVER" not in [l.strip() for l in lines]:
        yield "the fight never came to its end"
    if kind == "leaving":
        for l in lines:
            if l.startswith("at ") and not l.endswith("their own"):
                yield "the leader wears " + l.split("wears ")[-1]
    if kind == "things":
        at = [k for k, l in enumerate(lines) if l == "SAVEPOINT"]
        for k in at:
            if not any("saves true" in l for l in lines[k:k + 12]):
                yield "on a save point, Save stays shut"


def confused(i, lines):
    """A confused monster's blows go to its own side (the first foe is another kind than the rest)."""
    if i != "12/f1" or "SET" not in lines:
        return
    blows = [m for m in (re.match(r"\s+blow (.+) on (.+): ", l) for l in lines[lines.index("SET") + 1:]) if m]
    foes = {m[1] for m in blows} - set(HEROES)
    for m in blows:
        if m[1] == FIRST and m[2] not in foes | {FIRST}:
            yield f"a confused monster strikes {m[2]}"
            return


def row_states(i, lines):
    """How often the one with the condition moved, and at whom."""
    on = lines[lines.index("SET") + 1:] if "SET" in lines else []
    deeds = [l.strip() for l in on if re.match(r"\s+(blow|move) ", l)]
    return f"{i}: {len(deeds)} deeds; " + "; ".join(f"{k} x{v}" for k, v in Counter(re.sub(r"[\d.]+ (?=\S+ \(place)|\(.*?\)|vars.*|: .*", "", d) for d in deeds).most_common(8))


def lists(n):
    names = {r["id"]: r["mes_id_name"] for r in table(n, "monster")}
    seen = set()
    for r in table(n, "monster_party"):
        by = defaultdict(set)
        for k in range(1, 10):
            m = r.get(f"monster{k}")
            if m in names:
                by[names[m]].add(m)
        for name, ms in by.items():
            if len(ms) > 1:
                seen.add((name, tuple(sorted(ms, key=int))))
    for name, ms in sorted(seen):
        print(f"  {name}: monsters {', '.join(ms)} fight side by side: compare `one_foe` in src/data/ways.rs")


# Where the robot starts each part of FFVI: the flags up to there, who is with it, where.
# (the tower's last floors and the ending: `story`, from the opening)
SOUTH = [f"join {k}" for k in (3, 7, 11, 12)]
ALL = [f"join {k}" for k in (3, 6, 7, 8, 9, 10, 11, 12)]
PARTS = {
    "narshe": ["goto 611 1"],
    "sabin": ["upto 90", "party 5:18", "goto 350 1"],
    "narshe-battle": ["upto 135", "party 1:15 2:15 5:15 6:15", "join 3", "join 12", "join 7", "leave 31", "leave 32", "script sc_e_0256"],
    "zozo": ["upto 147", "party 2:30 5:30 6:30 12:30", "goto 383 12"],
    "vector": ["upto 178", "party 7:40 2:40 5:40 6:40", *SOUTH[:1], *SOUTH[2:], "goto 143 1"],
    "factory": ["upto 183", "party 7:40 2:40 5:40 6:40", *SOUTH[:1], *SOUTH[2:], "goto 398 1"],
    "sealed-gate": ["upto 216", "party 1:42 2:40 5:40 6:40", *SOUTH, "goto 162 1"],
    "thamasa": ["upto 226", "party 1:42 2:40 5:40 6:40", "goto 119 1"],
    "continent": ["upto 290", "setflag 2 31 1", "party 1:34 2:34 5:34", *ALL, "gotocell 431 71 33"],
    "ruin": ["upto 332", "party 7:42 6:42 5:42", "goto 448 1"],
    "falcon": ["upto 371", "party 7:50 6:50 5:50 11:50", "setflag 6 136 1", "goto 266 1"],
    "airship": ["upto 470", "party 1:60 2:60 5:60 6:60", *ALL, "gotocell 2 140 205", "ship 2 2 140 205"],
    "tower": ["upto 339", "setflag 3 45 1", *ALL, "join 1", "join 2", "join 5", "slot 1 7 6 5 1", "slot 2 2 3 11 12", "slot 3 8 9", "party 7:55 6:55 5:55 1:55", "goto 455 1"],
}


GAME = 6


def main():
    global GAME
    args, opt = sys.argv[1:], {}
    for k in ("--part", "--secs", "--frames"):
        if k in args:
            j = args.index(k)
            opt[k] = args[j + 1]
            del args[j:j + 2]
    if len(args) < 2 or args[1] not in (*CHECKS, "commands", "lists", "story", "parts"):
        sys.exit(__doc__)
    n, kind, only = int(args[0]), args[1], args[2:]
    GAME = n
    binary()
    os.environ.setdefault("FFPR_WATCH", "1")
    if kind == "lists":
        return lists(n)
    secs = float(opt.get("--secs", 55))
    tag, judge = "", None
    if kind == "parts":
        six(n)
        items = [i for i in PARTS if not only or i in only]
        limit = opt.get("--secs", "250")

        def stretch(i):
            # (stopped by `timeout`, so that what it wrote until then is kept)
            _, out = tour(n, ["until walk 1200", *PARTS[i], "wait 60", "story 9000000"], ROOM, timeout=float(limit),
                          env={"FFPR_TRACE": "1", "FFPR_PATIENCE": os.environ.get("FFPR_PATIENCE", "2500")})
            with open(os.path.join(RUNS, f"ff{n}", f"part-{i}.txt"), "w", encoding="utf-8") as f:
                f.write(out)
            return i, out.splitlines(), True
        with ThreadPoolExecutor(5) as ex:       # (each takes up to 1 GB)
            res = list(ex.map(stretch, items))
        flags = {i: sorted({m[1] for l in ls for m in re.finditer(r"flags .*?\+(1:\d+)", l)}, key=lambda t: int(t[2:])) for i, ls, _ in res}
        for i, ls, _ in res:
            print(f"  {i}: {sum('] map' in l for l in ls)} maps, story flags {' '.join(flags[i][-3:]) or 'none'}, {next((l for l in ls if 'STOPPED' in l), 'played on' if sum('] map' in l for l in ls) > 3 else 'WENT NOWHERE')[:150]}")
    elif kind == "story":
        frames = opt.get("--frames", "400000")
        seeds = only or ["1", "2", "3"]

        def play(seed):
            _, out = tour(n, [], None, timeout=float(opt.get("--secs", 590)), env={"FFPR_TOUR": "", "FFPR_STORY": frames, "FFPR_SEED": seed, "FFPR_TRACE": "1"})
            return seed, out.splitlines()
        with ThreadPoolExecutor(3) as ex:
            res = [(s, ls, True) for s, ls in ex.map(play, seeds)]
        items = seeds
    else:
        items, judge = commands(n) if kind == "commands" else (CHECKS[kind](n), None)
        plans = items
        items = [i for i in items if not only or i in only]
        if "--part" in opt:
            k, m = map(int, opt["--part"].split("/"))
            items, tag = items[k - 1::m], f"-{k}"
        end = time.time() + secs
        start = ROOM if n == 6 else runall.START
        size = 6 if kind in ("things", "scenes") else 1
        chunks = [items[j:j + size] for j in range(0, len(items), size)]
        with ThreadPoolExecutor(runall.WORKERS) as ex:
            res = [r for rs in ex.map(lambda c: list(runall.run(n, c, lambda i: ["anew", *plans[i]], end, 120, start)), chunks) for r in rs]
    os.makedirs(os.path.join(RUNS, f"ff{n}"), exist_ok=True)
    path = os.path.join(RUNS, f"ff{n}", f"interact-{kind}{tag}.txt")
    count, bad, done = Counter(), 0, set()
    example = {}
    with open(path, "w", encoding="utf-8") as f:
        for i, lines, _ in res:
            done.add(i)
            if kind == "states":
                f.write(row_states(i, lines) + "\n")
                lines = [*lines, *("no end: " + w for w in confused(i, lines))]
            if kind == "after":
                st = [l for l in lines if l.startswith("state ")]
                half = len(st) // 2
                f.write(f"{i}: " + " | ".join(b for a, b in zip(st[:half], st[half:]) if a != b) + "\n")
            what = list(dict.fromkeys([*told(kind, i, lines), *(judge(i, lines) if judge else ())]))
            bad += bool(what)
            f.write(f"{i}: {'; '.join(what) or 'ok'}\n")
            for w in what:
                k = re.sub(r"\d[\d.,-]*", "#", w)[:110]
                count[k] += 1
                example.setdefault(k, i)
        for i in items:
            if i not in done:
                f.write(f"{i}: not reached\n")
    print(f"FF{n} {kind}{tag}: {len(done) - bad} fine, {bad} with findings, {len(items) - len(done)} not reached   {path}")
    for w, k in count.most_common(25):
        print(f"  {k:4}  {w}   (e.g. {example[w]})")


if __name__ == "__main__":
    main()
