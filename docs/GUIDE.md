# How to finish the games

This is the one plan for the remaining work. Follow it in every session. Where
another document says something else about *how to proceed*, this one counts.
`STATUS.md` says where each game stands; `../MECHANICS.md` holds the rules
found so far.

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
- After every fix, all six self-tests and all recorded cases run again.
- A later game's list starts shorter: tick what the shared fix already covers,
  after running its checks, never by assumption.

**The code is tidied once**, as soon as FFVI can be played from start to end
(system 2 closed) and before FFV is begun: see *Tidying the code*. FFVI's
remaining systems go on after it. Each later game ends with a short pass, by the
same rules, over the code that game added.

**The skill is brought up to date once**, when FFVI's last system is closed and
before FFV is begun: see *Updating the skill*.

**Android and the 2nd display come next**, before FFV is begun: `ANDROID.md` has the steps.

## The four steps, for every system

1. **List.** Everything the game's data holds for the system: scripts, maps,
   formations, abilities, screens. The list is made by a program and is fixed;
   it is the checklist. Count it, and write the count in `STATUS.md`.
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
in `STATUS.md`, every kind on it has a measured rule, and its cases pass.

## The systems

| # | System | The list (step 1) | Checking ours (step 2) | Measuring the original (step 3) | Closed when |
|---|---|---|---|---|---|
| 1 | **Scene scripts** | every `sc_*.json`, every command and SysCall (`tools/sweep.py`) | `tools/runall.py N scripts` | one scene for each command that shows something | every script runs to its end; nothing is "not handled" |
| 2 | **Story progress** | the scenes in order, with the flags each reads and sets (`tools/scene.py`) | a tour that plays from the opening to the ending, scene by scene, and checks flags and party after each | where the original's flags or party differ after the same scene | the game can be played from start to end |
| 3 | **Field sprites and animation** | every way a figure is shown: walk, stand, ride, emote, puppet, fade | cases with the frame log on | timing and offset of each way: first picture, seconds a picture, order, alpha | picture order and timing match within a frame |
| 4 | **Maps** | every row of `map` | `tools/runall.py N maps`, then pictures against the original | one map per kind: roofs, layers, one-time tiles, effects, water, doors, the world from the air | every map shows its layers, people and effects; one-time things happen once |
| 5 | **Battle layout** | every row of `monster_party` | `tools/runall.py N battles` | one formation per place pattern; party in both rows; flying, large and many-part monsters | feet match within 2 dots; no unexplained overlap |
| 6 | **Monster scripts** | every `sc_ai_*` and `sc_b_*` command (`tools/sweep.py`) | sweep first, then each boss against a party made `strong` | bosses with phases, counters or timed moves | every command handled; every boss goes through its phases |
| 7 | **Battle effects** | every effect an ability, item or weapon names, by where it is placed: on a target, on all, from user to target, full screen | play each effect once (`effect N`) | one per placement: place, layer, length, and when the numbers appear | each placement has a rule; no effect is missing |
| 8 | **Battle rules** | every value marked `estimated` in `mechanics.json`; every ability function | sweep: functions used by the data but not in the code | the same blow many times in both: damage, hit rate, status, steal, gauge speed | no value is `estimated` without a reason written beside it |
| 9 | **The game's own systems** | the table below | cases per command or job | each command once | each does what the original's does |
| 10 | **Menus and screens** | every menu, shop, save, naming and results screen | one tour that opens each | one picture of each, same party on both sides | same windows, texts and numbers. Our layout is 4:3 on purpose |
| 11 | **Sound** | every sound and tune asked for by scripts, abilities, maps and menus | each one asked for is found and plays | when it starts, loops, fades; which tune after a battle | nothing asked for is silent |
| 12 | **System interactions** | every pair in *System interactions* below, for each part of the story | `tools/interact.py N` | each pair where two rules meet and neither says who wins | every check runs with no finding that isn't explained, for every part of the story |

Speed is no system of this list: the owner checks it. But a fix that makes
a frame clearly slower isn't finished.

### System 9, game by game

