# Tools

When to use them is in `../docs/GUIDE.md`, and for changes to code in `../CODEREFERENCE.md`.
Run the Python ones with `python3 -I`. They need nothing beyond Python 3.14,
ImageMagick (`magick`) and `ilspycmd` for reading the original's class names.

| Tool | What it does |
|---|---|
| `discipline.py [--quick]` | **Before every commit:** does the code keep to `../CODEREFERENCE.md`? Format, lints, lengths, layers, repeated code; exceptions with their reasons in `discipline.toml` |
| `moved.py [COMMIT]` | Proves that code was only moved: prints every line that is not the same as in that commit, whichever file it stands in |
| `sweep.py [GAME …]` | Lists the commands, SysCalls, monster-script lines and ability functions the data uses and our code doesn't name. Writes `docs/SWEEP.md` |
| `runall.py GAME scripts\|maps\|battles\|fights\|effects` | Plays every one of them in ours, without a window, and lists what goes wrong. `--pace`: also the slowest half second of each, in ms a picture, slowest first (`FFPR_PACE=1` in any tour; `FFPR_LEAN=1..4`: effects at a part of their size, as on a slow machine). `--part K/N`, `--secs S`, `--wait F` |
| `ffpr-reimped --speed 6` | On the machine itself, in its window: visits the heaviest places by itself and writes `speed-ff6.txt` (`src/testing/speed.rs`). Also *Speed Test* in the settings behind the title screen, with the result shown there. `pace NAME` in a tour measures a place the same way |
| `interact.py GAME deeds\|commands\|states\|words\|turns\|buttons\|lists\|walk\|things\|scenes\|story\|parts\|after\|leaving` | System 12: plays what lies where two systems meet, while `src/base/watch.rs` (`FFPR_WATCH=1`, in any tour or robot run) looks at every picture for what is never right and prints `odd KIND: WHAT`. `FFPR_WATCH=FOLDER` (one that exists) also saves a picture of each finding there |
| `ends.py OLD GAME` | plays every scene in an older program and in ours and compares where the party stands afterwards: place, level, way, ride |
| `baseline.py record\|check [--quick] [GAME ...] [KIND ...]` | For reshaping code: plays scripts, maps, fights, self-tests and the story robot in all six games and shows that traces, sounds and every picture are the same as before |
| `aicover.py GAME WAY [SCRIPT …]` | Fights so that the monsters' scripts reach what they haven't yet (`FFPR_COVER=1` prints the lines read), and lists the moves never reached. The ways: at its top |
| `scene.py GAME NAME` | What a scene reads, sets, fights and leads to: what a test before it needs |
| `sidebyside.py run\|ours\|record\|list` | Plays a case in the original and in ours and compares them |
| `sounds.py [GAME …] [--list]` | Every sound and tune the tables and scripts ask for: is it there, and is it audible? |
| `compare.py ORIGINAL OURS` | The checks themselves, on two frame logs |
| `original/` | The driver and frame logger inside the original games ([README](original/README.md)) |
| `docs/` | Makes the generated pages: `survey.py ff5\|ff6`, `equipment-ff5.py`, `equipment-ff6.py` |
| `cross/android.sh ffvi\|dev [debug]` | Builds an Android app (`docs/ANDROID.md`) |
| `cross/build.sh linux\|arm\|windows\|android [public]` | Builds a program; `public`: FFVI alone. `cross/build.sh release` makes both sets for all four systems. The app is signed with the owner's key (`~/Android/keys`, never in git) and refused if it holds anything unknown (`cross/android.sh`) |
| `lib.py` | What the tools share: paths, tables, running a tour |

The program tests itself too: `ffpr-reimped --play N --self-test FILE` (new game, walk,
fight, menu), and `FFPR_TOUR=FILE ffpr-reimped --play N [--at MAP:POINT]` plays a list of
orders without a window, as fast as it can (all orders: `Tour` in
`src/testing/selftest.rs`). `FFPR_TRACE=1` prints scripts and whatever isn't handled.
`FFPR_GLASS=1080x2400:FILE.png` (with `SDL_VIDEODRIVER=dummy`, not in a tour) plays on a window of that size
and saves what is on it every second: for how displays and touch buttons are placed (`src/device/layout.rs`).
`FFPR_TOUCH=1 FFPR_TURN=97` turns the phone every 97 pictures of any run without a window: with `baseline.py record` into a
folder of its own (`FFPR_KEPT`), it plays everything that way; a crash shows as `panicked` in what is kept.
`FFPR_APART=1` acts as if the device had another screen for the 2nd display. In the emulator:
`adb shell settings put global overlay_display_devices 1240x1080/320` (`none` takes it away).
Use `cargo build --profile fast` for testing: built in seconds, nearly as fast.


