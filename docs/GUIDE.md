# How to finish the games

How to proceed, in every session. What code must look like is in `../CODEREFERENCE.md`,
where each game stands in `STATUS.md`, the games' rules in `../MECHANICS.md`.

**The rule behind it:** never fix a bug as a single bug. Find the kind of thing
it is, list every case of it in the game's data, check them all by program,
and fix the rule. Past attempts failed because they went scene by scene, by eye.

## Order

Games: **VI, V, IV, III, II, I**. One game at a time, one system at a time,
in the order of the table below. A system is closed before the next is begun;
a bug found in another system is written into `STATUS.md`, not chased.

All six games run on one engine, here and in the original. So:

- A rule found in one game goes into the shared code unless the data shows
  another game differs. Say which games it was checked in.
- After every batch of fixes, all six self-tests and all recorded cases run again.
- A later game's list starts shorter: tick what the shared fix already covers,
  after running its checks, never by assumption.

Finished: FFVI but for system 7 (reopened 2026-12-30), tidying the code, the skill, Android and the 2nd display up to
their release. What is being done now is the "Now:" line of `STATUS.md`.

**Order now** (2026-12-30): the extractor's report below, together with asking the player which of the games found
are to be copied; then the rest of system 7 for FFVI; then FFV.

## Before a game's systems: what the extractor leaves out

**The tool for this doesn't exist yet; building it is the next task.** For each game it is to list every asset the extractor doesn't
copy, every field it doesn't understand and every link to another file it can't follow, sorted by how often the data uses them: a
generated page like `SWEEP.md`, so that gaps show up as a list and not as bugs found while playing.

- Before a game's systems are worked through, its report is made and read. Every entry is either handled or gets a written
  reason why it isn't needed.
- FFVI's systems were worked through without it, so its report is made now and read before system 7 goes on.
- Changes that need players to copy their files again are collected and released together.

## The four steps, for every system

1. **List.** Everything the game's data holds for the system: scripts, maps,
   formations, abilities, screens. The list is made by a program and is fixed;
   it is the checklist. It also takes in what the extractor's report (above) shows for the system.
   Count it, and write the count in `STATUS.md`.
2. **Check ours.** Run every item in our build without a window. Log commands
   not handled, crashes, hangs, things off the screen or on top of each other.
   Group the findings by cause and fix the most used cause first.
3. **Measure the original.** Once for each *kind* of thing, not each scene:
   one flying monster, one walking step, one beam. Record it with the driver,
   read the numbers from the log, and write them down as a rule in
   `MECHANICS.md`, with the case that shows it. If two examples of a kind
   disagree, there are two kinds. Look for the table column that tells them apart.
4. **Keep it.** Add a check to `tools/compare.py` and a case in
   `tests/cases/ffN/`. The case is replayed after every change from then on.

**A system is closed when** its list runs with no finding that isn't explained
in `STATUS.md`, every kind on it has a measured rule, its cases pass, and nothing in the
extractor's report that belongs to the system is left unexplained.

## The systems