| Game | Its own systems |
|---|---|
| **VI** | Blitz (button input), Dance (terrain, stumbling), Rage, Control, Slot, Tools, Bushido, Sketch, Runic, Morph; espers and Magic AP; relics; parties that split and switch; the Colosseum; Opera, rafts, mine cart |
| **V** | 22 jobs (Freelancer and Mime among them), ABP, abilities set and mixed; Blue Magic; Catch and Release; Bard songs, Dancer, Geomancer by terrain, Chemist's Mix |
| **IV** | active time with casting times; each hero's fixed commands (Darkness, Twincast, Jump, Pray, Bluff, Kick …); summons; heroes who come and go; back attack; who holds which corps place |
| **III** | 22 jobs, job levels and changing; spells by level charges; guests who help; Mini and Toad places; airships that change |
| **II** | growth by use for weapons, spells and stats; keywords asked and shown; the changing fourth hero; rows |
| **I** | classes and promotion; spells by level charges; ship, canoe, airship; the later dungeons' floors |

## System interactions

**Why:** systems 1 to 11 try one thing at a time. The bugs that players find lie
where two meet: armor *and* a pincer, a talk *and* the fight's clock, a scene's
actor *and* the leader it stands for. Each part was right alone.

**How:** a program builds the pairs from the data and plays them, by the way a
player gets there: a natural turn, not `act`; a choice in the menu; a scene
begun from the tile that begins it. It looks for the things below that are never
right, so nobody has to know in advance what is wrong. Then the four steps as for every system.

### The checks

| | Check | Goes through | Never right |
|---|---|---|---|
| A | **Opening × side × form** | front, back, pincer, side × foe left and right × on foot, armor, Imp, Trance × blow, beam, magic, item, each own command | one who passes their foe, leaves the screen, strikes or fires away from it, or doesn't come home |
| B | **State × form** | well, near death, fallen, asleep, petrified, defending, hit, casting, won × the same forms | a fallen one who looks like a standing one; a picture the sheet doesn't have |
| C | **Commands × who × when** | every hero × armor, Trance, Imp, relics, each story party | a command the data gives that isn't shown, or one it hides that is |
| D | **Conditions × both sides** | every condition on a hero and on a monster, over many natural turns | a condition that changes nothing where the data says it does |
| E | **Moves with several effects** | every ability with two or more × a target that falls, lives, is safe, absorbs, is undead, is gone | two words over one head; "Miss" beside a number |
| F | **Natural turns** | every monster's own turn and every weapon's blow, seen picture by picture | an effect across its own direction; one that is empty, or stays |
| G | **Clocks × whatever stops them** | gauges, a script's timer, conditions, the scene's countdown × talk, menu, Wait mode, pause, a move in progress | a clock that runs where the original's stands, or the other way round |
| H | **Foes of several parts** | every formation with a part, a hidden one, one who comes later, or the same name twice | a list, an order or a target that differs from the original's |
| I | **Pace × what is ridden or worn** | walk and run × on foot, armor, chocobo, stairs, Sprint Shoes, led by a scene | pictures that don't follow the pace |
| J | **Things × standing on them** | every kind of object on a map: seen, stepped on, then the menu opened | one that ought to move and doesn't; a menu line that should have changed |
| K | **Scenes × who is there** | every scene from the tile that begins it, with the party of that time, riders and leader | someone missing, there twice, or shown as a thing; anyone left over; someone where nobody can stand |
| M | **Buttons at random** | every kind of command, in Wait and Active, pressed blindly while everyone else goes on (`buttons`) | a fight that hangs, a list lost, an order given twice |
| N | **The parts of the story** | the robot from a set state at the start of each part (`parts`); each scene's end against the last release (`ends.py`) | a part that can't be finished; a party that stands elsewhere than before without a reason |
| L | **What carries over** | fight → field → fight, map → map, party → party: HP, conditions, armor, Trance, rows, timers, music | a state that is lost, or that stays |

### What it is measured by: the bugs of 2026-12-28

The bugs the owner found in the first hours of play, and those its own first run found. The step is only good if it finds all of these again; put one back to try it.

