# FFPR-ReIMPed: FINAL FANTASY VI

A rebuild of FINAL FANTASY VI (Pixel Remaster) in Rust, made for 640×480 at 60 frames
a second on small ARM Linux handhelds such as the H700. It also runs on Linux PCs, on
Windows and on Android. It can be played from start to end.

**You need your own copy of FINAL FANTASY VI (Pixel Remaster) from Steam.** The program has
no game files in it. On its first start it copies what it needs from your installed
game into the folder `gamedata/` next to it. It looks for that one game only, and leaves
every other one alone. `gamedata/` (about 1.2 GB) is for your own use: never share it.

This is a fan project. It isn't made, supported or approved by SQUARE ENIX.

## Starting it

- **Linux PC**: `ffpr-reimped-ffvi-x86_64`. SDL2 must be installed. Make it executable first (`chmod +x`).
- **Windows 10 or newer**: unpack `ffpr-reimped-ffvi-windows-x86_64.zip` and start `ffpr-reimped.exe`; `SDL2.dll` must stay beside it.
- **Handheld (ARM64 Linux)**: run `ffpr-reimped-ffvi-x86_64 extract` (or the Windows program with `extract`) on the
  PC with the game, then copy the `gamedata` folder and `ffpr-reimped-ffvi-aarch64` to the same folder on the handheld.

- **Android 8 or newer** (64-bit ARM): see *On Android* below.

If the game isn't found: `--game "/path/to/FINAL FANTASY VI PR"`. Other options: `--fullscreen`,
`--lang en|fr|de|it|es|pt` (the other languages need the game's own encrypted fonts).

## On Android

1. Install `ffpr-reimped-ffvi-android.apk`. Android asks whether your browser or file manager may install apps, and may
   warn that it doesn't know the developer.
2. At the first start, choose the folder of your own copy of FINAL FANTASY VI: one you copied from the PC to the phone, or the one
   inside an app that runs PC games. From GameNative it must be copied to Download first; the app shows how.
3. The app copies what it needs. This takes some minutes and needs about 1.3 GB of free space. Afterwards the original isn't needed
   any more on the phone, and the app offers to remove a folder you had copied there yourself.

Held upright, the game is at the top, the 2nd display below it and the touch buttons at the bottom. Held sideways the
buttons lie see-through on the picture. Both ways have their own settings (Configuration: camera, screen, 2nd display, size of
the touch buttons, vibration). A, B, X and Y lie as on Nintendo's pads, with A at the right; *Button Layout* changes them to
Xbox's (A at the bottom). A gamepad or keyboard can be connected at any time; the touch buttons hide until you touch the
screen again. On a device with two screens the 2nd display goes to the other one; **this hasn't been tried on a real device yet**.

**Uninstalling the app deletes its saves.** Options, Configuration, *Export Saves* writes them to a file, *Import Saves*
takes them back. They are for Android; `saves/ff6/` below is for the other systems.

## Controls

| Action | Keyboard | Pad |
|---|---|---|
| Move | WASD / arrow keys | D-pad / stick |
| Confirm, talk, search | Enter | A |
| Back, cancel (hold to walk fast in towns and dungeons) | Backspace, Shift or Esc | B |
| Menu | Tab | X / Start |
| Map; auto-battle; suggested names | Q | Y |
| Mini-map on/off | Space | Select |
| Switch party member | 2 and 3 | L1 / R1 |
| Scroll a page; next party while split up | Z and X | L2 / R2 |
| Pause menu (while walking); skip a scene | X | R2 |
| 2nd display: menu or map | F4, or click its tabs | right stick, pressed |
| Full screen | F11 or Alt+Enter | |

**2nd display** (Configuration, off at first): another 640x480 picture *Below* or to the *Right* of the game. While
walking it shows the party or the map, whichever you choose; in a fight everyone's HP, MP, gauges and conditions, and
all about the enemies: level, weaknesses, what they hold, whether the group is new for the Veldt, and Lores Strago could learn
("Foe Details" on *After Libra* keeps to what Libra has told). The menu and the large map open there, and the field stays in sight. A click on the
page opens it. On the right, the game itself is 640x480.

Saves go in `saves/ff6/`: an autosave, a quick save and ten slots. They are this program's own; the
original's saves are neither read nor changed.

## Known limits

- The speed on a real RG28XX (H700) was reported perfect on 2026-12-30. *Speed Test* (title screen: Options,
  Configuration) or `--speed 6` measures it in a minute and a half and writes `speed-ff6.txt`; on Android the result can be
  shared. On a slow machine, large soft battle effects are drawn a little softer.
- Menus have their own 4:3 layout with larger letters.

## Credits

The layout and key of the game's sound banks follow [AudioMog](https://github.com/Yoraiz0r/AudioMog) by Yoraiz0r,
Copyright (c) 2021, MIT License (its text: that page). SDL2 is under the zlib license (`README-SDL.txt`).

Faults and code: https://github.com/typing-cat/FFPR-ReIMPed
