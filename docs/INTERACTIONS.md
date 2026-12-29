# System interactions (system 12)

The checks and lists of system 12 of `GUIDE.md`; `tools/interact.py` plays them.

**Why:** systems 1 to 11 try one thing at a time. The bugs that players find lie
where two meet: armor *and* a pincer, a talk *and* the fight's clock, a scene's
actor *and* the leader it stands for. Each part was right alone.

**How:** a program builds the pairs from the data and plays them, by the way a
player gets there: a natural turn, not `act`; a choice in the menu; a scene
begun from the tile that begins it. It looks for the things listed here that are never
right, so nobody has to know in advance what is wrong. Then the four steps as for every system.

## The checks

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

## What it is measured by: the bugs of 2026-12-28

The bugs the owner found in the first hours of play, and those its own first run found. The step is only good if it finds all of these again; put one back to try it.

| Bug | Found by |
|---|---|
| A confused guard goes on striking the heroes | D |
| Upright lines in the guard's slash (seen only in his own turn, not by `act`) | F, and its test in `src/fx/mod.rs` |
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

## The parts of the story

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
that isn't explained in `STATUS.md`, each bug of the second table is found when put back,
and each kind of pair has a case.