| # | System | The list (step 1) | Checking ours (step 2) | Measuring the original (step 3) | Closed when |
|---|---|---|---|---|---|
| 1 | **Scene scripts** | every `sc_*.json`, every command and SysCall (`tools/sweep.py`) | `tools/runall.py N scripts` | one scene for each command that shows something | every script runs to its end; nothing is "not handled" |
| 2 | **Story progress** | the scenes in order, with the flags each reads and sets (`tools/scene.py`) | a tour that plays from the opening to the ending, scene by scene, and checks flags and party after each | where the original's flags or party differ after the same scene | the game can be played from start to end |
| 3 | **Field sprites and animation** | every way a figure is shown: walk, stand, ride, emote, puppet, fade | cases with the frame log on | timing and offset of each way: first picture, seconds a picture, order, alpha | picture order and timing match within a frame |
| 4 | **Maps** | every row of `map` | `tools/runall.py N maps`, then pictures against the original | one map per kind: roofs, layers, one-time tiles, effects, water, doors, the world from the air | every map shows its layers, people and effects; one-time things happen once |
| 5 | **Battle layout** | every row of `monster_party` | `tools/runall.py N battles` | one formation per place pattern; party in both rows; flying, large and many-part monsters | feet match within 2 dots; no unexplained overlap |
| 6 | **Monster scripts** | every `sc_ai_*` and `sc_b_*` command (`tools/sweep.py`) | sweep first, then each boss against a party made `strong` | bosses with phases, counters or timed moves | every command handled; every boss goes through its phases |
| 7 | **Battle animations** | everything that moves in a fight, by content or ability id (what looks the same counts once): every weapon, bare hands and thrown thing; every spell, summon, item, command and special move; every blow and ability of a monster; being hit, dodging, conditions, dying, winning. For effects also by where they are placed: on a target, on all, from user to target, full screen | play each once (`strike`, `throw`, `effect N`), one case per group, every picture kept (`strikes-1` to `-9` of FFVI) | the same cases in the original, slowed by `pace`: place and layer, steps and poses, how things are held, path, arc, colours, length, sounds, flashes, when the numbers show | each placement has a rule and no effect is missing; every look on the list was laid beside the original's, picture by picture, and what differed has a rule in `MECHANICS.md` |
| 8 | **Battle rules** | every value marked `estimated` in `mechanics.json`; every ability function | sweep: functions used by the data but not in the code | the same blow many times in both: damage, hit rate, status, steal, gauge speed | no value is `estimated` without a reason written beside it |
| 9 | **The game's own systems** | the table below | cases per command or job | each command once | each does what the original's does |
| 10 | **Menus and screens** | every menu, shop, save, naming and results screen | one tour that opens each | one picture of each, same party on both sides | same windows, texts and numbers. Our layout is 4:3 on purpose |
| 11 | **Sound** | every sound and tune asked for by scripts, abilities, maps and menus | each one asked for is found and plays | when it starts, loops, fades; which tune after a battle | nothing asked for is silent |
| 12 | **System interactions** | every pair in `INTERACTIONS.md`, for each part of the story | `tools/interact.py N` | each pair where two rules meet and neither says who wins | every check runs with no finding that isn't explained, for every part of the story |

Speed is no system of this list: the owner checks it. But a fix that makes
a frame clearly slower isn't finished.

### System 7, what to record

**All of it, in slowed film, in every game**; a picture or two or a log from before doesn't count. The groups of FFVI and
how far they are stand in `STATUS.md`. In this order, what players see most first:

0. **Weapons: every one, in every game** (done in FFVI, `strikes-1` to `-9`), also bare hands, two at once, bows with their
   arrows, and what is thrown.
1. Magic (black, white, grey), espers, items.
2. Each command's moves: Lores, Bushido, Blitz, Magitek, tools, dances, Rages, throws and scrolls, Slot, Steal, Control, Jump, Leap,
   Revert, desperation attacks. Other games: their own commands (system 9).
3. Monsters: plain hits, then every ability.
4. The effects without a name, by number: first sort out which fight or scene plays each.
5. What happens to a fighter: being hit, dodging, blocking, every condition coming, staying and going, dying (each `disappear_type_id`),
   reviving, winning, fleeing.

An effect used by several moves is recorded once; the same effect on one, on all and from the foes' side are different looks.

### System 9, game by game

| Game | Its own systems |
|---|---|
| **VI** | Blitz (button input), Dance (terrain, stumbling), Rage, Control, Slot, Tools, Bushido, Sketch, Runic, Morph; espers and Magic AP; relics; parties that split and switch; the Colosseum; Opera, rafts, mine cart |
| **V** | 22 jobs (Freelancer and Mime among them), ABP, abilities set and mixed; Blue Magic; Catch and Release; Bard songs, Dancer, Geomancer by terrain, Chemist's Mix |
| **IV** | active time with casting times; each hero's fixed commands (Darkness, Twincast, Jump, Pray, Bluff, Kick …); summons; heroes who come and go; back attack; who holds which corps place |
| **III** | 22 jobs, job levels and changing; spells by level charges; guests who help; Mini and Toad places; airships that change |
| **II** | growth by use for weapons, spells and stats; keywords asked and shown; the changing fourth hero; rows |
| **I** | classes and promotion; spells by level charges; ship, canoe, airship; the later dungeons' floors |