## Playing the story by itself

`FFPR_STORY=<frames> target/fast/ffpr-reimped --play 6` starts a new game and walks on by the game's own
rules (`src/testing/robot.rs`): it prefers what it hasn't tried since a story flag last changed, fights by
itself (nobody falls, every blow fells) and prints each map, scene and flag. It stops when a scene
hangs for three minutes or when nothing new happens, and says where. Maps aren't drawn meanwhile.
It looks into scenes for the one that sets a new flag, and `src/testing/compass.rs` tells it which doors lead
towards maps with such scenes.

- `FFPR_SAVES_OK=1` lets a tour save and load again: into `/tmp/ffpr-test-<process>`, never the player's files (delete it afterwards);
- `FFPR_TRACE=1` also prints each choice; `FFPR_SEED=n` chooses otherwise (for a tour: other dice);
- `FFPR_PATIENCE=n` how many tries without a new flag before it gives up (400).
- to start it later in the story, let a tour hand over to it (`FFPR_TOUR=file`): `upto 90` (FFVI's
  story flags 0 to 90), `setflag`, `party`, `ship KIND MAP X Y`, `goto`, then `story FRAMES`;
- `reach` in a tour lists every event, door and person the party can walk to from where it stands, with the steps;
- in a fight a tour can say `cast MOVE` (the next hero to act does that move to the first foe;
  `cast MOVE 1`: to themselves), or `use CONTENT` (uses that thing on the first foe);
- `via GOAL / GOAL …` lets the robot take those goals in order, named as `reach` prints them (`via Event(822) / Swap / Exit(499, 3)`);
- `steer ID` turns the flying airship towards a thing on the world map;
- `trance N`: Terra knows Trance and has N points for it;
- `wear CID CONTENT PLACE` puts a thing on a member (place 0 the right hand, 1 the left);
- it boards the airship, chooses where to land by the game's rules (the flight itself is skipped),
  and changes between FFVI's parties.

## Cases

`tests/cases/ffN/NAME.toml`; the format is at the top of `sidebyside.py`. The
words of a case mean the same in both games:

