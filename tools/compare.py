#!/usr/bin/env python3
"""Lays a frame log of ours beside one of the original game and says, check by
check, whether they agree, in numbers (no pictures are looked at).

  python3 -I tools/compare.py ORIGINAL.jsonl OURS.jsonl

ORIGINAL comes from the original's logger (tools/original, `rec on` /
`rec off` in drive.sh; only what changed is written, so the state is rebuilt
frame by frame). OURS comes from the tour order `log FILE` (every frame
written in full). Both use the same line kinds: f (a frame), spr (a figure on
the map), and for battles the original's mesh/fx lines against our body/fx.

Measures: the field is compared in map dots, a battle in our low-resolution
dots; the original's battle camera is 384x216 with its middle at 192,108,
ours 320 wide with its middle at 160,116, so x-32 and y+8 (y from the top).

Checks (each prints PASS, FAIL or SKIP with the numbers):
  first-alpha    figures are fully solid the first frame they show (#55)
  armors         as many machines show at once in both (#56)
  walk-cycle     the walking pictures follow the same order (#57)
  walk-step      seconds each walking picture shows (#57)
  rider          the rider's top above the machine's, standing (#58)
  homes          where the party's machines stand in battle (#58)
  rider-front    in battle the rider is drawn over its machine, cut (#58)
  foes           the monsters' feet in battle (#62)
  beam           where a Magitek beam starts, from the firing machine (#61)
  walk-up        where the firing machine stops before its target (#61)
  people         who stands around the hero as the log ends: as many, each
                 within a tile (people wander)
  party          where the heroes stand in battle, their feet
  feet           many fights in one log: every monster's foot, fight by fight
  rests          every spot where a hero stands still for a second in one
                 battle log is one where somebody stops in the other: scenes
                 that move people about
  tunes          which tunes and which sounds of a place begin, one after
                 the other, in the same channels
  sounds         the same of every other sound
  picture        screenshots taken at the same step look alike, block by
                 block (tools/sidebyside.py gives these; windows, minimap
                 and button hints are left out)
  on-target      where a part laid on a hero in armor stands: Slime's mud
                 figure from its target machine's foot (#65)
"""
import difflib
import json
import math
import re
import subprocess
import sys
import threading
from collections import Counter
from compression import zstd


def read(path):
    """A log as text lines; recordings are kept packed (.zst)."""
    return zstd.open(path, "rt", encoding="utf-8") if path.endswith(".zst") else open(path, encoding="utf-8")


def frames(path):
    """Yields (time, {id: line}) per frame, the state rebuilt from changes."""
    state, t, full = {}, None, False
    with read(path) as f:
        for raw in f:
            try:
                o = json.loads(raw)
            except ValueError:
                continue
            k = o.get("k")
            if k == "f":
                if t is not None:
                    yield t, state
                t = o.get("gt", 0.0)
                # our log writes every frame whole; the original only changes
                if "fade" in o:
                    state = {}
                    full = True
            elif k == "gone":
                state.pop(o.get("id"), None)
            elif k in ("spr", "mesh", "fx", "body"):
                key = o.get("id") if not full else (k, o.get("id"), o.get("path"), o.get("side"), o.get("slot"), o.get("name"), len(state))
                state[key] = o
    if t is not None:
        yield t, state


def ours_log(path):
    with read(path) as f:
        first = f.readline()
    return '"fade"' in first or '"script"' in first


def visible(o):
    p = o.get("pos") or [0, 0]
    return abs(p[0]) < 10000 and abs(p[1]) < 10000 and o.get("col", "ffffffff")[-2:] != "00"


def name(o):
    return (o.get("sprite") or o.get("tex") or "").replace("(Clone)", "")


# --- the original's pieces --------------------------------------------------
def o_armor(o):
    p = o.get("path", "")
    return o.get("k") == "spr" and p.endswith("VisualInstanceHead") and "RideOn" not in p and "Minimap" not in p and (o.get("rect") or [0, 0, 0, 0])[3] == 40


def o_rider(o):
    return o.get("k") == "spr" and "RideOnCharacterVisual" in o.get("path", "")


def o_figure(o):
    p = o.get("path", "")
    return o.get("k") == "spr" and p.endswith("VisualInstanceHead") and "Minimap" not in p and "OverlayVisual" not in p and "RideOnCharacterVisual" not in p   # a mount and its rider are one


def u_armor(o):
    return o.get("k") == "spr" and o.get("path", "").endswith("/armor")


def u_rider(o):
    return o.get("k") == "spr" and o.get("path", "").endswith("/rider")


def u_figure(o):
    return o.get("k") == "spr"


def bat(o):
    """The original's battle rectangle in our dots."""
    x, y, w, h = o["scr"]
    return (x - 32, y - _kept.top + 8, w, h)


_kept = threading.local()          # several cases are compared at once


def report(check, ok, detail):
    word = "SKIP" if ok is None else ("PASS" if ok else "FAIL")
    _kept.results.append((check, word, detail))


