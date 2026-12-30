# Where each game stands

Kept up to date by whoever works on it; how to work is in `GUIDE.md`. Numbers
come from the tools, on the date given.

**FFVI can be played from start to end; eleven of its twelve systems are closed** (2026-12-29). System 7 was reopened on
2026-12-30 and now means all battle animations: the 91 weapons are done; spells, summons, items, commands and monsters are
still to be laid beside the original. Releases come in two versions: the developer's with
all six games, and the public one with FFVI alone (`--features public`).

**The code audit is done** (2026-12-29) and merged: `AUDIT.md` has its goals and numbers.
**v0.9.1 is published** (2026-12-30; v0.9.0 the day before).

**Now:** the report of what the extractor leaves out (`GUIDE.md`; the tool isn't built yet), FFVI's first, together with asking
which games to copy. **Then** the rest of system 7 for FFVI, then FFV, system 1.

**In v0.9.1,** four more reports from the owner's playing, fixed for all six games:
- Flights of effects begin and end where the data says and turn with their way (the Boomerang; FFV's arrow couldn't be seen at all). The effects
  are copied anew for it (format 26, now 27), so an installed game asks for its folder again.
- No fanfare after fights marked so (the moogles' defence): the map's tune goes on.
- What an effect turned dark for good stays dark (the end of Terra's memory).
- The 2nd display tells all about the foes, or only what Libra has shown ("Foe Details").

**Checked:** each of FFVI's 91 weapons against the original (cases `strikes-1` to `-9`, `throw-stars`, `strike-fist`). I to V's follow in system 7 of each game. Fixed on the way:
- Slashes that never faded (Assassin's Dagger, claws and others): their movement lies in another effect's file. Copied anew: format 27.
- Critical hits of all six games: the flash's moment, length and strength come from the data.
- Sparks on the wrong side of the stroke, in 34 effects of III to VI (katanas, brushes, flame sword, Aeroga, Razor Gale).
- Bursts and rays that pointed backwards: 630 parts in the six games (thrown stars, Prismatic Flash, Bushido, Blitz).
- Thrown stars: swish, trail, sounds and moment of the damage. Light trails no longer start in the middle of the picture (67 effects of IV to VI).
- The window naming a move has the original's width.
- The Ultima Weapon shows its three blades by the damage and the fan it leaves; dice no longer show in the hand.
- The bright white middle of bursts: a part with a third material is drawn twice (154 parts in I, II, IV and VI).
- Thunder Blade turns its target gold: a weapon's effect may colour the one it hits, as a spell's does.
- Sparks of spears and thrusting claws fly further ahead (a stretched part's pivot, six games).
- Dice are thrown from a step forward.

## System 7 for FFVI: what is recorded

"Seen" = the effect's name is in some recording of the original (counted 2026-12-30, about right); "film" = slowed and laid beside
ours, which is what counts. 466 different effects of abilities, 66 of them seen.

| Group | Effects | Seen | Film |
|---|---|---|---|
| Weapons (91) | all | all | **done** |
| Monsters' plain hits | 9 | 9 | open |
| White and grey magic | 30 | 3 | open |
| Black magic | 24 | 6 | open |
| Espers | 27 | 4 | open |
| Items | 29 | 4 | open |
| Lores | 23 | 4 | open |
| Bushido | 14 | 4 | open |
| Blitz | 8 | 2 | open |
| Magitek | 8 | 2 | open |
| Dances | 24 | 2 | open |
| Desperation attacks | 13 | 3 | open |
| Monsters' abilities (types 3 and 13; scrolls and tools among them) | 133 | 30 | open |
| Without a name (type 35) | 164 | 3 | open, to be sorted first |
| Single moves: Jump, Steal, Control, Leap, Revert, Slot, others | about 40 | about half | open |
| Being hit, dodging, conditions, dying, winning | not counted | parts | open |

The rest was filmed in the original on 2026-12-30: about 540 films in `../reference/runs/ff6-moves/`. **Begin with its `README.md`**;
`INDEX.tsv` there says what each film shows, `EARLIER.tsv` which older recording has the effects left out. Nearly all are still to be
looked at: check that each shows its move, then film ours and compare. Not filmed: fleeing, conditions wearing off by themselves.

I to V: only a few weapons and the first fights are recorded. Every weapon of each game is still to be filmed, as FFVI's 91
were, and then the groups above.

## Systems

Closed = every item runs, every kind has a measured rule, its cases pass.

| # | System | VI | V | IV | III | II | I |
|---|---|---|---|---|---|---|---|
| 1 | Scene scripts | **closed 2026-12-26** | open | open | open | open | open |
| 2 | Story progress | **closed 2026-12-26** | open | open | open | open | open |
| 3 | Field sprites | **closed 2026-12-27** | open | open | open | open | open |
| 4 | Maps | **closed 2026-12-27** | open | open | open | open | open |
| 5 | Battle layout | **closed 2026-12-27** | open | open | open | open | open |
| 6 | Monster scripts | **closed 2026-12-27** | open | open | open | open | open |
| 7 | Battle animations | reopened 2026-12-30 (weapons done) | open | open | open | open | open |
| 8 | Battle rules | **closed 2026-12-27** | open | open | open | open | open |
| 9 | The game's own | **closed 2026-12-27** | open | not begun | not begun | not begun | open |
| 10 | Menus | **closed 2026-12-28** | open | open | open | open | open |
| 11 | Sound | **closed 2026-12-28** | open | open | open | open | open |
| 12 | System interactions | **closed 2026-12-29** | open | open | open | open | open |

**FFVI plays from start to end (2026-12-26).** Three runs of the story robot began at the
opening with nothing set (`FFPR_STORY=9000000`, `FFPR_SEED` 1 to 3). Two reached THE END and the title
again, after 2.25 and 2.46 million frames, without a stop or a crash. The third had wandered into the
Phoenix Cave, which nobody needs for the ending, and can't solve its two-party
puzzle; the solution kept in `tests/tours/ff6/phoenix-cave.txt` still goes through. What the runs
don't show: in them nobody falls and every blow fells, so how hard the fights are is system 8's.

**Found while tidying the code (2026-12-26)**, fixed on their own:
- All games: a figure without the animation asked for showed a random one, another on each start. Now
  always the same (which one the original takes is not known: `estimated`).
- V: map 492 crashed the game when entered: its water names tiles its sheet doesn't have. They show nothing now.
- Sixteen rows of `map` have no files (III 186, 196, 202, 224, 302, 303; V 329, 570 to 575, 594; VI 602, 603);
  the baseline leaves them out.

Found on the way, still open:
- System 12, III: the story robot needs about 700 s for 60,000 frames, I needs 27 s. Not from the tidying.

FFI's systems haven't been through the
four steps either. FFI has been played and compared the most.

## First full run of our build (2026-12-25, `tools/runall.py`)

All there are / with something to look at:

| | VI | V | IV | III | II | I |
|---|---|---|---|---|---|---|
| Scene scripts | 2637 / 5 (*) | 2467 / 633 | 885 / 282 | 810 / 219 | 514 / 131 | 492 / 30 |
| Maps | 649 / 102 | 643 / 160 | 353 / 113 | 361 / 114 | 347 / 178 | 130 / 2 |
| Formations | 1071 / 9 | 658 / 1 | 476 / 1 | 568 / 0 | 1183 / 0 | 830 / 0 |

What the numbers do and don't say:

- (*) VI again on 2026-12-26, with longer limits (`--wait 90000`) and the fights inside scenes
  fought: 2623 of 2637 reach their end with nothing to report. The other 14 are explained:
  four lead to `sc_map_30501_2`, a file the original doesn't have either; ten are the engine's own
  steps for landing, taking off, boarding and switching parties (`sc_e_bjlanding`, `sc_e_fatakeoff`,
  `sc_sht_corps_after` …), which no script starts and `field/` does itself.
- **Scripts** were started from a new game with no story behind them. Many stop
  because the people or flags they need aren't there. The commands "not handled"
  are real gaps. Lists: `../../reference/runs/ffN/all-*.txt`.
- **Maps:** nearly all of these name a set-up script that has no file. In VI, V
  and III a few maps have no files at all, and ours stops there.
- **Formations** only shows monsters off the screen or on top of each other. That
  they stand where the original puts them is a case's job, and so far only VI's do.

## Differences on purpose

- **Screen.** 640×480 (4:3), so the field shows 240 rows where the original
  shows 180. People the original keeps out of sight stay out of sight. Menus
  and battle windows have our own layout with larger letters.
- **Name entry** works with a pad; the original wants a keyboard.
- **Code-drawn extras** of FFV that its data doesn't carry (tutorial pages, the
  elder tree close-up, ending camera offsets, epilogue pictures) are skipped.
- **Languages** that need the game's encrypted fonts (Japanese, Korean,
  Russian, Thai, Chinese) aren't offered.

## Known and open

By system. A finding goes here, not into the fix of something else.

**1 Scene scripts**

**System 1 is closed for VI (2026-12-26).** All 2637 scenes were run again: 2623 reach their end, the other
14 are the ones explained above, and its 13 cases pass. (`sc_e_0315_1`, the opera's first act, needs about
a minute by itself; `runall.py` stops it early when many run at once.) Some rules are read in the original's
code or were watched by eye instead of recorded; the lines below say which.

Found on the way, belonging to other systems: the capital's searchlights (7), the cost of filmed layers (12).


Layers over and under the map are drawn since 2026-12-25. Still open there:
- the cost of filmed layers on the H700 isn't measured (`ffpr-reimped --speed 6`, system 12).
  with the floor alone, and on some maps nothing. The boarding signs over vehicles on the world maps aren't drawn
  (the original puts the vehicle's own sign over the hero standing on it; not photographed).
- VI: getting off a chocobo is compared (case `chocobo-off`): the rider hops down to the bird's left.

- VI, fixed 2026-12-25: the Serpent Trench and the mine cart started their stretch
  over for ever, because area variables were lost on a map change inside the area.
- VI: scenes aboard the airship turn, climb and bank as the original's; world, sky and
  haze follow its camera (MECHANICS.md, The world and the airship). Flown by hand it
  steers as the original: OK ahead, sides turn, down climbs, up sinks, BACK lands, the
  menu button goes inside. Open: the capital's searchlights
  lack their beams (a kind of mesh the extractor doesn't read; system 7).
- VI: the story's own battle scripts (`sc_b_*`) run (`src/battle/story.rs`). Played to
  their end in ours: 0036, 0055 (Vargas), 0065, 0067 and 0071 (Locke's clothes), 0017,
  0086, 0115, 0460_1, 0547 (Relm and Ultros), 0555_1, 0555_2. Compared with the original:
  0555_2, 0067, 0071. A script with an order we don't know is left alone as a whole.
  The bosses' own (2000 to 2029, 0709_1, 0939) run since 2026-12-25 and every one was fought
  to its end (`tools/runall.py 6 fights`); not compared with the original on screen yet.
  Left alone: 0738 (no formation uses it).
  0239 (Gau on the Veldt) plays: meeting, both ways of joining, being chased off, Leap.
- VI: the last fight (2022) plays through its four rounds as in the original. Open: the
  screen that puts all fighters in order (ours takes the four chosen, then the reserve).
- All games: a scene's second set of people no longer sends the first away (2026-12-25). It had
  made the exits of Narshe's light mine vanish for good, so the story couldn't go on there.
- Which cases check something: the fight cases of VI hold the heroes' resting places since 2026-12-26
  (`rests` in `tools/compare.py`); most field cases and the pictures are still looked at by hand.
  Not yet matching: `do-rage` (226 for the original, 218 ours) and `do-item`/`do-lore` (another formation drawn).
- VI: effect 2912 strikes the heroes in the order of a list in the code (`Current.PlayEffect2912InOrder`);
  ours takes the party's order.
- All games (7): the multiplying tint has half its strength on a foe while some state of theirs holds
  (`EffectReactionMultiplicationColor.StartReaction`, the interface's tenth question); which one is unread.
- VI, since 2026-12-26 compared with the original: Kefka's poses in 0460 and the red backdrop in 0555
  (`tests/cases/ff6/kefka-espers`, `kefka-leo`). The second half of 0460 (his fright) is only read in the code.
- VI, 2026-12-26: the Serpent Trench and the mine cart follow the original's recorded paths, and the
  Trench's forks ask left or right. Not drawn: the world's small map in the corner during the ride (10).
- VI: the split-party fights work: foes walk their routes (move type 3), meet
  whichever party stands in the way, and a lost fight goes on. The foes' pace is read
  in the original's code (MECHANICS.md), not filmed: a scene the driver starts doesn't
  fill the original's map with them.
- II, IV, V: ScreenEffect 2 (the wave from one place) isn't drawn.
- V: leaving vehicles. IV: `OnTheVehicle`, the
  Enterprise. III: chocobos, choosing an item, "is a Thief here", guests. II: every
  keyword question (`NbrAsk`, `NbrSelect`: 63 scenes) and paying at inns.
- VI: the opera is performed (`opera/mod.rs`; its stage is imported by `import/opera.rs`): the four
  acts with their camera, cast, songs, texts and questions, a mistake and its end. Set beside the original
  (`tests/cases/ff6/opera*.toml`). The light is the original's
  (`opera/light.rs`); its flames, beams, dust and shooting star too (`opera/films.rs`), 2026-12-26.
  The owner watched the star in both games and found it fine (no recording of the original).
  The effects cost 3.7 ms a picture on the PC (9.5 to 13.2 in the second act); not tried on the handheld.
- VI: Mog's puppet swap in the opera and where split parties are placed are
  fixed code in the original. See `ff6/AUDIT.md`.

**2 Story progress**
- VI: closed 2026-12-26 (see the top). Kept: the robot's run from the opening, and the tours in `tests/tours/ff6`.
- VI, 2026-12-25: from Vector on (`upto 183`) through the Magitek factory, the escape, Zozo, Narshe,
  the Cave to the Sealed Gate, the gate, the banquet, Thamasa and on to the Floating Continent's flags
  (217 to 229, 255).
- Fixed there: the Cave to the Sealed Gate couldn't be crossed. Its floor never moved, and tiles held
  part of the way through their change (`CueAnim` 0.5; 27 maps of IV, V and VI) showed their last picture.
- `FFPR_STORY` plays the story by itself (tools/README.md). VI, 2026-12-25: from the opening to
  scenario flag 90 with nobody's help: Narshe, Figaro and its dive, Mt. Kolts, the raft, Terra's way
  through the light mine, Locke's through South Figaro, and into Sabin's. Started at the Imperial
  camp (`upto 90`) it plays on through Doma, the Phantom Train, the Falls, Mobliz, Gau on the Veldt
  and the Serpent Trench to Nikeah, the three-way split, the defence of Narshe and Zozo's town.
  Zozo itself from its third house up over the roofs, past Dadaluma to Terra, the opera
  (its performance skipped), the rafters, Setzer's airship and Vector, into the Magitek factory.
- Fixed there, 2026-12-25: FFVI's questions with answers of their own (110 of them: Zozo's clock,
  the Emperor's banquet, the ferries, the auction …) only offered Yes and No, so a third answer could
  never be given. All games: the box, the answer first pointed at, no button before it
  (`tests/cases/ff*/question*.toml`).
- Fixed there: Zozo's clock couldn't be solved (scripts could set a variable, not add to it);
  scenes healed and changed only the party, never one person or the reserve; scripted fights always
  took the first line-up; monsters from FFII on had none of the conditions they are born with.
- 2026-12-26: the main story has been played to its end by the robot, in stretches that each start from a
  set state (not yet in one go from the opening): Floating Continent, Solitary Island, Tzen, Figaro,
  the tomb and the Falcon; Kefka's Tower with its three parties (from flag 215, `FFPR_SEED=1`), the last
  battle (parties at level 60, automatic fights) and the ending up to the title. All of the World of
  Ruin's side stories have been seen through too, each from a set state: every ScenarioFlag2 that a script
  sets. The Phoenix Cave's solution for two parties is kept as `tests/tours/ff6/phoenix-cave.txt`.
- The robot plays from the opening through Zozo and the opera; from Zozo through the opera, Vector
  and the Magitek factory to the meeting at Narshe; and from there (set state, Terra fetched aboard
  the airship) through the Sealed Gate and the banquet (2026-12-26). Two runs from the opening itself,
  with nothing set, have reached the Floating Continent, where the robot took the way back aboard over
  and over; it now declines, and from a set state goes on into the World of Ruin.
- Fixed there, 2026-12-26 (found by the robot): nobody got out of Vector again once the Guardian stood at its
  gate. `EncountBoss`'s tile is where the picture closes in, not where the party stands afterwards (all games).
- From the opening, nothing set, the robot now crosses the Floating Continent and most of the World of Ruin.
- Fixed there, 2026-12-26: the three-party screen could leave the last party empty.
- Fixed there, 2026-12-26 (found by a review): a save loaded on Cid's island let him die, or gave him his
  health back; Deathgaze went missing after boarding the Falcon on the ground. Open: a save from before
  v0.7 made during Cid's illness has no clock, and he dies in it.
- Fixed there, 2026-12-26: Deathgaze could never be met; it now waits somewhere in the sky. FFIII's world
  edges name its airships in the same way (508 cells each on map 1): to check on FFIII's turn.
- Fixed there, 2026-12-26: floor switches (object kind 30, 17 of them: Phoenix Cave, Kefka's Tower) did
  nothing, so neither place could be finished. Relm's and others' walking routes set the wrong flags;
  Cid's health ran on a guessed clock; the airship's wheel; the party was moved after a boss's scene.
- Fixed there, 2026-12-25: Zozo couldn't be finished. After a jump between its houses the party stood
  on the wrong layer and found the way shut, and Terra couldn't be spoken to. The opera's party now
  always has Celes and Locke in it. In the opera a stand-in of Celes barred Locke's way: only parties
  a scene places (Narshe, the Phoenix Cave, Kefka's Tower) stand about now. On the rafters the
  dancers on the stage below blocked the beams. In Vector the soldiers "caught" the party from
  anywhere, over and over, as soon as one reached the end of his patrol.
- Fixed there: after Gau's joining the airship his scene borrows stayed on the Veldt, and one could
  fly off with it (`LoseVehicle`; I to V: only chocobos are given up yet).
- Fixed there: walls, locks, triggers and exits a scene hides or moves now go with it (all six
  games). Before, Narshe's secret entrance opened but let nobody in (the story ended there),
  Figaro Castle couldn't be entered where it resurfaces, and an unlocked door kept its lock.

**3 Field sprites**
- VI, 2026-12-27: the case `shake` fails: in `sc_e_0036_2` the picture jumps 3 dots to each side in ours, 2 in the original (up and
  down it fits). It passed when the system was closed; one of the camera changes of system 4 is likely.

VI's list (2026-12-26; how often its scenes use each way of showing a figure):

| Way | Times | Measured in the original |
|---|---|---|
| Walking by hand, armor, chocobo | - | yes (cases `field-people`, `chocobo`, `chocobo-off`) |
| People who walk by themselves | - | pace yes (Jidoor) |
| `CueAnim`: a held part of a picture row (1, 0, 0.5 … 58 values) | 5371 | yes: it is held, and nothing changes by itself (read) |
| `Move`: direction, tiles, speed number (-1 to 6, 8), with a picture row or without | 6014 | seconds a tile yes for -1, 0, 1, 2, 3 and 6 (case `scene-moves`: as ours, within the log's 0.07 s); 4, 5 and 8 read in the code, as ours (`GetFieldSpriteMoveSecondsPerCell`) |
| `MoveTo`: a tile, with layer and speed | 892 | read in the code, as ours: straight along one way, through everything |
| `PlayAnim`: times played (-1 for ever, 0, 1 to 10), speed, picture row (434 names) | 2241 | yes for people (case `anim-speeds`; the pace of all runs within 0.02 s); map effects take no notice of the speed (read), as ours |
| `Hide`/`Show`: seconds to fade, delay (-0.2 too) | 4976 | read in the code: ours the same since 2026-12-26 (where a fade starts) |
| `Shake` | 450 | yes: size, pace, how long it lasts (cases `shake`, `scene-moves`) |
| `Lerp`: glides and hops | not counted | yes: one hop (case `jump-rocks`), the rest read in the code, as ours |
| `AssignMoveRoute` | 213 | yes: pace and way of the rounds (case `map-routes`) |

- Who steps in place and who stands still follows the original's move types since 2026-12-26, in all six
  games (MECHANICS.md; recorded in III, IV, V and VI: 113 people as the original). Someone a scene has moved stands still until it ends (read in the code, not recorded).

**4 Maps**

**System 4 is closed for VI (2026-12-27).** One map of each of its areas was compared with the original in
pictures (cases `ff6/places-1` to `places-3`, 73 maps), besides the cases on worlds, water, changing tiles, walkers, things
that happen once (`doors`) and brown or blue maps (`memories`). Our picture is 60 rows taller, so it sits elsewhere on
small maps. Read in the code only: walkers of types 2 and 3, below. Fixed with it, in all six games:
- Upper tiles, and the people on them, no longer vanish while the party is on the bottom level. Only FFI has such
  roofs (its scripts open them); in V whole caves had lost their walls' edges.
- In brown memories tiles cover people again, and set pieces, chests and flames are brown too (`affected`).
- Shafts of light add their light instead of covering what is behind them (`shader_type` 1; seen in VI, from the data in I and V).

- Since 2026-12-27, all six games: whoever walks a route, or is sent somewhere by a scene's `Route`, finds the way
  round walls and people as the original does (all nine walkers in Narshe take its very tiles, case `map-routes`;
  before, ours went straight through houses). Leaning on a walker works as recorded (case `push-aside`); before, they
  went straight on, never came back, and nobody changed places. Open: whether the walkers of types 2 and 3 do it in
  the same way on the screen (read in the code only).
- VI, its list (`tools/runall.py 6 maps`, 2026-12-27): 649 rows, 551 without a finding. The other 98 are explained:
  96 name a set-up script that has no file and isn't in the original's `script` table either; 602 and 603
  have no files, and no exit or scene leads there.
- VI: both worlds show from the tilted camera on foot, as in the original (cases `ff6/world-balance`,
  `ff6/world-ruin`). The ground's scale on foot is the
  original's since 2026-12-27, and the sea darkens away from the sun as there.
  So are the small and the large map (all six games: the originals' pictures and signs, `src/world/worldmap.rs`).
- Fixed 2026-12-25, all games: every world but the first was handled as a town (no
  world encounters, vehicles, sea or minimap). `Data::is_world` now tells them by
  name. What a vehicle may cross, where it lands and its tune come from its own row.
- VI: getting off the chocobo sends it home, as on the SNES (estimated).
- V: near pictures (mist, maps 232 and 233) now also show in the brown scenes, in their own colour (estimated).
- III: map 24 has a dark square with a light in it left of the entrance; not looked into.
- V: the red of burning Karnak (`sc_map_20071_after_*`) is washed away at the scene's end in ours; to be compared.
- V: the meteor scene's sky has narrow blue bands at its sides (256 wide, not stretched).
- I: the world's small picture is always the one with the bridge; the ones without it and with the canal open
  (`gps.csv` rows 2 and 3) are never chosen, as no scene names them. How the original picks is to be read.
- I: Cornelia Castle stands off the middle of the town's road on the world map.
- I to V: some maps name a set-up script, or whole maps, that have no file here (VI is explained above). Check
  that the original has none either, and that ours carries on without.

**5 Battle layout**
- V, IV, III and II use our old rows of monsters and heroes. The originals use places of
  their own, already recorded (cases `first-battle`): measure the grid as was done for VI.
- I: party and monsters stand about 6 to 10 dots off the original's places (case `ff1/first-battle`).
- VI, 2026-12-27: one monster of each of the 320 pictures in use stands where the original puts it, to the dot (cases
  `feet-1` to `-6`: six to a fight, in formations made for the test). So do 22 real formations, with those that overlap or
  reach off the screen (`formations-1` to `-3`): the original's do too.
- VI, 2026-12-27: the party in both rows stands to the dot in all four kinds of opening (cases `rows-front`, `-back`, `-pincer`, `-side`).
- VI, 2026-12-27: monsters come in as in the original, by `in_type_id` (cases `ways-in-1` to `-3`). FFV's 7 (monsters
  33, 50 to 54, 334, 376) are brought by effects of their own, still to be read; they slide.

**6 Monster scripts**
- **VI, closed 2026-12-27.** The reader follows the original's code (MECHANICS.md, *How the monsters' scripts run*). `tools/aicover.py`
  counts which moves of the 413 scripts have been reached in fights: all but 65 lines or tables. Of those, some can't be reached in
  the original either; the rest are lines of the same kind as others that were seen (another element, a party of
  low level, an item thrown at Gau or the yeti). Every boss was brought through its stages: the last ones by hand
  (both cranes, Number 024, the Air Force's countdown, Vargas to Sabin's blow, Ultros to Relm's arrival, Long
  Arm's and Visage's last words, the dream brothers' Delta Attack and Laragorn's flight).
- IV: `CounterActAttributeAndForAiTypeId` (22 scripts) isn't handled; V: `ActForConditionTargetV2FinalAttack`. The reader's new rules hold
  there too and aren't checked against those games.
- V, IV, III: moves that turn a monster into another or call one (function 20)
  do nothing. VI's work since 2026-12-25.
- VI: every line the monsters' scripts use is read (2026-12-25); FFV's list: `SWEEP.md`.

**7 Battle effects**
- VI closed 2026-12-27: each of the 574 effects its tables name was played both ways and draws all its parts, but for one
  (`ef_ff6_0000_common_015`) the original has no file for either. Cases `fx-1` to `fx-7`, `opening-*`, `fields-*`.
  What is still open below for VI: 693; a foe that slides off (type 4) is read, not recorded.
- All games, 2026-12-26: the planes effects are filmed on lie in the original's order; two that belong
  behind the fighters were in front. Parts an effect makes or holds on a figure as it moves are drawn
  (307 in VI: Edgar's tools, trails of Bushido and Blitz). A beaten foe goes as in the original: after
  its number, dot by dot, a great one in ten seconds (MECHANICS.md, *How a beaten foe goes*). Compared: Chainsaw, Flash,
  a soldier's and a boss's end in VI. Open: V's last boss, foes that slide off (V, one in VI), the
  cost of the long crumbling on the H700. Reaction kind 27 (a figure nearer or farther: Slam, V's arrows and Kick) is
  built since 2026-12-27; in V not compared. Kind 45 hides the numbers of poison and regeneration for the moment
  someone is swallowed (VI): nothing of ours shows then.
- All games, 2026-12-27: the squares that wipe the field away as a fight opens have the field's colours, mirrored left to
  right as in the original (case `opening-squares`). On the world map the opening blinks white, and in VI it rushes at the party's
  place on the tilted ground, with nobody shown (case `opening-world`).
- All games, 2026-12-27: battlefields move (MECHANICS.md, *Moving battlefields*; cases `fields-1`, `fields-2`): VI's river and
  raft, train roof, mine cart, clouds, falls, dream maze; V's water, torches and ships; IV's 22. In V and IV not compared yet.
  Not built: the last battlefields of IV (23) and V (31), solid scenes with their own camera. Their cost on the H700 (system 12) is unmeasured.
- VI, 2026-12-27: missed targets get no effect, the party makes room for a summon, things thrown fly, Jump goes up and
  comes down later (MECHANICS.md, *What plays when*; cases `fx-1` to `fx-7`). Which effects missed targets get in the
  other five games is unread. V's Jump is still one move that waits half a second out of sight. Whoever can't come down by
  themselves drops back to their place (348). Not built: 693's effect on those it misses (one move of four foes).

**8 Battle rules**
- VI, 2026-12-27: moves done 24 times each in both games (cases `many-blows`, `many-states`, `many-foes`, `many-dodges`, `many-misses`; `sidebyside.py`, `act … TIMES`).
  Found and fixed by it: heroes fought without their own attack, defence and magic defence, and magic defence of armour counted as evasion of
  magic; Poison's condition was rolled a second time; bare hands lacked 10 attack; nobody thawed. Blows at evasion 30 land 76 % of 900 in ours,
  79 % of 180 in the original. A move that a state bars comes to nothing; monsters pick among the heroes by their own game's odds, not FFI's.
- VI, 2026-12-26: Tools, Blitz and Bushido strike with their own power, no longer the weapon's
  (Chainsaw 1929; the original 1774, within its spread; ours was 415).
- VI, 2026-12-25: magic follows the original's code step by step (MECHANICS.md, FFVI's moves).
  New: Shell, sure hits, moves that ignore defence or aren't halved, half against one's own,
  Rasp's MP, Takedown, Stone. So do blows (each hand, Protect, Berserk, elements, species, dice,
  MP blades), the odds of Steal, Sketch and Control, the weapons' added spells and felling blows,
  Ragnarok and Tapir. Until then no weapon cast its spell, and Steal's common and rare things were
  swapped. Libra tells what the original does (III to VI). None of
  it was compared with the original then; blows, spells, hit rates and conditions have been counted since (above), Steal, Sketch and Control not.
- VI, new 2026-12-25 (system 9; MECHANICS.md, "FFVI's heroes with ways of their own"): Umaro fights
  by himself and throws people, Trance can be chosen, runs out and looks right, Interceptor, the
  Black Belt, the rings that cast Shell and Protect, imps, Ultima Weapon and Valiant Knife. Open:
  imps on the field, Interceptor's own pictures.
- Fixed there: the fight crashed when Gau turned up on the Veldt with auto-battle on.
- VI, new 2026-12-25 (system 8; MECHANICS.md, "Time in FFVI's fights" and "FFVI's conditions"):
  gauges at the original's pace, running on while moves are shown; Haste, Slow, Stop, Sleep, Regen,
  Sap, poison, Doom, Reflect, Image, Invisible, Berserk, Zombie and Confuse do what they should, last
  as long as they should and undo each other. Each was tried in a fight of ours; of the original
  only the running gauges were watched. Reraise is in. Since 2026-12-26 also the five speeds, Active and
  Wait, the odds and places of back, pincer and side attacks, and foes' MP. Open: the
  same rules for V.
- Fixed 2026-12-25, all games: spells and items can be aimed at either side, at one or at a
  whole side, as their range says (MECHANICS.md, Aiming). Until then a cure reached no foe,
  and in II to V range 6 spells (Cure among them) only offered foes. Healing harms the
  undead in VI since 2026-12-25; open for the others, and how II to V share a spread spell's damage.
- Fixed 2026-12-27, VI: Banish and Snare did nothing but leave a mark; now they take their target out (MECHANICS.md, FFVI's lists).
- `misc.json` (the original's `serial_misc_assets.json`): its exception lists are read and used since 2026-12-27 (MECHANICS.md,
  "FFVI's lists of exceptions"). Not built: `no_wait_final_attack_monster` (how long a last word holds things up),
  `target_forcibly_ability` (356, 696 and 735 may aim at whoever can't be aimed at), `force_exec_ability_list`.
- Fixed 2026-12-25, VI: new members join at the party's average level plus a bonus of their
  own, as in the original (MECHANICS.md); ours left them at level 1.
- Fixed 2026-12-25, II, IV, V, VI: a spell of an element that monster or armour takes in heals,
  and one it is immune to does nothing. Blows with an element (weapons) don't ask yet.
- V: five job abilities are known by name only and do nothing yet: Artful Dodger (61), MP +10 % and +30 % (65, 66), Light Step (80), Find Pits (81) (system 9).
- 49 values in `mechanics.json` are `estimated` (2026-12-27). FFVI has two of its own left, both with a reason: the dizzy sway and the staff roll. The rest are V's and the shared engine's.
- Fixed 2026-12-26, VI: the opera kept every picture it had cut to size, up to 12 GB; now it stays near 200 MB. Slow
  zooms are drawn from halved copies (89 to 27 ms a frame on the busy laptop, 12 without a zoom),
  and a slow machine leaves out pictures while the music goes on. Not yet tried on the H700.
- Fixed 2026-12-26, VI: hats, belts and orbs raise maximum HP or MP, in the menu too (until then only the Muscle Belt, in fights).
- VI, on purpose: with nobody giving orders the original's Blue Dragon acts every 13 s, ours every 20 s. The original takes orders while a move
  is shown and ours can't, so our time stands still on the list for as long as the hero had to wait (`owed`, MECHANICS.md).
- VI: the start of the gauges, Steal's and Control's odds and the charging times are read from the original's code, not measured.

- VI: the Gauntlet no longer doubles techniques and throws (the throw read from the code, the techniques `estimated`).
- V: monsters 184 and 185 are born with condition 14, which bars most moves: watch a fight with each (formations 345, 346).

**9 The games' own**
- VI, chocobo: getting off by the button isn't recorded (a ride started by a test scene doesn't answer Cancel in the original; the rule is
  from its code, its lesson and its button guide). Its turn runs twice as fast with two further buttons, which ours lacks (the airship's too).
- III: its lessons name other buttons for the airship: Cancel over land halts and lands it, Confirm changes or speeds up its engines. Compare.
- VI: closed 2026-12-27. Every command was played beside the original (cases `do-*`, `blitz-buttons`, `slot-reels`, `dance-on`,
  `dance-ground`, `possess`, `control`, `control-auto`), the odds counted (`many-steals`, `many-odds`, `many-rare`, `many-draws`).
  Not compared: the Coliseum's fight itself (black in the original when the driver starts it; talk, bet and choice are, case
  `coliseum`; the hero's choices are read from the code); why a dance waits 2 s before its first step (measured, not read).
- IV active time, III jobs, II growth by use and keywords: not begun.

**10 Menus and screens**
- VI: closed 2026-12-28. Every menu, shop, file, naming and results screen was compared beside the original; what is left out is named below.
- VI, done beside the original (cases `menus`, `magicite`, `magicites`, `skills`, `rage-page`, `figures`, `gear-words`, `healing`): Items,
  Abilities, Equip, Status, whom to use something on.
- VI, shops (case `shops`), what each hand may hold (`hands`) and the lists of a fight with changing weapons in it (`fight-lists`,
  `long-lists`, `summon-list`, `change-gear`) follow the original.
- VI, a fight's pause, its page of controls, the caption that comes and goes and auto-battle's sign (`src/battle/halt.rs`; cases
  `fight-pause`, `fight-captions`) follow the original; they hold for all six games, compared in VI only.
- VI, settings (`src/screens/settings.rs`; cases `settings`, `settings-pages`, `button-pages`, `picture-look`): the original's list and order, the Boost page
  with Magic AP, brightness and the Classic display (`src/game/last_look.rs`), the gamepad's and the keyboard's buttons (`src/screens/buttons.rs`).
  In the field Start opens the menu in ours, the small map in the original, where Select is not listed. Not there: the mouse, Font Style
  (ours has one lettering).
- VI, sound (`src/device/audio.rs`; cases `place-sounds`, `sounds-two`, `sounds-end`, and `scene-moves`, `chocobo-off`): tunes, places'
  sounds, echo, left and right and loudness follow the original (MECHANICS.md, *Sounds*); `tools/sounds.py` finds nothing
  missing in any of the six. The same code plays I to V: their cases aren't recorded with sound yet. In II the first
  tune after the title came out twice as loud in the original as the rule says (`estimated` a quirk of its title). In V the tune now stays off after the antlion (`sc_e_0131_1` stops it): look at the original.
- VI, the Bestiary (`src/screens/bestiary.rs`; case `bestiary`) follows the original: the list with the world beside it, and a page for each
  monster beaten. Not there: the world enlarged. A world is offered once the story has reached it (`estimated`). I to V have the same
  tables; which numbers their pages show is not looked up, so it isn't offered there yet.
- VI: Formation and the files (`screens/six_pages.rs`; cases `formation`, `load-page`) follow the original. Saving and loading are tried with
  `FFPR_SAVES_OK` (`tools/README.md`).
- VI: the results of a fight (cases `results`, `results-magic`) follow the original.
- VI: naming, forming one to three parties and the last battle's order (`screens/six_party.rs`) follow the original (cases `name-page`,
  `party-page`, `party-done`, `party-three`, `party-opera`, `last-order`). Whether everyone must be placed for the last battle
  isn't known.
- VI: an imp's own pictures, the signs of conditions, the hand back on the first row and the questions over a saved game follow the
  original (cases `imp-menu`, `menu-hand`). The signs, the hand and the quick save's question hold for all six games.
- III to V: a mini, a toad or a pig has its own face and figure in the original's menus (`fa_ff4_p001_toad_00`); ours keeps the usual ones.
  Their pages of files still ask in a small window.
- II to V: Teleport and Exit do nothing from the Magic page (`magic_mp` doesn't know function 28); only read in the code.

**12 System interactions**

**System 12 is closed for VI (2026-12-29).** The last full run: six self-tests; 200 of 206 cases (the others are known: `first-battle` of I to V,
`shake`); `interact.py`: every battle word (859), what the armor, tools and commands do under random buttons, each scene someone leaves in, all 13 parts and
the whole story three times to THE END. What the checks still name is explained: a pause in Sketch, the switch that lets nobody die,
places outside the map that only the test goes to. The last shared change altered 10 of 972 pieces of all six games, each as meant (in FFII
Gordon and Guy are now seen while they speak).
- VI, 2026-12-28: each of the owner's twelve bugs is found by a check when put back (`INTERACTIONS.md`, the table); the program from
  before the fixes, with only the watcher added, was used for that. The slash's shape has a test of its own in `src/fx/mod.rs`.
- Found by it and fixed: Trance (Revert takes the command's place, act again at once, the green gauge); Tiger's white square and its sphere, which turns the fight
  into its negative; the names of conditions over damage, which VI doesn't show (`trance-commands`, `trance-gauge`, `tiger`, `condition-words`).
- And in all six games: a hero of the party was seen twice in and after scenes, once as the leader and once as the story's actor (Terra on Narshe's bridge, Edgar in
  South Figaro's café). They are one figure now, by the original's own rule (`bridge-after`; `MECHANICS.md`).
- Also in all six: who stands visible when one scene hands over to the next. Companions are gone once the next script starts (unless it asks to
  keep them) and after a fight in a scene (a second Terra and Locke stood on foot by the armors in the ride from Figaro, `chocobo-escape`); whom a scene
  hid stays hidden when his set is asked for again (a second Sabin in the Imperial camp, `camp-sabin`); the leader keeps a scene's last pose until he walks.
- Found by the owner in Narshe, fixed: the command menu closed for every move of someone else (it stays open now, and takes orders meanwhile);
  Bio Blast and the other moves for one side reached both sides of a pincer. A hero whose target had just fallen struck the next one backwards.
  Moves also go on beneath an open list, as in the original.
- Ymir's head went in and out too often (found by the owner): the scripts' clock runs at 0.75 of the gauges', and a monster's
  move lasts 1.2 s at least. 24 of FFVI's 430 monster scripts use such timers, none in FFI to FFV. New check `timers` in `compare.py`.
- What a scene seats on a machine or a chocobo looks the way the scene says (the armors chasing the heroes from Figaro ran left with their backs to
  us, found by the owner; now `odd mount` finds it), and heroes a scene seats ride instead of gliding on foot.
- A hero between two groups of foes turned to the one who had just fallen and struck the other way; he turns again when his target changes.
- The story robot lost its way in Locke's part once Sabin's was played first; it follows his own flags there now.
- Explained, not faults: the moogles of Narshe share one figure; formation 392 stands still because its talk waits for a button; Tonberries step forward by a move of their own; Chadarnook's two
  bodies differ by a dot; the Cranes reach below the picture; the pose `SkillActivate_00` is on no sheet of VI's.
- **Who leads after someone leaves** (all six games). Everyone else keeps their own figure, place and level, and companions begin
  each scene at the leader's place, as in the original. Before, the Magitek Factory couldn't be left (the next leader stood on Celes's
  floor), and FFII's opening left the party outside the throne room with a second Firion inside. New check `leaving`: all 88 such
  scenes in II, IV, V and VI are right (I has none; III's are companions only).
- The whole story from the opening to THE END with the watcher on, three runs. They found a second Locke and Setzer lying in Kefka's
  Tower after the parties were switched (fixed, `tower-landing.txt`). The Phoenix Cave isn't in these runs; it has its own tour.
- All 13 parts of FFVI's story play on from their own start (`parts`). FFVI autosaves after switching parties, as the original.
- Recorded and the same as ours: Bio Blast in a pincer, right side first, the left one with "left" (`bio-pincer`).
- Open: which of the chocobo's two nearly equal landing scenes Cancel starts (ours: `sc_e_CNlanding`; the original wouldn't leave the
  stable in a test); whether a row changed during a move waits for its end (`estimated`).
- Open for I to V: whether a condition's name stands over the one who gets it (ours shows it there).

**Speed** (no system any more: the owner checks it on the H700)
- VI, 2026-12-28, on the PC (`runall.py 6 maps|fights|effects|scripts --pace`): the slowest maps went from 20–28 ms a picture to
  about 2 (only loading takes longer), a quiet fight takes 0.15 ms. The heaviest effects still take 20 to 36 ms at full size (Flood, Quasar,
  Landslide). Where a machine is too slow for one, its large soft parts are painted at a half to a quarter of the size
  (`src/fx/lean.rs`); then the slowest take 4 to 6 ms and most about 2. A PC core is `estimated` ten times as fast as the
  handheld's, so that is near the limit there.
- Memory: about 160 MB at most in the speed test.
- Open, VI: the opera and the ending's films (`src/opera/mod.rs`) take 3 to 5 ms a picture, 9 at times; on a slow machine they are painted at half
  the size (1.9 ms). The ending stands still for 0.6 s where its films load.
- **What is still to be measured: `ffpr-reimped --speed 6` on the H700.** It takes a minute and a half by itself and writes `speed-ff6.txt`. Nobody has run it there yet; the owner closed the system on 2026-12-28 and will run it.
