# The code: its shape and its rules

Every change to the code keeps to this page, a one-line bug fix too. `tools/discipline.py` checks what a program
can check; the rest is for whoever writes and whoever reviews. How to proceed is in `docs/GUIDE.md`.

## In short

1. **Find the place first.** Look for what already does it (`grep`, the map below). Extend that; don't write a second one.
2. **Fix the rule, not the case.** No scene, map or monster gets a line of its own in shared code.
3. **One subject a file, one job a function.** Below 1000 lines and 150 lines; aim for 300 and 60.
4. **Shared code never asks which game it is.** The data says it, or a named setting in `data/ways.rs`.
5. **Nothing is worked out again that hasn't changed.** Sixty times a second is a loop.
6. **Behaviour and shape never change in one commit.**
7. **`tools/discipline.py` passes** before every commit. Its list of exceptions only gets shorter.

## The map

Each folder may use those above it and none below it. From `game/` on they are one group: the running
game, whose parts may use each other. Only `lib.rs` uses `testing/`.

| Folder in `src/` | What it is for |
|---|---|
| `base/` | what knows nothing of games: dice, helper threads, look-ups by name (`names`), the clock, the `FFPR_…` switches, where installs are, records (`trace`, `pace`, `watch`) |
| `import/` | reads an installed game and writes `gamedata/`: bundles, sounds, effects |
| `draw/` | pictures and letters: `gfx`, water, glowing tiles, washes and dyes |
| `fx/` | battle effects: what moves (`mod`), how its dots are painted (`paint`, `quick`, `lean`, `bend`) |
| `device/` | window, pads, fingers, speaker, Android |
| `data/` | the original's tables and texts; `ways.rs`: how the games differ |
| `rules/` | the party and its numbers, nothing on the screen |
| `world/` | maps, small maps, the ground from the air |
| `game/` | `Game`, the frame, what every page shares (`ui`), the 2nd display |
| `field/` `script/` `battle/` | walking about; scenes; fights |
| `screens/` | menus, shops, settings, title, saves |
| `opera/` | FFVI's opera |
| `testing/` | tours, self-test, story robot, watcher, speed test |

**One game's own code** is in a file named for it (`six_*.rs`, `five.rs`, `one.rs` …), in the folder of its subject.
Shared code reaches it through a setting (`g.d.ways.…`), never through a number of a game, a scene or a map.

**Where does it go?**

| It is … | Place |
|---|---|
| a number or rule read off the original | `MECHANICS.md` first, then the code that uses it; numbers in `mechanics.json` or a named constant beside their use |
| a difference between games that a table names | read that table |
| a difference no table names | a named setting in `data/ways.rs`, saying what differs, not who |
| a new scene command | one function in the file of its subject in `script/`, one line in the list that chooses |
| a new menu page | its own file in `screens/`, from the pieces in `game/ui.rs` |
| a button, a key, what it stands for | `device/binds.rs` |
| a choice from a list | `game/lists.rs` (`roll`, `roll_pages`, `pairs`); never a loop of its own with UP, DOWN, OK and BACK |
| letters of another size for a moment | `gfx::small`, `gfx::sized` |
| a line for tests to print | `note!(trace: …)`, `note!(tour: …)` |
| a switch for tests | `base/switches.rs`, with a line on what it does |
| a check of what is on the screen | `battle/watching.rs`, `field/watching.rs` or a case, not the game itself |

## Writing

- **Names** say what a thing is in the game's own terms. A file begins with `//!`: what it is for. A public function
  has a line saying what it gives, unless its name does. Comments say why, with the source of a number
  (class of the original, case, `estimated`), never what the next line does.
- **Functions** do one thing at one level. Three levels of indentation are normal, six are a sign to split: return early,
  name the condition, give the inner loop its own function. Many arguments that travel together become a struct.
- **No bare numbers** for conditions, commands, keys or colours: a constant or an enum with a name.
- **State** has one owner. No new `static` that changes and no copy of something another struct holds: read it there.
  What is set for a moment (letters' size, a clip) is set by a function that puts it back itself.
- **Errors.** What a player's files or devices can cause is handled and said on the screen. `unwrap` only where it can't fail,
  and then it is plain why. Data missing for a picture draws nothing; it never stops the game.
- **`unsafe`** only in `device/`, `base/crew.rs`, `base/clock.rs` and where listed in the gate, each with `// SAFETY:`.
- **Dependencies:** four, and no new one without the owner.
- **Format and lints:** `cargo fmt`, `cargo clippy` without a warning. An `#[allow]` stands at the one item, with its reason.
- **The converter (`import/`) never drops anything silently.** What it doesn't understand is kept in the converted file and
  reported. (A rule for every change from now on; the code there doesn't do it yet, nor does the report exist: `docs/GUIDE.md`.)

## Speed

The smallest machine is an H700 handheld: 16.6 ms a picture, of which work should take under 8.

- In what runs for every picture: no reading of files, no text put together or looked up by name for every dot, tile or
  object, no copy of a whole picture that could be avoided. Work it out once, when what it depends on changes.
- What stands still is painted once and kept, with exactly what it depends on as its key.
- The inner loop over dots has no choice in it that could be made before the loop; rows are copied whole where nothing is mixed.
- **Measure before and after** (`tools/runall.py N … --pace`, `ffpr-reimped --speed 6`). A change for speed that can't be measured is
  taken back. The picture must stay the same to the dot.

## Changing code

**A bug fix:** find the kind (GUIDE.md) → find its place here → change the rule in one place → its case or unit test →
`tools/discipline.py`. If the place is too tangled to change safely, first reshape it in a commit of its own.

**Reshaping** changes no behaviour, and that is shown, not believed. A file that grew too long is split by subject into
child modules (`platform/events.rs`), in a commit that only moves:

    python3 -I tools/moved.py                          every line still there, only elsewhere
    python3 -I tools/discipline.py                     format, lints, the rules above; seconds
    python3 -I tools/baseline.py check --quick         traces, sounds and every picture, six games; after each step
    python3 -I tools/baseline.py check                 the whole of it; at the end

A difference is a mistake or a bug found: the first is repaired, the second goes into `STATUS.md` and gets its own commit,
which says why the baseline changes.

**The reviewer asks:** Is it in the right place? Was there one already? Is it the rule or the case? Does a game's number,
a scene's name, a new global or a second copy come in? Does it cost anything in every picture? Is it shown in all six games?

**An exception** (`tools/discipline.toml`) needs a reason and is as narrow as it can be: one function, one file. The gate fails when
one is no longer needed, so the list can only shrink.