def first_alpha(orig, ours):
    def firsts(fr, pick):
        seen, bad = set(), []
        for t, st in fr:
            for k, o in st.items():
                if pick(o) and visible_any(o) and o.get("id") not in seen:
                    seen.add(o.get("id"))
                    if not o.get("col", "ffffffff").endswith("ff"):
                        bad.append((o.get("id"), o.get("col")))
        return seen, bad

    so, bo = firsts(frames(orig), o_figure)
    su, bu = firsts(frames(ours), u_figure)
    if not so or not su:
        return report("first-alpha", None, "no figures in one log")
    report("first-alpha", not bu and not bo, f"original {len(so)} figures, {len(bo)} not solid at first; ours {len(su)}, {len(bu)} not solid {bu[:3]}")


def visible_any(o):
    p = o.get("pos") or [0, 0]
    return abs(p[0]) < 10000 and abs(p[1]) < 10000


def armors(orig, ours):
    # machines standing in one spot count once (followers hidden in the leader)
    mo = max((len({tuple(o["scr"][:2]) for o in st.values() if o_armor(o) and visible_any(o)}) for _, st in frames(orig)), default=0)
    mu = max((len({tuple(o["scr"][:2]) for o in st.values() if u_armor(o)}) for _, st in frames(ours)), default=0)
    if mo == 0:
        return report("armors", None, "no machines in the original's log")
    report("armors", mo == mu, f"most machines at once: original {mo}, ours {mu}")


def walk(fr, pick):
    """Picture changes of moving machines: names in order, seconds each."""
    seqs, secs = [], []
    last = {}
    for t, st in fr:
        for o in st.values():
            if not pick(o):
                continue
            i = o.get("id")
            n, p = name(o), o.get("pos")[:2]
            if i in last and last[i][0] != n:
                moved = p != last[i][1]
                if moved:
                    seqs.append((i, n))
                    secs.append(t - last[i][2])
                last[i] = (n, p, t)
            elif i not in last:
                last[i] = (n, p, t)
            else:
                last[i] = (last[i][0], p, last[i][2])
    return seqs, secs


def cycle(seqs):
    """The walking pictures' repeating order, from the longest-walking
    figure: the period most pictures agree with, in its first rotation."""
    by = {}
    for i, n in seqs:
        v = by.setdefault(i, [])
        if not v or v[-1] != n:
            v.append(n)
    best = max(by.values(), key=len, default=[])
    # one way of walking: the pictures of the way walked most
    ways = {}
    for n in best:
        ways[n.split("_")[0]] = ways.get(n.split("_")[0], 0) + 1
    if ways:
        way = max(ways, key=ways.get)
        best = [n for n in best if n.split("_")[0] == way]
        best = [n for j, n in enumerate(best) if j == 0 or best[j - 1] != n]
    scores = []
    for k in range(2, 9):
        pairs = [(best[j], best[j + k]) for j in range(len(best) - k)]
        if len(pairs) >= k:
            scores.append((sum(a == b for a, b in pairs) / len(pairs), -k, k))
    if not scores:
        return best
    agree, _, k = max(scores)
    if agree < 0.6:
        return best[:8]
    windows = {}
    for j in range(len(best) - k + 1):
        w = tuple(best[j:j + k])
        windows[w] = windows.get(w, 0) + 1
    run = list(max(windows, key=windows.get))
    r = min(range(k), key=lambda q: run[q:] + run[:q])
    return run[r:] + run[:r]