| Bug | Found by |
|---|---|
| A confused guard goes on striking the heroes | D |
| Upright lines in the guard's slash (seen only in his own turn, not by `act`) | F, and its test in `src/fx.rs` |
| The stride doesn't quicken when running | I |
| Bio Blast: "Miss" over the damage | E |
| Terra has no Magic in armor | C |
| Pincer and back attack: beams away from the foe, heroes past their foes | A |
| The save point's star stands still | J |
| Save stays grey on a save point | J |
| Before the gate to the Whelk: a star in the saddle, Terra twice | K |
| Bio Blast reaches both sides of a pincer | A, with every range that takes "all", not only single targets |
| The command menu goes away while a foe attacks | pictures of the original's fight next to ours: every window, not only what the case is about |
| Ymir: shell over the head, two lines in the list | H |
| Ymir hides after his first move: his clock ran during the talk | G |
| Ymir's head goes in and out too often | the case's check `timers`: seconds between the scripts' timers, original and ours (the pictures alone had passed) |
| An open list freezes the move beneath it | `list-stays`, `empty-turns` |
| The Magitek Factory couldn't be left: after Celes went, the next leader stood on her floor | `tools/ends.py` (where each scene leaves the party, against the last release), and `interact.py 6 parts` |
| Terra invisible in Figaro after Locke, in front, left; Magitek Factory: the next leader wore Celes's picture | `interact.py 6 leaving`, and the whole story from the opening with the watcher on (`story`) |
| Kefka's Tower: switching parties, a second Locke stayed lying there | the same whole-story runs (`odd left over`, `odd twice`); kept as `tests/tours/ff6/tower-landing.txt` |
| Terra knocked out, yet sitting upright | B |
| The prologue's music stops after its first scene (found 2026-12-29 in test7): the scene's order not to fade it was not read | L: `odd no tune` (a scene waits for a tune while none plays), in the runs from the opening (`story`); kept as `tests/tours/ff6/prologue-tune.txt` |

### The parts of the story

The same checks are played with each part's own party and rules, since each part brings a pair the others lack. FFVI:

| Part | The pairs to expect there |
|---|---|
| Narshe, the opening | armor × every opening, KO and menu; riders in scenes; guards that ambush; the Whelk's parts and talk |
| Moogles' defence | three parties × switching, a leader who falls, foes met by walking into them, Moogles' gear and commands |
| Figaro, South Figaro, Mt. Kolts | chocobo × fights and scenes; Tools; the castle that dives; Vargas: a hero who joins in the fight, Blitz as its end |
| Lethe River | fights on the raft × openings, KO, Auto-Battle; Banon falling ends it; Ultros' talk; Sabin leaves |
| Locke's part | disguises × scenes, shops, fights; Celes joins as Runic's lesson; stealing the clothes |
| Sabin's part | Shadow leaving after a fight; the camp's armor again, with three on board; ghosts who join; running from the train; the leap from the falls; the Veldt, Gau and Rage |
| Narshe's battle | three parties × Kefka's soldiers, the snow; party forming before a fight |
| Zozo, the Opera | the clock; the letter; duel and dance × the countdown; Ultros' fight with a timer over it |
| Vector, Magitek Factory | espers × commands; the mine cart's fights in a row; Number 024 and 128's parts; the Cranes |
| Sealed Gate, Thamasa | Terra alone; Strago and Relm × Lore and Sketch; the burning house's flames as foes; Interceptor |
| Floating Continent | three heroes, Shadow × waiting for him with the countdown; Ultima Weapon; Gestahl and Kefka |
| World of Ruin, alone | Celes alone × Cid; fish; one hero × pincers and side attacks; Tentacles that hold someone |
| Finding the others | the airship × each landing; Mog, Gogo, Umaro (no menu); Phoenix Cave with two parties; the Coliseum; Cyan's dream; the ancient castle; the dragons |
| Kefka's Tower to the end | three parties × switches and weights; the statues; the last fight's order, those who fall in it; the ending for each who is missing |

Before another game is begun, its own table is written the same way: the parts of its
story down the side, what only that part mixes beside them.

**Closed when** `tools/interact.py N` runs through every check and every part with no finding
that isn't explained in `STATUS.md`, each of the twelve bugs above is found when put back,
and each kind of pair has a case.

## Tidying the code