| Word | |
|---|---|
| `party 2:7 1:5` · `item CONTENT N` · `gil N` · `strong` | who, at which level (in the original they also count as having joined); the bag; 9999 HP |
| `equip CID SLOT CONTENT` | someone wears it (1 and 2 the hands, 5 and 6 the relics). A relic that changes a command needs `original: command CID FROM TO` too |
| `button N`, `key SCANCODE` | (ours) the button or key pressed while a settings page waits for one |
| `beaten MONSTER` | (ours) one more of these beaten, for the Bestiary |
| `look BRIGHTNESS CLASSIC [1]` | the picture's brightness (50 the usual) and the Classic display (0 or 1); no setting is changed in the original; 1: ours shows FFVI's worlds in the original's colours |
| `wound CID HP MP [CONDITION]` | someone's HP and MP now, and a condition they carry; no HP is a knock-out |
| `original: learn CID ABILITY` · `ours: learn ABILITY MEMBER` | someone knows a move (a dance, a Lore …); members count from 0 |
| `herohp N` | ours only: the party is down to N HP each |
| `foehp N` | in a fight: the foes at N HP at most, for a boss's next stage; ours only: `N%`, and `N K` for the Kth standing foe alone |
| `foes PARTY MONSTER X Y …` | who is in that formation from now on, in this run only; it opens plainly |
| `act ABILITY WHO AT` | someone in the fight does that move at once: `h1` to `h4` the heroes, `f1` to `f9` the foes, `heroes` and `foes` a whole side (ours: FFVI only). A number after it repeats the move; everyone is made well before each, and a line `left …` says what the one before did |
| `equip MEMBER SLOT CONTENT` | puts a thing on someone (original only; the order list doesn't change with it). Ours: `relic ARMOR` for the leader |
| | The first `act` of a fight gets lost in the original: begin with a throwaway one (`act 11 h3 h3`) before `log on`. Things for a fight: `item` before `battle` |
| | To compare chances and damage: `act … TIMES` and `checks = ["blows"]`, which compares how often it works, HP, MP and conditions over all repeats (`many-blows`, `many-dodges`, `many-foes`, `many-states`). End with a throwaway `act`: it prints the last one's line |
| | To compare what a fight teaches: `owned` before and after it, and `checks = ["learns"]` (`learn-lore`) |
| `still` | the foes let their turns go by, until `still 0` (ours: FFVI only) |
| `endbattle` | the fight is over, as if the party had fled |
| `row HERO front` or `back` | the row someone stands in |
| `frail` | ours only: one blow kills a foe |
| `owned` | prints the known abilities of each in the party |
| `opening N` | ours only, FFVI: the next fights open so (2 back, 3 pincer, 4 side, 5 first strike; 0 by the dice) |
| `undying [2]` · `auto 0\|1` · `fell PLACE` | ours only: the party's HP come back at once (2: the foes' too); fights by itself; that foe falls |
| `notunes` · `autosave` | ours only: scenes don't wait for a moment of the music (the ending); saves as a door does, in the test's own folder |
| `wield WEAPON [HAND]` · `relic ARMOR` | ours only: the first member holds that weapon (its row; hand 0 or 1) or wears that relic |
| `anew` | ours only: a fresh game, for several tests in one run |
| `cond h1\|f1 ROW` | ours only: that hero or foe gets the condition of this row (5 in FFVI: knocked out) |
| `state` | what the party stands on: save point, layer |
| `level` | ours only, after `gotocell`: the party takes the level of the thing it stands on |
| `trance` | FFVI: Terra has learnt Trance |
| `join CID` · `leave CID` | ours only: someone joins or leaves the party |
| `flag S1:41 1` | a story flag (S1–S4) or treasure (T1) |
| `goto MAP POINT [SCRIPT]` · `gotocell MAP X Y [DIR]` | the game's own map change; SCRIPT comes with the map, and only then does its camera move in the original |
| `ents` | print the camera and everyone and everything standing on the map |
| `entities EVENTFILE` | the people of that list of the map (`ev_…`) take their places |
| `script NAME` · `battle PARTY [BG]` | plays a scene; starts a fight |
| `nofight` | from now on a scene ends where its fight would begin (the original can't begin one from a scene while it may not save) |
| `walk DIR N` · `press KEY …` · `wait S` · `until free\|battle\|command\|event S` | playing |
| `wayout MAP POINT` | ours only: where Teleport leads from here (walking in sets it, `goto` doesn't) |
| `strike WHO CONTENT` · `throw WHO CONTENT` | someone alone strikes once with that weapon, or throws it; every picture of it, in both, goes to `~/.cache/ffpr-strikes/ffN/CONTENT-orig-NNNN.png` and `-ours-` (`WHO:LEVEL` for another level than 20). FFVI's 81 looks take the original about an hour (`strikes-1` to `strikes-8`) |
| `original: pace N` · `original: until strike S` | each picture is exactly 1/N s of the game's time, however slow the recording (0: as usual); waits until a hero moves. `speed` does nothing in fights of FFVI, which sets its own |
| `original: popup yes\|no` | answers a Yes / No box that ignores the driver's keys |
| `log on\|off` · `shot NAME` | the frame log and pictures that are compared |
| `below N` · `page` · `tap X Y` · `turn` | ours only: the 2nd display off (0), below (1), right (2); its other page; a click on it. `turn` turns the phone (with `FFPR_TOUCH=1`, which also gives a window touch buttons for the mouse). `shot` then saves its picture too, as `NAME-2nd.png`. `FFPR_SECOND=1` switches it on for any run |
| `original: …` · `ours: …` | one side only, in its own words |

No save game is used or written. While the driver runs, the original's saving,
cloud and achievements are refused.

Recordings are made from the owner's games, so they stay out of git:
`../../reference/runs/ffN/CASE/`. A recording counts only while the case's
steps are the same; a changed case is recorded again.

**Memory.** The tools start only as many games at once as leaves 3 GB free (`workers()` in `lib.py`; `WORKERS=n`
decides instead). Run one long test at a time, none beside an original, and with `TMPDIR` on the disk where `/tmp` is memory.

`FFPR_BIN=FILE` makes the tools use that copy of the program, so building doesn't
disturb a long run. `ents` starts with `ahead`: whom OK would act on.
