#!/usr/bin/env python3
"""Every sound and tune a game asks for: is it there, and is it audible?

  python3 -I tools/sounds.py [GAME ...] [--list]     (GAME 1..6; all by default)

Reads the tables' sound columns and every script's sound commands, looks each
one up as the program does and reads the sound file itself. A line for each
one asked for that has no row, no file, or a file without a sound in it, with
who asks. `--list`: also how many each table and command asks for.
Ends with an error if something is silent.
"""
import array
import csv
import glob
import json
import os
import re
import sys
import wave
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

TUNES = re.compile(r"bgm", re.I)
COLUMN = re.compile(r"(^|_)(se|bgm)(_|$)")
SOUND_OPS = {"PlaySE", "PlayEnvSe", "LoadSE"}
TUNE_OPS = {"PlayBGM", "ReadyBGM"}


def track_key(asset):
    m = re.match(r".*?_ff[^_]*_(.+?)(\.mab)?$", asset.lower())
    if not m or not m.group(1)[0].isdigit():
        return ""
    return f"{int(m.group(1)):02}" if m.group(1).isdigit() else m.group(1)


def loudest(path):
    with wave.open(path) as w:
        a = array.array("h", w.readframes(w.getnframes()))
    return max(map(abs, a), default=0)


def asked(n):
    """(tune?, id) -> who asks"""
    who = defaultdict(set)
    for f in sorted(glob.glob(lib.data(n, "master", "*.csv"))):
        name = os.path.basename(f)[:-4]
        if name in ("se_asset", "bgm_asset"):
            continue
        with open(f, encoding="utf-8") as h:
            for r in csv.DictReader(h):
                for c, v in r.items():
                    if c and COLUMN.search(c) and re.fullmatch(r"\d+", v or "") and int(v) > 0:
                        who[bool(TUNES.search(c)), int(v)].add(f"{name}.{c}")
    for f in glob.glob(lib.data(n, "map", "**", "*.json"), recursive=True) + glob.glob(lib.data(n, "ai", "*.json")):
        for m in lib.mnemonics(f):
            op = m.get("mnemonic")
            if op in SOUND_OPS | TUNE_OPS:
                i = (m.get("operands") or {}).get("iValues") or [0]
                if i[0] > 0:
                    who[op in TUNE_OPS, i[0]].add(f"{op} {os.path.basename(f)[:-5]}")
    return who


def main():
    games = [int(a) for a in sys.argv[1:] if a.isdigit()] or range(1, 7)
    bad = 0
    for n in games:
        se = {int(r["id"]): r["asset_name"] for r in lib.table(n, "se_asset")}
        bgm = {int(r["id"]): r["asset_name"] for r in lib.table(n, "bgm_asset")}
        who, faults, nothing = asked(n), [], []
        for (tune, i), by in sorted(who.items()):
            name = (bgm if tune else se).get(i)
            why = None
            if name is None:
                nothing.append(("tune" if tune else "sound", i))
                continue
            elif tune:
                p = lib.data(n, "bgm", track_key(name) + ".hca")
                if not os.path.exists(p) or os.path.getsize(p) < 1000:
                    why = f"no file for {name}"
            else:
                stem = re.sub(r"(\.sab)+$", "", name.lower())
                p = os.path.join(lib.APP, "gamedata", "shared", "se", stem + ".wav")
                if not os.path.exists(p):
                    why = f"no file for {name}"
                elif loudest(p) == 0:
                    nothing.append(("sound", i))
                elif loudest(p) < 100:
                    why = f"{name} is silent"
            if why:
                faults.append((tune, i, why, by))
        print(f"FF{lib.ROMAN[n]}: {sum(not t for t, _ in who)} sounds and {sum(t for t, _ in who)} tunes asked for, {len(faults)} missing")
        for tune, i, why, by in faults:
            print(f"  {'tune' if tune else 'sound'} {i}: {why}; {len(by)} ask: {', '.join(sorted(by)[:4])}")
        if nothing:
            print("  nothing to hear in the original either (no row, or a file of silence): " + ", ".join(f"{a} {i}" for a, i in nothing))
        bad += len(faults)
        if "--list" in sys.argv:
            count = defaultdict(set)
            for (_, i), by in who.items():
                for b in by:
                    count[b.split(" ")[0]].add(i)
            for k, v in sorted(count.items()):
                print(f"    {k}: {len(v)}")
    return bad > 0


if __name__ == "__main__":
    sys.exit(main())
