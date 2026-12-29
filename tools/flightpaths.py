#!/usr/bin/env python3
"""Flights of FFVI's airship in its scenes, and the rides along the Serpent
Trench and in the mine cart, from logs of the original.

    python3 -I tools/flightpaths.py LOG...  > src/world/flight_paths.rs

LOG is what the driver's `birdlog` wrote while a scene ran.  Each flight to a
destination is cut out and kept as the few points between which it goes straight.
"""
import math
import os
import re
import sys

# Map dots across and down; the world joins at its edges.
WORLD = (4096, 4096)
RIDES = {"蛇の道移動": lambda n: (2048, 2048), "トロッコ移動": lambda n: (2048, 1152) if n < "sc_e_0404_4" else (2960, 1280)}


def flights(path):
    rows = [l.split() for l in open(path)][1:]
    out, looks, rides = {}, {}, set()
    for r in rows:
        op = r[13] if len(r) > 13 else ""
        m = re.search(r"(飛空艇目的地移動|蛇の道移動|トロッコ移動)：(\w+?)_\d+,\d+$", op)
        kind, name = m.groups() if m else (None, None)
        if "トロッコ移動終了待" in op:       # the script is past the name by now: the file has it
            kind, name = "トロッコ移動", re.search(r"sc_e_\w+", os.path.basename(path))[0]
        if not kind:
            continue
        # a ride moves a figure of its own (columns 14 and 15), the airship the party
        w, h = RIDES[kind](name) if kind in RIDES else WORLD
        x, y = (r[14], r[15]) if kind in RIDES else (r[9], r[10])
        if (x, y) == ("0", "0"):
            continue
        if kind in RIDES:
            rides.add(name)
        t, pitch = float(r[0]), math.radians(float(r[4]))
        looks.setdefault(name, []).append([t, float(r[4]) - 35 if kind in RIDES else 0.0])
        out.setdefault(name, []).append([t, (float(x) + w / 2 - 8) / 16, (h / 2 - 8 - float(y)) / 16, float(r[1]),
                                         (float(r[6]) - 35) / 25, max(-99.0 if kind in RIDES else 0.0, float(r[3]) - 311.77 * math.sin(pitch)) / 2])
    for k, v in out.items():
        if k in rides:      # the first frame still shows where the scene began
            del v[0], looks[k][0]
        t0 = v[0][0]
        for a, b in zip(v, v[1:]):
            for i, turn in ((1, WORLD[0] / 16), (2, WORLD[1] / 16), (3, 360)):
                b[i] += turn * round((a[i] - b[i]) / turn)
        for p in v + looks[k]:
            p[0] -= t0
    return {k: (v, looks[k] if k in rides else []) for k, v in out.items()}


def off(p, a, b):
    k = (p[0] - a[0]) / max(b[0] - a[0], 1e-6)
    m = [x + (y - x) * k for x, y in zip(a, b)]
    return max(abs(p[1] - m[1]) / 0.2, abs(p[2] - m[2]) / 0.2, abs(p[3] - m[3]) / 1.5, abs(p[4] - m[4]) / 0.03, abs(p[5] - m[5]) / 0.8)


def tilted(p, a, b):
    return abs(p[1] - a[1] - (b[1] - a[1]) * (p[0] - a[0]) / max(b[0] - a[0], 1e-6)) / 0.5


def thin(v, off=off):
    if len(v) < 3:
        return v
    worst, i = max((off(p, v[0], v[-1]), n) for n, p in enumerate(v[1:-1], 1))
    return thin(v[:i + 1], off)[:-1] + thin(v[i:], off) if worst > 1 else [v[0], v[-1]]


def main():
    found = {}
    for path in sys.argv[1:]:
        for k, v in flights(path).items():
            if len(v[0]) > len(found.get(k, [[]])[0]):
                found[k] = v
    print("//! FFVI's flights to a destination and its rides, made by tools/flightpaths.py from logs\n//! of the original (driver order `birdlog`).\nuse crate::flight::Path;\n")
    print("pub fn path(name: &str) -> Option<&'static Path> {\n    PATHS.iter().find(|p| p.0 == name).map(|p| &p.1)\n}\nstatic PATHS: &[(&str, Path)] = &[")
    for k, (v, looks) in sorted(found.items()):
        print(f'    ("{k}", Path(&[')
        for p in thin(v):
            print("        (" + ", ".join(f"{x:.2f}" for x in p) + "),")
        print("    ], &[" + ", ".join(f"({t:.2f}, {x:.1f})" for t, x in thin(looks, tilted)) + "])),")
    print("];")


main()
