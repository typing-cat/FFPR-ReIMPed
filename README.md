# FFPR-ReIMPed: A complete Rust re-implementation of the Final Fantasy Pixel Remaster engine.

[This README is human-authored until stated otherwise]

FFPR ReIMPed is a full reimplementation of the entire game engine in Rust, with an asset extractor to pull copyrighted materials from the games you already purchased and installed.

## Where it stands

Final Fantasy VI is fully playable from beginning to end with minor graphical glitches that are still being ironed out. The public version of the release is Final Fantasy VI alone. Final Fantasy I is also mostly complete but has not been play-tested from beginning to end yet. Every VI bug that gets solved often touches on the other games, so hopefully when it is at 99% polished, dev time for the other games will be shorter.

The developer version of the release contains all six games but II through V will contain game-breaking bugs, so it is probably not worthwhile to download.

## Why?

The Final Fantasy Pixel Remaster games are an imperfect, but I think still pretty good modern interpretation of Final Fantasy I through VI. I like them better than the PSP version of FFIV, and the "Old Version" of Final Fantasy VI (IMO, mods can't save it).

But there are a couple of things that always bothered me about them:

1. They aren't true low-resolution games. The artwork is pixelated, but they are displayed against a high-resolution canvas. That is why you get jarring smooth fonts, and even when the art is pixels, they don't align on the same pixel grid. It's really a modern 2D game "cosplaying" as a pixel art game.
2. As a result of #1, the Pixel Remasters are **annoyingly heavy** to run. You need a fairly powerful device to run them properly. It needs to have a 16:9 display or else you'll get letterboxing. And they won't run on retro handhelds.

I'm solving those two problems, plus a mess of others, with this project. 

## Benefits of FFPR-ReIMPed

1. A true low-res reinterpretation of the Pixel Remaster games, designed for 640x480 but also with 3:2 and 16:9 modes (both 480p).
2. Much faster performances and NO LOAD TIMES. The H700 found in Anbernic "XX" range of devices is the performance target.
3. Second screen for dual-screen handhelds and vertical phones: Monster info during battles, map or menu while walking.
4. Open source and moddable. Right now I am focused on a rock-solid vanilla base with some QoL and common-sense changes (e.g., removing walking stutter, desaturating the FFVI world map), but this project also represents an open-source platform.

## What about the other Pixel Remaster / Final Fantasy VI recomp projects?
Props to those devs! Check out ffpr-recompiled https://github.com/ElKiro1311/ffpr-recompiled

The difference between ElKiro1311's project and this one is that ffpr-recompiled **still depends on the original game's dlls**. This project does not. ElKiro1311's project will probably be more stable and bug-free, and will probably advance faster, but I don't think it will have the same performance, compatability, and visual benefits as this project.

Then there's https://github.com/saieno/FF6-HD2D which is the really exciting project! I recommend that for everybody who can. It uses a SNES ROM instead of Pixel Remaster. The only advantage I can claim over that is that Final Fantasy VI Pixel Remaster is easier to acquire legally than an authentic SNES ROM. Maybe **@saieno** would work with me, who knows...

[AI generated text from here on out]

## Two versions

- **The public one, FINAL FANTASY VI alone** (`ffpr-reimped-ffvi-…`): it doesn't look for, read or copy any other Pixel
  Remaster game. This is the one to use; how: [docs/PUBLIC.md](docs/PUBLIC.md).
- **The developer's** (`ffpr-reimped-dev-…`): all six games, for working on them. This page is about it.

Both come from the same code (`tools/cross/build.sh release`); the public one is built with
`--features public`, which leaves only FFVI in the list of games (`src/base/games.rs`).

## Running it

1. Install any of the FINAL FANTASY Pixel Remaster games on Steam, or copy
   their install folders somewhere you can reach.
2. Start `ffpr-reimped`. It looks for the games in the usual Steam folders. For a game
   somewhere else: `ffpr-reimped --game "/path/to/FINAL FANTASY IV PR"`.
   `ffpr-reimped extract` only copies the files of every game found and stops (with `--game <folder>`, of that one).
   For a handheld, see [Retro handhelds](#retro-handhelds-linux) below.
   Everything needed then lives in `gamedata/`: one folder per game
   (`ff1/` … `ff6/`, about 100–500 MB each) and `shared/` (about 700 MB) for
   the sounds, characters, monsters and effect pictures the games share.
3. Options: `--play 1-6` starts that game straight away, `--fullscreen`,
   `--lang en|fr|de|it|es|pt` (English by default; Japanese, Korean, Russian,
   Thai and Chinese need the game's own fonts, which are encrypted, so they are
   not offered).
4. Screen: Configuration (on the title screen or in the menu) has
   Resolution — 640x480 (4:3), 720x480 (3:2) or 854x480 (16:9) — and Display
   Settings: Windowed, Borderless Windowed or Fullscreen. On a wider screen
   the map and battle backgrounds fill the sides, while menus, messages and
   battles stay in the middle 640x480. Double-clicking a borderless window
   fills the screen and double-clicking again gives the window back; F11 or
   Alt+Enter switches full screen at any time. These settings are kept for
   every game in `saves/display.json`.

The **2nd display** (Configuration, off at first) is another 640x480 picture *Below* or to the *Right* of the game. While
walking it shows the party or the map, whichever you choose; in a fight everyone's HP, MP, gauges and conditions, and an enemy's
HP once Libra has told it. The menu and the large map open there, and the field stays in sight. A click on the
page opens it. On the right, the game itself is 640x480.

SDL2 must be installed (it is on almost every Linux handheld system); the
game loads it when it starts, so the same file runs with or without a screen.

On Windows, run `ffpr-reimped.exe` with `SDL2.dll` beside it (the Windows download
comes with both). It looks for the games in Steam's own folders, including
libraries on other drives, and keeps `gamedata/` and `saves/` next to itself.

[Downloads](https://github.com/typing-cat/FFPR-ReIMPed/releases), for each version: `…-aarch64` (ARM64 Linux handhelds),
`…-x86_64` (Linux PCs), `…-windows-x86_64.zip` (Windows 10 or newer), `…-android.apk` (Android 8 or newer, 64-bit ARM).
Every release has all four together.

## Retro handhelds (Linux)

For retro handhelds, you should download both the x86 and Arm versions. Use the x86 version to extract the files from
the Steam installs on your computer. Then copy the Arm version alongside the `gamedata` and `saves` folders to your
retro handheld.

1. On the computer, put `ffpr-reimped-ffvi-x86_64` in a folder of its own and run it there:

       chmod +x ffpr-reimped-ffvi-x86_64
       ./ffpr-reimped-ffvi-x86_64 extract

   This makes `gamedata/` beside it (about 1.2 GB for FFVI). If the game isn't found, add
   `--game "/path/to/FINAL FANTASY VI PR"`. On a Windows computer, use the Windows version with `extract` instead.
2. Copy `ffpr-reimped-ffvi-aarch64` and `gamedata/` to the same folder on the handheld. `saves/` only exists once you
   have played on the computer: copy it to carry on from there, or leave it out and the handheld makes its own.

The handheld needs a 64-bit Arm system with SDL2. For the developer's version, read `dev` for `ffvi` in the names.

### MustardOS (muOS) and other firmwares with PortMaster

The program and its folders go into a new folder where your firmware keeps its PortMaster games, and a small script
in the Ports list starts it. PortMaster must be installed, because the script takes the button layout from it.

| Firmware | The game's folder | The script |
|---|---|---|
| MustardOS, first card | `/mnt/mmc/ports/ffpr-reimped/` | `/mnt/mmc/ROMS/Ports/` |
| MustardOS, second card | `/mnt/sdcard/ports/ffpr-reimped/` | `/mnt/sdcard/ROMS/Ports/` |
| Most others (ArkOS, ROCKNIX, AmberELEC) | `/roms/ports/ffpr-reimped/` | `/roms/ports/` |
| Knulli | `/userdata/roms/ports/ffpr-reimped/` | `/userdata/roms/ports/` |

Keep both on the same card. With the card in your computer, leave out the first part (`/mnt/mmc/`). The folder should
then look like this:

    ports/ffpr-reimped/
        ffpr-reimped-ffvi-aarch64
        gamedata/
        saves/          (if you have one)

Save this as `FFPR-ReIMPed.sh` where the table says, with Linux line endings (LF):

```bash
#!/bin/bash
# Starts FFPR-ReIMPed from <card>/ports/ffpr-reimped

# Where PortMaster is
XDG_DATA_HOME=${XDG_DATA_HOME:-$HOME/.local/share}
if [ -d "/opt/system/Tools/PortMaster/" ]; then
  controlfolder="/opt/system/Tools/PortMaster"
elif [ -d "/opt/tools/PortMaster/" ]; then
  controlfolder="/opt/tools/PortMaster"
elif [ -d "$XDG_DATA_HOME/PortMaster/" ]; then
  controlfolder="$XDG_DATA_HOME/PortMaster"
else
  controlfolder="/roms/ports/PortMaster"
fi

# Sets $directory (the card), $ESUDO and the button layout
source "$controlfolder/control.txt"
[ -f "${controlfolder}/mod_${CFW_NAME}.txt" ] && source "${controlfolder}/mod_${CFW_NAME}.txt"
get_controls
export SDL_GAMECONTROLLERCONFIG="$sdl_controllerconfig"

GAMEDIR="/$directory/ports/ffpr-reimped"
GAME="ffpr-reimped-ffvi-aarch64"

cd "$GAMEDIR" || exit 1
exec > "$GAMEDIR/log.txt" 2>&1

$ESUDO chmod +x "$GAME"
pm_platform_helper "$GAMEDIR/$GAME"
"./$GAME" --fullscreen
pm_finish
```

It then appears among the Ports (refresh the list if it doesn't). If it doesn't start, `log.txt` in the game's folder says why.
The script follows PortMaster's own template; it hasn't been tried on every firmware.

## Controls

| Action | Keyboard | Pad |
|---|---|---|
| Move (two directions together walk diagonally) | WASD / arrow keys | D-pad / stick |
| Confirm, talk, search | Enter | A |
| Back, cancel (hold to walk fast in towns and dungeons) | Backspace, Shift or Esc | B |
| Menu | Tab | Y / Start |
| Map; auto-battle; suggested names | Q | X |
| Mini-map on/off | Space | Select |
| Switch party member | 2 and 3 | L1 / R1 |
| Scroll a page | Z and X | L2 / R2 |
| Pause menu (while walking); skip a scene | X | R2 |
| Walk/run by default | F1 | in Configuration |
| Walking speed, normal or fast | - | in Configuration |
| Encounters on/off | F3 | in Configuration |
| 2nd display: menu or map | F4, or click its tabs | right stick, pressed |

## Saves

Saves go in `saves/ff1/` … `saves/ff6/`, one folder per game (an autosave, a
quick save and ten slots each). Saves from the single-game version are moved
into `saves/ff1/` by themselves. Quick Save
works anywhere from the menu. Save on the world map or
at save points.

## Building

    cargo build --release

The programs of a release, from a Linux PC:

    tools/cross/build.sh linux              (or arm, windows, android; add `public` for FFVI alone)
    tools/cross/build.sh release            (both versions for all four systems, into dist/)

The ARM program needs glibc 2.17 or newer. Ready-made programs are on the
[releases page](https://github.com/typing-cat/FFPR-ReIMPed/releases).

## Checking it

- `ffpr-reimped --play N --self-test result.json` plays by itself: starts a new game,
  gets through the opening and naming, walks, fights a battle and checks the
  menu shows the real numbers. It never saves.
- `ffpr-reimped --screenshot shot.png` starts the game, runs about two seconds and
  saves a picture. `ffpr-reimped --list <bundle file>` lists what is inside one of the
  games' bundles.
- `ffpr-reimped --speed 6` shows in a minute and a half how well a machine copes: it
  visits FFVI's heaviest maps and effects by itself and writes the times to
  `speed-ff6.txt`.
- Everything else (batch checks, side-by-side comparison with the original) is
  in `tools/README.md`.

How the rules work, with where each one comes from, is in `MECHANICS.md`
and `mechanics.json`. The original files used are listed in `CREDITS.md`.