def walk_checks(orig, ours):
    so, do = walk(frames(orig), o_armor)
    su, du = walk(frames(ours), u_armor)
    if not so or not su:
        report("walk-cycle", None, "no walking machine in one log")
        return report("walk-step", None, "")
    co, cu = cycle(so), cycle(su)
    report("walk-cycle", co == cu, f"original {co}, ours {cu}")
    mo, mu = sorted(do)[len(do) // 2], sorted(du)[len(du) // 2]
    # the original logs at about 22 frames a second: a frame either way
    report("walk-step", abs(mo - mu) <= 0.05, f"seconds per walking picture: original {mo:.3f}, ours {mu:.3f}")


def rider(orig, ours):
    def off(fr, a, r):
        for t, st in fr:
            ar = [o for o in st.values() if a(o) and visible_any(o)]
            rr = [o for o in st.values() if r(o) and visible_any(o)]
            if ar and rr:
                A = min(ar, key=lambda o: o["scr"][1])
                R = min(rr, key=lambda o: abs(o["scr"][0] - A["scr"][0]) + abs(o["scr"][1] - A["scr"][1]))
                return (R["scr"][0] - A["scr"][0], R["scr"][1] - A["scr"][1])
        return None

    a, b = off(frames(orig), o_armor, o_rider), off(frames(ours), u_armor, u_rider)
    if a is None or b is None:
        return report("rider", None, "no rider in one log")
    report("rider", abs(a[0] - b[0]) <= 1 and abs(a[1] - b[1]) <= 1, f"rider top-left from the machine's: original {a}, ours {b}")


def last(path):
    st = {}
    for _, s in frames(path):
        if s:           # a log can end on a frame just begun
            st = dict(s)
    return st


def people(orig, ours):
    """Everyone near the hero as the log ends, as tiles from the hero."""
    def around(all_, me):
        if not me:
            return None
        x, y = me[0]["pos"][:2]
        out = {(round((o["pos"][0] - x) / 16, 1), round((o["pos"][1] - y) / 16, 1)) for o in all_ if o not in me}
        return sorted(p for p in out if abs(p[0]) <= 9 and abs(p[1]) <= 4.2)   # within the original's 180 rows

    so = [o for o in last(orig).values() if o_figure(o) and visible(o) and ("FieldNpc" in o["path"] or "FieldPlayer" in o["path"])]
    su = [o for o in last(ours).values() if u_figure(o) and visible(o)]
    # the original's map has y up
    so = [dict(o, pos=[o["pos"][0], -o["pos"][1]]) for o in so]
    a = around(so, [o for o in so if "FieldPlayer" in o["path"]])
    b = around(su, [o for o in su if o["path"].startswith("player/")])
    if a is None or b is None:
        return report("people", None, "no hero on a map in one log")
    left, missing = list(b), []
    for p in a:
        q = min(left, key=lambda q: abs(p[0] - q[0]) + abs(p[1] - q[1]), default=None)
        if q and max(abs(p[0] - q[0]), abs(p[1] - q[1])) <= 1.1:
            left.remove(q)
        else:
            missing.append(p)
    report("people", not left and not missing, f"original {len(a)}, ours {len(b)}; missing in ours {missing}, only in ours {left} (tiles from the hero)")


def stepping(orig, ours):
    """Who steps in place and who stands still, of those near the hero who stay on their tile."""
    def who(path, pick, hero, up):
        me, seen = None, {}
        for t, st in frames(path):
            for o in st.values():
                if not pick(o) or not visible(o):
                    continue
                x, y = o["pos"][0] / 16, o["pos"][1] / 16 * up
                if hero(o):
                    me = (x, y)
                else:
                    seen.setdefault(o["id"], []).append((t, x, y, name(o)))
        out = {}
        for l in seen.values() if me else ():
            # (a step shifts a figure by a dot in some of the games)
            if l[-1][0] - l[0][0] < 1 or any(max(abs(p[1] - l[0][1]), abs(p[2] - l[0][2])) > 0.2 for p in l):
                continue
            at = (l[0][1] - me[0], l[0][2] - me[1])
            if abs(at[0]) <= 9 and abs(at[1]) <= 4.2:
                out[round(at[0], 1), round(at[1], 1)] = sum(a[3] != b[3] for a, b in zip(l, l[1:])) / (l[-1][0] - l[0][0]) > 1
        return out

    a = who(orig, lambda o: o_figure(o) and "Field" in o["path"], lambda o: "FieldPlayer" in o["path"], -1)
    b = who(ours, u_figure, lambda o: o["path"].startswith("player/"), 1)
    pairs = [(p, s, [z for q, z in b.items() if max(abs(p[0] - q[0]), abs(p[1] - q[1])) < 0.6]) for p, s in a.items()]
    pairs = [(p, s, z[0]) for p, s, z in pairs if len(z) == 1]
    if not pairs:
        return report("stepping", None, "nobody stands near the hero in both")
    bad = [(p, "steps" if s else "stands") for p, s, z in pairs if s != z]
    report("stepping", not bad, f"{len(pairs)} figures in both, {sum(s for _, s, _ in pairs)} step in place in the original; otherwise in ours: {bad} (tiles from the hero, the original)")


def shaking(orig, ours):
    """How far the picture jumps about, for a log in which the view otherwise stays."""
    def reach(places):
        # around each place where it rests: a log may go on to the next map
        most = [0, 0]
        for rest, n in Counter(tuple(p[:2]) for p in places).most_common(8):
            near = [p for p in places if max(abs(p[0] - rest[0]), abs(p[1] - rest[1])) <= 4] if n > 9 else [rest]
            for k in (0, 1):
                most[k] = max(most[k], max(p[k] for p in near) - min(p[k] for p in near))
        return most

    with read(orig) as f:
        a = [json.loads(l)["pos"] for l in f if '"k":"cam"' in l and "/CameraFieldMain" in l]
    b = []
    for _, st in frames(ours):
        # what stands where, less where it shows
        o = min((o for o in st.values() if o.get("path", "").startswith(("npc/", "player/")) and "scr" in o), key=lambda o: o["id"], default=None)
        if o:
            b.append((o["pos"][0] - o["scr"][0], o["pos"][1] - o["scr"][1]))
    if not a or not b:
        return report("shaking", None, "no view in one log")
    a, b = reach(a), reach(b)
    report("shaking", all(abs(x - y) <= 1 for x, y in zip(a, b)) and max(a) > 0, f"the view covers {a[0]:g}x{a[1]:g} dots in the original, {b[0]:g}x{b[1]:g} in ours")


def cells(png, w, h):
    """A picture as rows of colours, one for every 4x4 dots of the field."""
    raw = subprocess.run(["magick", png, "-scale", f"{w}x{h}!", "-depth", "8", "rgb:-"], stdout=subprocess.PIPE, check=True).stdout
    return [[raw[3 * (y * w + x):3 * (y * w + x) + 3] for x in range(w)] for y in range(h)]


def picture(orig_png, ours_png, battle):
    """How much of the original's picture ours shows: the share of 4x4-dot
    cells that differ clearly, at the shift that fits best. The original shows
    180 rows of a map, 320 dots wide in a 16:9 window and 288 in a 16:10 one
    (the games differ in this); ours is 240 high; the middles match."""
    def across(png, high):
        w, h = map(int, subprocess.run(["magick", "identify", "-format", "%w %h", png], stdout=subprocess.PIPE, text=True, check=True).stdout.split())
        return round(high * w / h)
    seen, wide = across(orig_png, 45), across(ours_png, 60)
    a = cells(orig_png, seen, 45)
    b = cells(ours_png, wide, 60)
    x0 = (wide - seen) // 2
    # left out: the minimap corner, a map's name, button hints, battle windows
    spots = [(x, y) for y in range(3, 42) for x in range(2, seen - 2)
             if not (x >= seen - 22 and y < 17) and not (y >= 31 and (battle or x >= seen - 26)) and not (y < 9 and 14 <= x < seen - 14 and not battle)]
    best = (1.0, 0, 0)
    for dy in range(-9, 10):         # at a map's edge the taller view stops elsewhere
        for dx in (-1, 0, 1):
            off = 0
            for x, y in spots:
                p, q = a[y][x], b[y + 7 + dy][x + x0 + dx]
                off += abs(p[0] - q[0]) + abs(p[1] - q[1]) + abs(p[2] - q[2]) > 110
            best = min(best, (off / len(spots), dx * 4, dy * 4), key=lambda t: t[0])
    return best


def pictures(pairs, battle):
    bad, words = 0, []
    for name_, o, u in pairs:
        f, dx, dy = picture(o, u, battle)
        bad += f > 0.25
        words.append(f"{name_}: {f:.0%} of the picture differs (shifted {dx},{dy})")
    if pairs:
        report("picture", not bad, "; ".join(words))


def battle_top(orig):
    """Where the battle picture starts in the log's rows. The camera's height
    differs from game to game; the effects' quad (256 rows) has the same
    middle as the picture (216 rows)."""
    with read(orig) as f:
        for l in f:
            if "FxQuadParent/FxQuad2" in l and '"scr"' in l:
                x, y = json.loads(l)["scr"][:2]
                if x < 1000:      # else put aside, before the fight opens
                    return y + 20
    return 504


def stays(log, pick):
    """Where each one of a log stood still, on the screen: {(x, foot): seconds}."""
    now, out = {}, {}
    for t, st in frames(log):
        for o in st.values():
            r = pick(o)
            if r is None or not 0 <= r[0] <= 320:
                continue
            key = o.get("id") if "id" in o else (o.get("side"), o.get("slot"))
            if now.get(key, (None,))[0] != r:
                now[key] = (r, t)
            out[r] = max(out.get(r, 0.0), t - now[key][1])
    return out


def rests(orig, ours):
    def theirs(o):
        if o.get("k") == "mesh" and "scr" in o and o.get("path", "").endswith("BattlePlayer(Clone)/CharaObject/Mesh"):
            x, y, w, h = bat(o)
            return round(x + w / 2), round(y + h)

    def mine(o):
        # (a foe drawn from a hero's sheet is named by its pose)
        if o.get("k") == "body" and (o["side"] == "hero" or re.search(r"_\d\d$", o["name"])):
            x, y, w, h = o["scr"]
            return round(x + w / 2), y + h
    a, b = stays(orig, theirs), stays(ours, mine)

    def lone(one, other):
        return sorted(r for r, s in one.items() if s >= 1.0 and not any(v >= 0.25 and abs(q[0] - r[0]) <= 2 and abs(q[1] - r[1]) <= 2 for q, v in other.items()))
    no, nu = lone(a, b), lone(b, a)
    n = sum(s >= 1.0 for s in a.values())
    if n:
        report("rests", not no and not nu, f"{n} resting places in the original; only there {no}, only in ours {nu}")
    else:
        report("rests", None, "no hero stands still in the original's log")


def weapons(orig, ours):
    """Where a hero holds the weapon: its middle from the hero's foot, and its
    size as turned. Every place the original showed must be one of ours, or lie
    on the way between two of ours when it flies (a party attacked from behind
    stands on the left, and all is mirrored)."""
    def held(log, hero, arm):
        seen = {}
        for _, st in frames(log):
            who = [r for r in map(hero, st.values()) if r]
            for x, y, w, h in filter(None, map(arm, st.values())):
                if who:
                    foot = min(who, key=lambda f: abs(f[0] - x - w / 2) + abs(f[1] - y - h / 2))
                    k = round((x + w / 2 - foot[0]) * (-1 if foot[0] < 160 else 1)), round(foot[1] - y - h / 2), round(w), round(h)
                    seen[k] = seen.get(k, 0) + 1
        return seen

    def theirs(end):
        return lambda o: bat(o) if "scr" in o and o.get("path", "").endswith(end) else None

    def mine(side):
        return lambda o: o["scr"] if o.get("k") == "body" and o["side"] == side else None

    def foot(pick):
        return lambda o: (lambda r: r and (r[0] + r[2] / 2, r[1] + r[3]))(pick(o))
    a = held(orig, foot(theirs("BattlePlayer(Clone)/CharaObject/Mesh")), theirs("BattleWeapon/Weapon"))
    b = held(ours, foot(mine("hero")), mine("weapon"))
    # (in the order they came: a step of a flight is no longer than this)
    way = list(b)
    legs = [(q, q) for q in way] + [(p, q) for p, q in zip(way, way[1:]) if p[2:] == q[2:] and math.dist(p[:2], q[:2]) <= 12]

    def off(p, leg):
        (ax, ay), (bx, by) = leg[0][:2], leg[1][:2]
        long = (bx - ax) ** 2 + (by - ay) ** 2
        k = max(0, min(1, ((p[0] - ax) * (bx - ax) + (p[1] - ay) * (by - ay)) / long)) if long else 0
        return max(abs(ax + k * (bx - ax) - p[0]), abs(ay + k * (by - ay) - p[1]))
    lost = sorted(p for p in a if not any(p[2:] == g[0][2:] and off(p, g) <= 1.5 for g in legs))
    if a:
        report("weapons", not lost, f"{len(a)} ways of holding it in the original; not in ours {lost} (ours {sorted(b)})")
    else:
        report("weapons", None, "no weapon in the original's log")


def fights(log, pick):
    """Per fight of a log: where each foe stood longest, {foe: (x, foot, name)}."""
    out, now, last = [], {}, 0.0
    for t, st in frames(log):
        seen = [r for r in map(pick, st.values()) if r and 0 <= r[1][0] <= 320]
        if seen and t - last > 0.4 and now:
            out.append(now)
            now = {}
        last = t if seen else last
        for key, at in seen:
            c = now.setdefault(key, {})
            c[at] = c.get(at, 0) + 1
    if now:
        out.append(now)
    # (whoever only passes by, or slides in and is hidden, stands nowhere)
    return [{k: max(c, key=c.get) for k, c in f.items() if max(c.values()) >= 5} for f in out]


def feet(orig, ours):
    """Many fights in one log: the feet of every foe, fight by fight."""
    def theirs(o):
        if o.get("k") == "mesh" and "scr" in o and ("BattleEnemy" in o.get("path", "") or "EnemyParty" in o.get("path", "")) and o["path"].endswith("CharaObject/Mesh"):
            x, y, w, h = bat(o)
            return o["id"], (round(x + w / 2), round(y + h), o.get("tex", ""))
        return None

    def mine(o):
        if o.get("k") == "body" and o["side"] == "foe":
            x, y, w, h = o["scr"]
            return o["slot"], (round(x + w / 2), y + h, o["name"])
        return None
    a, b = fights(orig, theirs), fights(ours, mine)
    if len(a) < 2:
        return
    n, off = 0, []
    for i, (p, q) in enumerate(zip(a, b)):
        left, done = list(q.values()), set()
        for r in sorted(p.values()):
            if len(p) > len(q) and any(abs(r[0] - v[0]) + abs(r[1] - v[1]) <= 2 for v in done):
                continue    # two in one place: only one of them shows (Chadarnook)
            done.add(r[:2])
            n += 1
            near = min(left, key=lambda v: abs(v[0] - r[0]) + abs(v[1] - r[1]), default=None)
            if near and abs(near[0] - r[0]) <= 2 and abs(near[1] - r[1]) <= 2:
                left.remove(near)
            else:
                off.append(f"fight {i + 1}: {r[2]} at {r[0]},{r[1]}" + (f", ours nearest {near[2]} at {near[0]},{near[1]}" if near else ""))
        off += [f"fight {i + 1}: only in ours {v[2]} at {v[0]},{v[1]}" for v in left]
    report("feet", not off and len(a) == len(b), f"{len(a)} fights in the original, {len(b)} in ours, {n} monsters; off: {'; '.join(off) or 'none'}")


def battle_checks(orig, ours):
    _kept.top = battle_top(orig)
    ofirst, ufirst = {}, {}
    ocount, ucount = {}, {}
    beam_o = beam_u = None
    beam_ost, beam_ust = [], []
    slime_o = slime_u = None
    for t, st in frames(orig):
        for o in st.values():
            p = o.get("path", "")
            if o.get("k") == "mesh" and "scr" in o and (p.endswith("MagicArmor") or p.endswith("BattlePlayer(Clone)/CharaObject/Mesh") or (p.endswith("CharaObject/Mesh") and "BattleEnemy" in p)):
                # where it stands most of the time (not sliding in or acting)
                c = ocount.setdefault(o["id"], {})
                r = tuple(o["scr"])
                c[r] = c.get(r, 0) + 1
                if c[r] >= max(c.values()):
                    ofirst[o["id"]] = dict(o, scr=list(r))
            if beam_o is None and o.get("k") == "fx" and "_A00_0/Beam/Firing_Sphere" in p:
                beam_o = o
                # who is where as it fires: the machine that walked up shows its target
                beam_ost = [dict(x) for x in st.values() if x.get("k") == "mesh" and "scr" in x]
            if slime_o is None and o.get("k") == "fx" and p.endswith("/st_sk_Muddyman"):
                slime_o = o
    for t, st in frames(ours):
        for o in st.values():
            if o.get("k") == "body":
                key = (o["side"], o["slot"])
                c = ucount.setdefault(key, {})
                r = tuple(o["scr"])
                c[r] = c.get(r, 0) + 1
                if c[r] >= max(c.values()):
                    ufirst[key] = o
            if beam_u is None and o.get("k") == "fx" and o.get("name") == "from":
                beam_u = o
                beam_ust = [dict(x) for x in st.values() if x.get("k") == "body"]
            if slime_u is None and o.get("k") == "fx" and o.get("name") == "at" and o.get("layer") == 4 and o["to"][0] < 160 <= o["from"][0]:
                slime_u = o
    oa = sorted((bat(o) for o in ofirst.values() if o["path"].endswith("MagicArmor")), key=lambda r: r[1])
    ua = sorted((tuple(o["scr"]) for k, o in ufirst.items() if k[0] == "armor"), key=lambda r: r[1])
    if not oa or not ua:
        report("homes", None, "no machines in one battle log")
    else:
        feet_o = [(x + w // 2, y + h) for x, y, w, h in oa]
        feet_u = [(x + w // 2, y + h) for x, y, w, h in ua]
        ok = len(feet_o) == len(feet_u) and all(abs(a[0] - b[0]) <= 2 and abs(a[1] - b[1]) <= 2 for a, b in zip(feet_o, feet_u))
        report("homes", ok, f"machines' feet: original {feet_o}, ours {feet_u}")
    if not oa and not ua:
        # heroes on foot: the original's quad is 32x33 with the feet on its last row
        ho = sorted((round(x + w / 2), round(y + h)) for x, y, w, h in (bat(o) for o in ofirst.values() if o["path"].endswith("BattlePlayer(Clone)/CharaObject/Mesh")) if abs(x) < 400)
        hu = sorted((round(o["scr"][0] + o["scr"][2] / 2), o["scr"][1] + o["scr"][3]) for k, o in ufirst.items() if k[0] == "hero")
        if ho and hu:
            ok = len(ho) == len(hu) and all(abs(a[0] - b[0]) <= 2 and abs(a[1] - b[1]) <= 2 for a, b in zip(ho, hu))
            report("party", ok, f"heroes' feet: original {ho}, ours {hu}")
    orr = sorted((bat(o) for o in ofirst.values() if o["path"].endswith("BattlePlayer(Clone)/CharaObject/Mesh")), key=lambda r: r[1])
    ur = sorted((tuple(o["scr"]) for k, o in ufirst.items() if k[0] == "rider"), key=lambda r: r[1])
    if oa and orr and ua and ur:
        # the original's rider quad is 33 rows with its picture a quarter
        # down: what shows is its lowest 24 rows
        o_top = [r[1] + r[3] - 24 - (a[1] + a[3]) for r, a in zip(orr, oa)]
        u_top = [r[1] - (a[1] + a[3]) for r, a in zip(ur, ua)]
        report("rider-front", o_top == u_top, f"rider's top from the machine's foot: original {o_top}, ours {u_top} (ours drawn after it, cut to {ur[0][3]} rows)")
    else:
        report("rider-front", None, "no riders in one battle log")
    of = sorted(((x + w / 2, y + h) for x, y, w, h in (bat(o) for o in ofirst.values() if "BattleEnemy" in o["path"]) if abs(x) < 300), key=lambda p: (p[1], p[0]))
    uf = sorted(((o["scr"][0] + o["scr"][2] / 2, o["scr"][1] + o["scr"][3]) for k, o in ufirst.items() if k[0] == "foe"), key=lambda p: (p[1], p[0]))
    if of and uf:
        ok = len(of) == len(uf) and all(abs(a[0] - b[0]) <= 3 and abs(a[1] - b[1]) <= 3 for a, b in zip(of, uf))
        report("foes", ok, f"monsters' feet: original {of}, ours {uf}")
    else:
        report("foes", None, "no monsters in one battle log")
    if beam_o and beam_u and of and uf:
        # the original's effect stands in its own space, 500 up; each beam is
        # measured from the foot of the monster it was fired at (the one on
        # its row, 14 dots below the gun port)
        p = beam_o["pos"]
        bo = (p[0] + 160, 116 - (p[1] - 500))
        # (ours names the effect's root; its beam stands 5, 10 from there)
        bu = (beam_u["from"][0] + 5, beam_u["from"][1] + 10)
        ofo = [bat(o) for o in beam_ost if "BattleEnemy" in o.get("path", "") and o.get("path", "").endswith("CharaObject/Mesh")]
        oarm = [(x + w / 2, y + h) for x, y, w, h in (bat(o) for o in beam_ost if o.get("path", "").endswith("MagicArmor"))]
        ufo = [tuple(o["scr"]) for o in beam_ust if o.get("side") == "foe"]
        uarm = [(o["scr"][0] + o["scr"][2] / 2, o["scr"][1] + o["scr"][3]) for o in beam_ust if o.get("side") == "armor"]
        if oarm and uarm:
            # the machine that fires is the one that walked furthest left
            mo, mu = min(oarm), min(uarm)
            ro, ru = (round(bo[0] - mo[0]), round(bo[1] - mo[1])), (round(bu[0] - mu[0]), round(bu[1] - mu[1]))
            report("beam", abs(ro[0] - ru[0]) <= 2 and abs(ro[1] - ru[1]) <= 2, f"beam start from the firing machine's foot: original {ro}, ours {ru}")
            # it walked up to the monster whose middle + width + 48 is its foot,
            # on that monster's foot line
            def gap(m, foes):
                t = min(foes, key=lambda f: abs(f[0] + f[2] * 1.5 + 48 - m[0]) + abs(f[1] + f[3] - m[1]))
                return (round(m[0] - (t[0] + t[2] * 1.5)), round(m[1] - (t[1] + t[3])))
            if ofo and ufo:
                go, gu = gap(mo, ofo), gap(mu, ufo)
                report("walk-up", abs(go[0] - gu[0]) <= 2 and abs(go[1] - gu[1]) <= 2, f"firing machine's foot from its target's middle + width, and foot line: original {go}, ours {gu}")
        else:
            report("beam", None, "no machines as the beam fires")
    else:
        report("beam", None, "no beam in one log")
    if slime_o and slime_u and oa and ua:
        # the original's quad is centred on the part's place; ours logs the
        # spot it is laid on, and the effect file lifts its root 6 from there
        x, y, w, h = bat(slime_o)
        co = (x + w / 2, y + h / 2)
        cu = (slime_u["from"][0], slime_u["from"][1] - 6)
        fo = min(((a[0] + a[2] // 2, a[1] + a[3]) for a in oa), key=lambda f: abs(f[0] - co[0]) + abs(f[1] - co[1] - 30))
        fu = min(((a[0] + a[2] // 2, a[1] + a[3]) for a in ua), key=lambda f: abs(f[0] - cu[0]) + abs(f[1] - cu[1] - 30))
        ro, ru = (round(co[0] - fo[0]), round(co[1] - fo[1])), (round(cu[0] - fu[0]), round(cu[1] - fu[1]))
        report("on-target", abs(ro[0] - ru[0]) <= 2 and abs(ro[1] - ru[1]) <= 2, f"Slime's centre from its machine's foot: original {ro}, ours {ru}")
    else:
        report("on-target", None, "no Slime on a machine in one log")


def left(path):
    """What each told move left (`left ABILITY WHO AT h1 HP/MAX MP/MAX [conditions] …`): by move, a list of
    (harm to the target, MP it lost, conditions it got)."""
    out = {}
    with open(path, encoding="utf-8", errors="replace") as f:
        for l in f:
            m = re.search(r"\bleft (\d+ \w+) (\w+) (.*)", l)
            if not m:
                continue
            for who, hp, top, mp, mtop, ids in re.findall(r"(\w\d) (-?\d+)/(\d+) (-?\d+)/(\d+) \[([\d,]*)\]", m[3]):
                if who == m[2] or {"h": "heroes", "f": "foes"}[who[0]] == m[2]:
                    out.setdefault(f"{m[1]} {m[2]}", []).append((int(top) - int(hp), int(mtop) - int(mp), frozenset(filter(None, ids.split(",")))))
    return out


def timers(orig, ours):
    """How long the monsters' scripts wait from one timer coming true to the
    next: the original's clock is logged by `gauges 1`, ours says it itself.
    Only the first wait must match: later ones hang on who else had a turn."""
    try:
        with open(orig, encoding="utf-8") as f:
            logged = re.findall(r"^\d+ ([\d.]+) gauges clock [\d.]+(!?)", f.read(), re.M)
        with open(ours, encoding="utf-8") as f:
            b = [float(t) for t in re.findall(r"^timer of \d+ at ([\d.]+)", f.read(), re.M)]
    except OSError:
        return []
    a = [float(t) for (_, was), (t, now) in zip(logged, logged[1:]) if now and not was]
    if len(a) < 2:
        return []
    x, y = ([round(q - p, 1) for p, q in zip(t, t[1:])] for t in (a, b))
    ok = bool(y) and abs(x[0] - y[0]) <= 0.1 * x[0]
    return [("timers", "PASS" if ok else "FAIL", f"seconds between the scripts' timers: original {x}, ours {y}")]


def blows(orig, ours):
    """The same move many times in both: how often it does anything, how hard, and which conditions it leaves.
    Three standard errors (and one in a hundred) are allowed; a kind done fewer than 8 times isn't judged."""
    a, b = left(orig), left(ours)
    res = []
    for k in a.keys() & b.keys():
        x, y = a[k], b[k]
        if min(len(x), len(y)) < 8:
            continue
        def rate(v, f):
            return sum(map(f, v)) / len(v)
        def far(p, q):
            m = (p * len(x) + q * len(y)) / (len(x) + len(y))
            return abs(p - q) > 3 * (m * (1 - m) * (1 / len(x) + 1 / len(y))) ** 0.5 + 0.01
        bad, words = False, []
        touched = [rate(v, lambda e: e[0] != 0 or e[1] != 0 or bool(e[2])) for v in (x, y)]
        bad |= far(*touched)
        words.append(f"works {touched[0]:.0%} / {touched[1]:.0%}")
        for i, unit in ((0, "HP"), (1, "MP")):
            h, u = [e[i] for e in x if e[i]], [e[i] for e in y if e[i]]
            if min(len(h), len(u)) >= 4:
                mh, mu = sum(h) / len(h), sum(u) / len(u)
                se = (sum((v - mh) ** 2 for v in h) / len(h) ** 2 + sum((v - mu) ** 2 for v in u) / len(u) ** 2) ** 0.5
                bad |= abs(mh - mu) > 3 * se + abs(mh) * 0.01 + 1
                words.append(f"{unit} {mh:.0f} ({min(h)} to {max(h)}) / {mu:.0f} ({min(u)} to {max(u)})")
        for c in sorted(set().union(*(e[2] for e in x + y))):
            p, q = (rate(v, lambda e: c in e[2]) for v in (x, y))
            bad |= far(p, q)
            words.append(f"{'condition ' + c if int(c) < 10000 else f'stole {int(c) - 10000}'} {p:.0%} / {q:.0%}")
        res.append((bad, f"{k}, {len(x)} / {len(y)} times: " + ", ".join(words)))
    if not res:
        return []
    return [("blows", "FAIL" if any(r[0] for r in res) else "PASS", "\n                     ".join(("! " if r[0] else "  ") + r[1] for r in sorted(res, key=lambda r: r[1])))]


def owned(path, games):
    """What each hero knows, by character number, at the first and the last `owned`."""
    said = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for l in f:
            if games == "orig" and (m := re.search(r"\bowned (\d+:.*)", l)):
                said.append({c: {w for w in k.split() if w.isdigit()} for c, k in re.findall(r"(\d+):\d+ [^,]*? knows([^,]*)", m[1])})
            elif games == "ours" and (m := re.match(r"owned (\d+) lv\d+ \[([\d, ]*)\]", l)):
                if not said or m[1] in said[-1]:
                    said.append({})
                said[-1][m[1]] = set(re.findall(r"\d+", m[2]))
    return said


def learns(orig, ours):
    """What each hero has learnt between the first and the last `owned` of a case."""
    a, b = owned(orig, "orig"), owned(ours, "ours")
    if min(len(a), len(b)) < 2:
        return []
    new = lambda v, c: sorted(v[-1][c] - v[0].get(c, set()), key=int)
    # the original files a Lore under everybody; only Strago (8) can use it
    here = [c for c in b[-1] if c in a[-1]]
    shared = set.intersection(*(set(new(a, c)) for c in here)) if "8" in here else set()
    both = [(c, [x for x in new(a, c) if c == "8" or x not in shared], new(b, c)) for c in here]
    return [("learns", "PASS" if all(x == y for _, x, y in both) else "FAIL", "; ".join(f"hero {c}: {' '.join(x) or 'nothing'} / {' '.join(y) or 'nothing'}" for c, x, y in both))]


def asked(path):
    """What was asked of the sound: [tunes and places' sounds], [other sounds], and whether the log tells of sound at all.
    Asking for what a channel already has does nothing."""
    tunes, sounds, there, any_line = [], [], {}, False
    with read(path) as f:
        for line in f:
            if '"k":"snd"' not in line:
                continue
            any_line = True
            o = json.loads(line)
            a, do = o["a"], o["do"]
            if do == "PlaySe":
                sounds.append(int(a[0]))
            elif do in ("PlayBgm", "PlayEnvSe"):
                key = (do, a[1])
                if there.get(key) != a[0] or do == "PlayBgm" and float(a[3]) > 0:
                    there[key] = a[0]
                    tunes.append(f"{'tune' if do == 'PlayBgm' else 'place'} {a[0]}" + (" (2nd)" if a[1] == "Secondary" else ""))
            elif do == "Stop" and len(a) in (2, 3):
                # (the original's Stop of a tune has a third word, a place's sound none)
                there.pop(("PlayBgm" if len(a) == 3 else "PlayEnvSe", a[0]), None)
    return tunes, sounds, any_line


def heard(orig, ours):
    theirs, mine = asked(orig), asked(ours)
    for check, a, b in zip(("tunes", "sounds"), theirs, mine):
        if not theirs[2]:
            report(check, None, "the original's log has none (or is older than the sound lines)")
            continue
        said = []
        for tag, i, j, k, l in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
            if tag != "equal":
                said.append(f"after {i}: original {a[i:j]}, ours {b[k:l]}")
        report(check, not said, f"{len(a)} in the original, {len(b)} in ours" + "".join("; " + s for s in said[:6]))


def compare(orig, ours, pairs=()):
    """All checks on two logs (and pairs of pictures: name, original, ours):
    a list of (check, PASS|FAIL|SKIP, the numbers)."""
    _kept.results = []
    # the original keeps an old battle's figures around, off the screen: ours decides
    with read(ours) as f:
        battle = any('"k":"body"' in l for l in f)
    if battle:
        battle_checks(orig, ours)
        rests(orig, ours)
        weapons(orig, ours)
        feet(orig, ours)
    else:
        first_alpha(orig, ours)
        armors(orig, ours)
        walk_checks(orig, ours)
        rider(orig, ours)
        people(orig, ours)
        stepping(orig, ours)
        shaking(orig, ours)
    heard(orig, ours)
    pictures(pairs, battle)
    return _kept.results


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(2)
    orig, ours = sys.argv[1], sys.argv[2]
    if ours_log(orig) and not ours_log(ours):
        orig, ours = ours, orig
    print(f"original: {orig}\nours:     {ours}\n")
    res = compare(orig, ours)
    for check, word, detail in res:
        print(f"{word:4}  {check:12} {detail}")
    words = [w for _, w, _ in res]
    bad = words.count("FAIL")
    print(f"\n{words.count('PASS')} passed, {bad} failed, {words.count('SKIP')} skipped")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