## When a game is finished

Its twelve systems are closed; before the next game is begun, in this order:

1. **A pass over the code it added**, by `../CODEREFERENCE.md`: every exception its gate still
   lists for the game's files is removed or gets its reason.
2. **The skill** (`pixel-remaster-reimplementation`): back it up outside the skills folder, then work its
   `TO-ADD.md` in. Every rule names its source and the games it was checked in ("FFVI only"; a guess is
   `estimated`); what is wrong or outdated goes; it links to `MECHANICS.md` instead of copying it; nothing
   taken from the games goes into it, and it isn't published. Done when every script has run, all links
   work, and ten of its rules were checked against code or data. Then tell the owner what changed.
3. **The next game's table of story parts** is written in `INTERACTIONS.md`, as FFVI's is.

## Finding out how the original does it

Take the first of these that answers the question:

1. **Its data.** `gamedata/ffN`: master tables, scripts, maps, effect files.
2. **Its frame log**, recorded by the driver. Numbers, not screenshots.
3. **Its class and method names**, for where to look and which enum means what.
4. **A picture**, for what a log can't show: how layers blend, a screen's look.

If none answers it, use the older version's known rule, mark it `estimated`
in `mechanics.json`, and list it in `STATUS.md`.

## Side by side

**Never start from a save game.** A case starts a new game on the map it needs
and sets the story in memory: party, levels, items, flags. The same words do it
in both games, so both start equal and anyone can repeat it. The driver refuses
all saving and achievements while it runs.

```toml
# tests/cases/ff6/soldiers-camp.toml
system = "battle layout"
about  = "Three heroes against monster_party 26: everyone's feet"
at     = [21, 1]               # map and entry point
party  = "5:7 2:7 12:8"        # character_status id : level
flags  = "S1:0-41"             # story so far (tools/scene.py says what a scene reads)
checks = ["foes", "party"]     # must pass
open   = ["picture"]           # known not to match yet
steps  = """
log on
battle 26
until battle 20
wait 5
shot start
log off
"""
```

    python3 -I tools/sidebyside.py run ff6/soldiers-camp     records the original once, plays ours, compares
    python3 -I tools/sidebyside.py ours                      after every change: ours against all recordings

All tools and the words a case can use: `../tools/README.md`.

## A session

1. Read `STATUS.md`. Its "Now:" line names the work; otherwise take the first system not
   closed of the first game not closed.
2. Do its next step. Write counts, not impressions. Before changing code, a bug fix too, find
   its place in `../CODEREFERENCE.md`.
3. One fix at a time, each with a short check of its own (its case, or a small tour). At the end
   of the batch once: `sidebyside.py ours`, the self-tests of all six games
   (`ffpr-reimped --play N --self-test FILE`), and the step 2 run of this system.
4. New rules go into `MECHANICS.md`, numbers into `mechanics.json`. What would help
   with another Pixel Remaster game gets one line in `TO-ADD.md`, in the skill's folder.
5. Before stopping, update `STATUS.md`: counts, what is open, what comes next.

**Staying on course:**

- Before each push, write in the commit message which system the change belongs to
  and how it helps close it. If it belongs to another system, it should have been a
  line in `STATUS.md`, unless it stops the game from being played.
- Don't start a second topic while the first is unpushed.
- A reviewer reads changes to battle rules and shared code before they are pushed, and also answers:
  does this belong to the current system, and does it keep to `../CODEREFERENCE.md`?
- Keep the "Now:" line in `STATUS.md` and the checkboxes of the running pull request up to date.
- While the owner lists bugs, only note them; begin when told.

**Don't:** fix by eye what can be measured · fix one scene when the data shows
forty like it · call something done without the run that shows it · write
another list of requests: findings go into `STATUS.md`.
