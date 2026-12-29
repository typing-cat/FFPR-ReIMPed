# The code audit (begun 2026-12-29)

Ordered by the owner: goals, findings, fixes in the order that breaks least. What holds from now on is in
`../CODEREFERENCE.md`; this page is the work itself and ends with it.

## Goals

Each has a number a program can read (`tools/discipline.py`), so "better" is not a matter of taste.

| Goal | Measured by | Before | Wanted |
|---|---|---|---|
| **Same behaviour** | `tools/baseline.py`, all six games | recorded from v0.7.1 + main | identical after every step |
| **Fast where it counts** | time a picture in the profiled places | table below | the four hot spots clearly lower, nothing slower |
| **Said once** | places where 7 or more lines are repeated | 9 | 0 |
| **Short, flat functions** | functions over 150 lines / over 100 | 15 / 53 | 0 without a stated reason / fewer |
| **Files with one subject** | files over 1000 lines | 9 | 0 without a stated reason |
| **A hierarchy** | files lying flat in `src/`; imports against the layers | 66; not checked | about 2; 0 |
| **Games kept apart** | shared code that asks which game it is | 15 places | 0 |
| **No hidden switches** | places that read `FFPR_…` | 67 in 27 files | 1 file |
| **Best practices** | clippy; format | 209 warnings, 2 errors; by hand | 0; `rustfmt` |

## Where the time goes

Sampled 499 times a second, on the PC (`pprof`, 2026-12-29); share of all work:

| Place | What costs | Share |
|---|---|---|
| A town (Narshe) | the small map in the corner, drawn anew every picture | 40 % |
| | looking up a map object's numbers by name (`Obj::i`, text hashed each time) | 14 % |
| | finding whom OK would act on, only for the sign over them (`ahead`) | 10 % |
| The world on foot | the tilted ground (`flight::Lens::paint`) and its water (`water::strips`), on all cores | 80 % |
| A fight | the still painted ground, mixed dot by dot (`battle/draw.rs ground`) | 27 % |
| | letters (`text`, `text_m`, `text_w_k`) | 17 % |
| Great effects | `fx_paint::tri` / `rows_in` | 75 % / 16 % |

## Findings, in the order they are worked on

The order: first what makes mistakes visible, then what the compiler itself checks, then changes the baseline
can check exactly, and last what touches how data is held. Each step is one or more commits, compared before the next.

| # | Finding | Fix | Risk |
|---|---|---|---|
| 1 | Nothing stops the code from growing worse again: no lints, no format, no check of the rules | `rustfmt.toml`, `[lints]`, `tools/discipline.py` with a list of exceptions that may only shrink | none |
| 2 | 209 clippy warnings, 2 errors; 5 functions nobody calls | fix each; no blanket `allow` | very low |
| 3 | 66 files flat in `src/`; FFVI's `six_*.rs` beside shared ones; no layers: `gfx` and `map` import `field`, `fx` | folders by subject, layers from the machine up to the games; types that sit too high move down | low: the compiler finds every slip |
| 4 | `FFPR_…` switches read in 67 places, some for every blow or script line | one file `switches.rs`, each read once, all documented there | low |
| 5 | The same list loop (window, hand, up/down, OK, BACK) written again in fights and menus; set-and-reset of the letters' size in 15 files; other repeated blocks | one function for choosing from a list; `gfx::sized(…)` that resets by itself | low |
| 6 | 15 functions over 150 lines, 9 files over 1000: `present` 271, `run_with` 216, `six_ability_page` 197 … | split by step (sound, picture, events …); files by subject | middle |
| 7 | Shared code asks which game it is (`ui`, `menu`, `battle/draw`, `battle/setup`, `script/mod`, `field/watching`); `Battle` and `Game` carry `six_game`-like copies | named settings in `ways.rs`, one game's things in its own files | middle |
| 8 | The hot spots above: text hashed in every picture, still pictures mixed again and again | objects' numbers by index, not by name; the small map and the ground kept as finished pictures; cheaper table look-ups; plain copying where nothing is mixed | middle |
| 9 | Rules held in global variables: `COND_SHIFT`, `MOST_GIL` | from the game's own settings, passed on | middle |

## Progress

- [x] 1 Instruction files put in order · [x] 2 goals · [x] 3 findings
- [x] 4 `CODEREFERENCE.md`, with its gate `tools/discipline.py`
- [ ] 5 fixes: [ ] 1 · [ ] 2 · [ ] 3 · [ ] 4 · [ ] 5 · [ ] 6 · [ ] 7 · [ ] 8 · [ ] 9

Bugs found on the way (noted, fixed on their own afterwards):