**Why:** `script.rs`, `battle.rs` and `field.rs` mix shared commands, one game's
special cases and single scenes' effects in very long functions.

**Steps**, in this order:

1. **Split by subject.** Each of the three becomes a folder of smaller files. For
   scripts: loading, interpreter loop, puppets, and the commands for people,
   screen, sound, party and story.
2. **Break up the giant functions** (`run_code`, `sys_call` and the like): one
   small function per command; the main loop only chooses between them.
3. **Separate the games.** Shared code stays common; each game's special cases go
   into its own file.
4. **Replace bare numbers and `game == N` checks** with the game's data (condition
   types, for example) or named settings per game. The riskiest, so it is last.

**Rules:**

- Tidying changes no behaviour. A bug found on the way is noted in `STATUS.md`
  and fixed in its own commit, never in the same one.
- One small step per commit, pushed when checked.
- Before starting, record a baseline for all six games: self-tests, scene
  replays, fights, and fixed-seed runs with screenshots (kept in `../reference/`,
  never in git). The tool is
  `tools/baseline.py`. Compare after every step. Steps 1 to 3 must match it exactly; in
  step 4 every difference must be explained. A bug's own commit renews the
  baseline where it changes it.
- Speed must not get worse.

**Done when** no function is longer than about 150 lines without a stated reason,
no shared file holds code for a single scene, and the baseline still matches.

**From now on:** new code goes into the right file from the start: what one
game alone does into its own file (`six*.rs`, `five.rs` …), a difference no table
names into a setting in `src/ways.rs`. Shared code never asks which game it is,
and holds no bare condition numbers.

## Updating the skill

**Why:** someone starting on another Pixel Remaster game, with no memory of this
project, can then use the skill instead of finding out again what we know. The skill is
`pixel-remaster-reimplementation`. It is updated, never deleted or made anew.

**Steps**, in this order:

1. **Back up and read.** Copy the skill's folder to a place outside the skills folder.
   Read all of it, and its `TO-ADD.md`. List what is outdated, there twice, missing,
   or true for one game only.
2. **Put it in order.** A short `SKILL.md` that says which page answers what; shared
   pages by topic; one page per game, with only its differences and what hasn't been
   studied; general scripts without hardcoded paths, each with a line on its use.
3. **Write the rules.** Work through the list and `TO-ADD.md`, by the rules below.
4. **Try it.** The checks under *Closed when*.
5. **Report** to the owner: what changed, what was removed, what is unknown for each
   game, and where the backup is.

**Rules:**

- Each rule names its source and the games it was checked in. What was read only
  in FFVI is marked "FFVI only"; a guess is marked `estimated`.
- Wrong or outdated statements are corrected or removed.
- Mistakes that cost time are written down too.
- Link to `MECHANICS.md` instead of copying it.
- Nothing taken from the games goes into it. The skill isn't published.

**Closed when** every script has run once, all links work, ten rules from different
pages were checked against code or data, and five questions about FFV were
answered using only the skill, with any gaps fixed.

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

1. Read `STATUS.md`. Take the first system not closed of the first game not closed,
   or the tidying or the skill if its turn has come (*Order*); each has its own steps and rules.
2. Do its next step. Write counts, not impressions.
3. After each fix: `sidebyside.py ours`, the self-tests of all six games
   (`ffpr-reimped --play N --self-test FILE`), and the step 2 run of this system.
4. New rules go into `MECHANICS.md`, numbers into `mechanics.json`. What would help
   with another Pixel Remaster game gets one line in `TO-ADD.md`, in the skill's folder.
5. Before stopping, update `STATUS.md`: counts, what is open, what comes next.

**Staying on course:**

- Before each push, write in the commit message which system the change belongs to
  and how it helps close it. If it belongs to another system, it should have been a
  line in `STATUS.md`, unless it stops the game from being played.
- Don't start a second topic while the first is unpushed.
- The reviewer also answers: does this change belong to the current system?
- Keep the "Now:" line in `STATUS.md` and the checkboxes of the running pull request up to date (VI: #68).

**Don't:** fix by eye what can be measured · fix one scene when the data shows
forty like it · call something done without the run that shows it · write
another list of requests: findings go into `STATUS.md`.
