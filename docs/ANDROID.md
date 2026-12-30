# Android, and the 2nd display of every version

What was built (2026-12-28 and -29, all of it checked in the emulator), how it is made, and what only real devices
can show. The release v0.9.0 is ready; it waits for the owner's try on the phone, a copy of the signing key and the
word to publish (`STATUS.md`, "Now:").

**Building:** `tools/cross/android.sh ffvi|dev [debug]`; what it needs is written at its top. The apps are in `android/`,
the program's way in is `src/device/android.rs`. A debug app takes the program's options and switches:

    adb shell "am start -n io.github.typingcat.ffpr.dev/io.github.typingcat.ffpr.MainActivity --es args '--play 6 --at 21:1' --es FFPR_SEED 1"
    adb shell "run-as io.github.typingcat.ffpr.dev cat files/log.txt"        (what it would say in a terminal)

SDL's own Java part comes from SDL2's source, outside the project. SDL takes the phone's tilt sensor for a joystick
unless told not to (`SDL_ACCELEROMETER_AS_JOYSTICK`): the party walked by itself.

**Signing:** released apps are signed with `~/Android/keys/release.jks`; its password is in `release.properties` beside it. Both
stay out of git. If they are lost, players can't update: they must uninstall, which deletes their saves. Debug apps (the tests
so far) have another signature, so the released one doesn't install over them (Export Saves first).

**Google's developer verification** (developer.android.com/developer-verification, read 2026-12-29): so far only for stores in four
countries; worldwide "in 2027". Then an app of an unregistered developer installs only by `adb`, or after a one-time setup on the phone (developer
mode, a restart, a wait of one day). Registering: free for up to 50 devices (legal name and address, no ID), or $25 without a limit
(ID and proof of address). It isn't stated what of this users see.
**We don't register** (the owner's decision, 2026-12-29).

## Layouts and pages

(the 2nd display is always drawn at 640×480; only its size on the glass changes)

| Where | Main display | 2nd display | Default |
|---|---|---|---|
| Android, vertical | 4:3, at the top below camera and status bar | below it, touch buttons below that | on |
| Android, horizontal | 16:9 | off, or on the right (main becomes 4:3) | off |
| Dual-screen handheld | upper screen, 16:9 | lower screen | on |
| Linux, Windows | as now | off, below, or right (main becomes 4:3) | off |

Android keeps separate settings for vertical and horizontal. A wider main display never changes the 2nd one.

**What the 2nd display shows:** tabs *Menu · Map · Battle*, changed by touch, mouse or a new button that can be reassigned.
- *Menu*: live party overview. Tapping it or pressing Menu opens the real menu there.
- *Map*: the town's or cave's paper map or the world map, following the party. The small corner map hides meanwhile.
- *Battle*: opens by itself in fights. Heroes' HP, MP, gauges and conditions; of each enemy its level, HP, MP, conditions,
  weaknesses, steals and drops, and in FFVI whether the formation is new for the Veldt and which Lores Strago could learn (`foe_facts.rs`).
  With "Foe Details" on "After Libra" nothing is given away that the game hides.
- Shops, saving, naming, the title and messages stay on the main display.

## How it is made

While a scene plays, that is whenever the game moves the party and not the player, the 2nd display is dark (`second.rs`,
`count_led`). A talk or chest the player began keeps it on until it moves the party, the view or the light.

**The camera.** The picture keeps clear of it unless Configuration, *Camera*, says "Draw Over It": then it begins at the very
edge, and all below moves up (a clip-on pad may cover the 2nd display's lower edge).

**The displays.** `src/device/layout.rs` is a pure function from the screen's size, safe area, shape, 2nd display and touch to
rectangles, with tests for many screens. `src/device/platform.rs` places both pictures by it. `src/game/second.rs` holds the 2nd display's
pages: while the menu or the large map is open, its picture takes the place of `Game::hi`, so those pages draw there
without knowing. The live page is drawn anew only when what it shows has changed; the paper map strip by strip, nearest the
party first. A scene begun from the menu (tent, Teleport) plays on the main display. Foes that the fight's own list keeps
as one (Ymir and his shell) are one line; inborn conditions and HP show after Libra. The page empties while a scene hides
the fight's windows. A guest leaves the party before the last pictures of a fight: whatever draws them must not count on it.

**The game's files.** `GameFiles.java` finds the folder and hands its files one at a time to `src/device/android.rs`; `src/base/install.rs`
gives the rest of the program the same two calls on every system. `Saves.java` writes and reads the file of saves.
Copying FFVI took 2.3 GB of memory and takes 280 MB now on a PC, 415 MB in the emulator with everything Android adds.
Debug builds have a stand-in for the four apps (`TestProvider.java`, "Test runner" in the folder chooser): put the game in the app's
folder under `Android/data` and `chmod -R 777` it. Android itself doesn't let anyone choose `Download` or `Android/data` whole, only folders in them.

**GameNative** (tried on the owner's phone, 2026-12-28): its games are in its private storage, which no other app may read, and it has no
file provider. "Open container" shows a file manager where `A:` is the game and `D:` is `Download`, so the game can be copied out there. A drive can't be copied
whole, but only `FINAL FANTASY VI_Data` is needed. Its "Move to external" needs an SD card or USB drive, by its source; games moved there can be chosen directly.

After copying, once every file is confirmed, the app offers to delete a folder the player had copied (named, asked twice,
"No" chosen first; never on PCs), or advises uninstalling the game inside the app it came from. Uninstalling the app deletes
its saves, so they can be exported and imported.

**Touch.** `src/device/touch.rs` places the buttons (a pure function with tests) and follows the fingers; a held button acts as a pad's, so
the button settings apply to it too. `Display` is kept twice in `saves/display.json`, the second under `upright`. A finger on the 2nd
display opens or turns its page. The hints name what is on the glass (L, R, Pause). To try it on a PC: `FFPR_TOUCH=1`, best with a window
of a phone's shape, the mouse as finger; in tours `turn` turns the phone.

**Gamepads.** SDL knows the layouts; a device it doesn't know is read by button numbers, and only that one. A pad (its stick too) or a
keyboard hides the touch buttons; a touch, or unplugging the pad, brings them back. To simulate pads in the emulator: `adb shell uinput -`
(a stick must move gradually: SDL takes its first value for its rest). The Pocket Taco needs no space of its own and no setting
(the owner's decision).

**Dual-screen handhelds.** `OtherScreen.java` opens a page on the second screen that never takes the focus (the pad stays with the game);
`src/device/android.rs` draws into it. The setting is On / Off then. The page follows when the screen comes, goes, changes its size or sleeps.

**In the background** sound and game stop, and the autosave is written if the party is on the field: Android may end the app.

## Only real devices can show

- Several fingers at once, the vibration, a 120 Hz screen; the pads themselves.
- DroidDeck, GameHub and Winlator: does their folder show up in the folder chooser (the menu at the top left), does copying
  from it work, does the advice at the end name the right app?
- A dual-screen handheld: does its lower screen show up to apps as an ordinary second screen? It ships marked "untested".

**Not included:** Play Store; tapping single lines in menus; two separate windows on PCs; online saves.

**Checking a change here:** the unit tests, both the public and the developer build, `baseline.py check` with the 2nd display off
(nothing may differ), a tour with it on (`FFPR_SECOND=1`), and the emulator for what is Android's own.
