# Android, and a 2nd display for every version

The roadmap for this stage (agreed 2026-12-28); it comes before FFV (`GUIDE.md`, *Order*). Where it stands: the
checkboxes here and the "Now:" line in `STATUS.md`.

- [x] 1 Groundwork (2026-12-28: all 990 baseline pieces identical)
- [x] 2 The app starts on Android (2026-12-28: self-test, menu, turning, background and return, in the emulator)
- [x] 3 Getting the game's files on the phone (2026-12-28: all 11785 files as on the PC, byte for byte, in the emulator; copying out of GameNative and playing on the owner's phone: works, but copying takes very long, which the app now says)
- [x] 4 The 2nd display, on Linux and Windows first (2026-12-29: off, all 990 baseline pieces as in v0.7.1; on, 984 pieces played without a crash; 0.7 ms more per picture at most while walking)
- [x] 5 Vertical and horizontal, touch (2026-12-29: in the emulator; 984 pieces of all six games played while the phone turned every 97 pictures. Still to try on a real phone: several fingers at once, the vibration, a 120 Hz screen)
- [x] 6 Gamepads (2026-12-29: in the emulator with simulated pads: Xbox, Switch, 8BitDo, an unknown one, a keyboard, two at once. Real ones still to try)
- [x] 7 Dual-screen handhelds (2026-12-29: with Android's simulated second screen; **untested on a real device**)
- [ ] 8 Release: built and signed, checked in the emulator, documented (2026-12-29). Wanted from the owner: a try on the phone, a copy of the signing key, the word to publish

**Building:** `tools/cross/android.sh ffvi|dev [debug]`; what it needs is written at its top. The apps are in `android/`,
the program's way in is `src/android.rs`. A debug app takes the program's options and switches:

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

**The owner's decisions**
- The main menu opens **on the 2nd display** when that is on; the paused field stays visible above.
- In battle the main display keeps its windows and commands; the 2nd display adds details.
- On Android the app **extracts on the phone**, from a copied game folder or straight from the game's folder in DroidDeck, GameNative,
  GameHub or Winlator (the owner confirms that these let the user reach their game folders). Afterwards it offers to delete that folder, or
  advises uninstalling the original if it came through DroidDeck, GameNative, GameHub or Winlator.
- **Android first, then FFV.**
- Horizontal without a gamepad: see-through touch buttons.
- Real devices for testing: an Android phone, a Pocket Taco, an 8BitDo or similar pad. **No Thor.**

## How it will work

**Layouts** (the 2nd display is always drawn at 640×480; only its size on the glass changes)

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
- *Battle*: opens by itself in fights. Heroes' HP, MP, gauges and conditions; enemies' names and conditions. An enemy's HP
  shows only after Libra, so nothing is given away that the game hides.
- Shops, saving, naming, the title and messages stay on the main display.

## Steps

Each step is checked, pushed and noted in `STATUS.md` before the next. Branch `android`, one draft pull request with these as checkboxes.

### 1. Groundwork (no visible change)
- Move the body of `src/main.rs` into `src/lib.rs`; `main.rs` only calls it. Android builds the same library as a `cdylib`
  (`cargo rustc --lib --crate-type cdylib`), so the other builds stay as they are.
- New `src/layout.rs`: a pure function from screen size, safe area, shape, 2nd display and touch to rectangles. Unit tests for many screens.
- `src/platform.rs`: `present` takes the main picture and optionally a second one, and places both by those rectangles instead of `RenderSetLogicalSize`.
- Also there: window resize events, and pads that disconnect (today a held button would stay held).
- Replace `process::exit` and `eprintln!` for player-facing errors with a message on the screen; a phone has no terminal.
- *Done when* `tools/baseline.py check` is identical in all six games.

### 2. The app starts on Android
- New `android/` folder: Gradle project, SDL2's own Java activity plus a small one of ours, `libSDL2.so` and our library.
  arm64, plus x86_64 for the emulator. Android 8 or newer. Libraries aligned to 16 KB pages, checked with `readelf`.
- Two apps that can be installed side by side: FFVI only (`--features public`) and developer.
- Files in the app's internal storage, passed to `home()` in place of the current folder.
- Going to the background: sound and game stop, and the existing autosave is written if the party is on the field, since Android may end the app.
- *Done when* the self-test passes in the emulator, and FFVI plays there with files pushed by `adb`.

### 3. Getting the game's files on the phone
- First start: "Choose the folder of FINAL FANTASY VI", with Android's own folder picker (no access to all files needed).
  The game folder or any folder inside it down to the bundles is accepted.
- `src/extract.rs` and `games::bundle_dir` read through a small "install" type: a folder on PCs, picked files on Android.
- **Memory:** `Bundle::open` (`src/unity.rs`) loads whole files, and FFVI's music bundle is 712 MB. It must read in pieces,
  or phones will end the app. This also helps the PC. Target: under 400 MB while extracting.
- Free space is checked first (about 1.2 GB for FFVI, besides the original). Interrupted extraction can be started again.
- Afterwards, only once every file is confirmed (`is_ready` and the later parts):
  - *A folder the player copied:* "Delete the original folder? Frees 1.7 GB", naming the folder, "No" selected, asked twice.
    Only offered if the folder is recognised as that game; never on PCs.
  - *A folder belonging to another app:* no deletion; advice to uninstall the game inside that app.
- The first-start page names both ways: a folder copied to the phone, or the game's folder in one of those four apps. No copying is needed for the second,
  so it takes only the 1.2 GB for our own files. `docs/PUBLIC.md` gets a short how-to for each app, tried on the owner's phone: where its
  folder shows up in Android's folder picker, or what to switch on first.
- Uninstalling the app deletes its saves, so: export and import saves, and include only `saves/` in Android's backup.
- *Done when* files extracted on Android equal those from the PC, byte for byte.

How it is made: `GameFiles.java` finds the folder and hands its files one at a time to `src/android.rs`; `src/install.rs`
gives the rest of the program the same two calls on every system. `Saves.java` writes and reads the file of saves.
Copying FFVI took 2.3 GB of memory and takes 280 MB now on a PC, 415 MB in the emulator with everything Android adds.
Debug builds have a stand-in for the four apps (`TestProvider.java`, "Test runner" in the folder chooser): put the game in the app's
folder under `Android/data` and `chmod -R 777` it. Android itself doesn't let anyone choose `Download` or `Android/data` whole, only folders in them.

**GameNative** (tried on the owner's phone, 2026-12-28): its games are in its private storage, which no other app may read, and it has no
file provider. "Open container" shows a file manager where `A:` is the game and `D:` is `Download`, so the game can be copied out there. A drive can't be copied
whole, but only `FINAL FANTASY VI_Data` is needed. Its "Move to external" needs an SD card or USB drive, by its source; games moved there can be chosen directly.

To try on the owner's phone, for each of the other three apps: does its folder show up in the folder chooser (the menu at the top left), or must something be switched on
first; does copying from it work; does the advice at the end name the right app.

### 4. The 2nd display, on Linux and Windows first
- New `src/second.rs`. While the menu or large map is open, the 2nd picture takes the place of `Game::hi`, so the existing
  pages (`main_menu`, `map_page`) draw there without being rewritten.
- The live pages reuse `party_panel` (`src/ui.rs`), `Chart`/`Paper` (`src/minimap.rs`) and `World` (`src/worldmap.rs`). The
  battle page is new, beside `Battle::panel` (`src/battle/draw.rs`). They are redrawn only when something changed.
- Settings (`src/settings.rs`, `Display`): "2nd Display" Off / Below / Right, and the page shown on the field.
- How it came out: the live page is drawn anew only when what it shows has changed; the paper map is drawn strip by strip, nearest the party first.
  A scene begun from the menu (tent, Teleport) plays on the main display. Foes that the fight's own list keeps as one (Ymir and
  his shell) are one line; inborn conditions and HP show after Libra. The page empties while a scene hides the fight's windows. A guest leaves
  the party before the last pictures of a fight: whatever draws them must not count on it.
- Checked in all six games. With it off, the baseline stays identical.
- Can be released on its own as **v0.8.0** for Linux, ARM and Windows.

### 5. Vertical and horizontal, touch
- Camera and status bar: Android's safe-area values go to `layout.rs`; the main display starts right below.
- Touch buttons: D-pad that allows sliding, A B X Y, L and R, Menu, Pause. Vertical: below the 2nd display.
  Horizontal: see-through at the sides. Adjustable size, optional vibration. Several fingers at once.
- Short phones: the 2nd display shrinks before the buttons become too small to hit.
- Turning the phone changes the layout at once, also in the middle of a menu or fight.
- Even scaling: phones aren't a whole multiple of 640 wide, so enlarge sharply, then smooth the last fraction.
- 60 pictures a second also on 90 and 120 Hz screens.
- How it came out: `src/touch.rs` places the buttons (a pure function with tests) and follows the fingers; a held button acts as a pad's, so
  the button settings apply to it too. `Display` is kept twice in `saves/display.json`, the second under `upright`. A finger on the 2nd
  display opens or turns its page. The hints name what is on the glass (L, R, Pause). To try it on a PC: `FFPR_TOUCH=1`, best with a window
  of a phone's shape, the mouse as finger; in tours `turn` turns the phone.

### 6. Gamepads
- Connecting at any time; touch buttons hide with a pad and return without one. Shown button names follow the last input.
- 8BitDo's different modes, the Pocket Taco's gamepad and keyboard modes, and Android's Back button (as B).
- How it came out: SDL knows the layouts; a device it doesn't know is read by button numbers, and only that one. A pad (its stick too) or a
  keyboard hides the touch buttons; a touch, or unplugging the pad, brings them back. To simulate pads in the emulator: `adb shell uinput -`
  (a stick must move gradually: SDL takes its first value for its rest).
- **Pocket Taco:** needs no space of its own and no setting (the owner's decision, 2026-12-29).

### 7. Dual-screen handhelds
- The 2nd picture goes to the second Android screen (`Presentation`, with its own touch input).
- `OtherScreen.java` opens a page there that never takes the focus (the pad stays with the game); `src/android.rs` draws into it. The setting is
  On / Off then. The page follows when the screen comes, goes, changes its size or sleeps.
- Tested with Android's simulated second screen. **Nobody here has a Thor**: this ships marked "untested" until someone reports back.
  To confirm then: that its lower screen shows up to apps as an ordinary second screen.

### 8. Release (v0.9.0)
- `tools/cross/build.sh android` and both APKs in `release`; no game files inside, checked as for the other programs.
- `--speed 6` from the app's settings, with the result readable and shareable.
- Docs: an Android part in `docs/PUBLIC.md` (installing, files, controls), `docs/ANDROID.md` for building, `tools/README.md`, `STATUS.md`, `GUIDE.md` (this stage before FFV).
- Published only when the owner says so. After that: FFV, system 1.

## Needed from the owner
- **Before step 2:** a Java development kit (`! sudo pacman -S jdk21-openjdk`), and a yes to Google's licences for the Android tools (several GB, in `~/Android`).
- **From step 3 on:** trying test builds on the phone, first of all choosing the game's folder in whichever of the four apps you use; pads in step 6.
- **Before step 8:** a safe backup of the signing key. It never goes into git, and without it players can't update the app.
- **Before step 8, a decision:** Google is introducing developer verification for apps outside the Play Store (enforced worldwide "2027 and beyond").
  Unregistered, players must go through a longer install with a one-day wait. Registering would tie the owner's identity to the app. The current rules are checked again then.

## Not included
Play Store; tapping single lines in menus (touch works through buttons, tabs and the overview); two separate windows on PCs; online saves.

## Checking
- After every step: `cargo test`, self-tests of all six games, `tools/sidebyside.py ours`, both the public and the developer build.
- 2nd display off: `tools/baseline.py check` shows no difference.
- `layout.rs`: tests for 640×480, 1280×720, 1080×1920, 1080×2400 with a cutout, tablets and 1080×1240; nothing overlaps or leaves the safe area.
- 2nd display on: a tour through menu, map and battle in each game with pictures of both displays (`FFPR_SHOTS`), and `--speed 6` with less than 1 ms more per picture.
- Android: self-test and extraction in the emulator (also with 2 GB of memory), turning the screen, background and return, a simulated second screen; then the owner's phone and pads.
