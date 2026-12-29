# FFPR-ReIMPed: FINAL FANTASY VI

A rebuild of FINAL FANTASY VI (Pixel Remaster) in Rust, made for 640×480 at 60 frames
a second on small ARM Linux handhelds such as the H700. It also runs on Linux PCs and
on Windows. It can be played from start to end.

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

If the game isn't found: `--game "/path/to/FINAL FANTASY VI PR"`. Other options: `--fullscreen`,
`--lang en|fr|de|it|es|pt` (the other languages need the game's own encrypted fonts).

## Controls

| Action | Keyboard | Pad |
|---|---|---|
| Move | WASD / arrow keys | D-pad / stick |
| Confirm, talk, search | Enter | A |
| Back, cancel (hold to walk fast in towns and dungeons) | Backspace, Shift or Esc | B |
| Menu | Tab | Y / Start |
| Map; auto-battle; suggested names | Q | X |
| Mini-map on/off | Space | Select |
| Switch party member | 2 and 3 | L1 / R1 |
| Scroll a page; next party while split up | Z and X | L2 / R2 |
| Pause menu (while walking); skip a scene | X | R2 |
| 2nd display: menu or map | F4, or click its tabs | right stick, pressed |
| Full screen | F11 or Alt+Enter | |

**2nd display** (Configuration, off at first): another 640x480 picture *Below* or to the *Right* of the game. While
walking it shows the party or the map, whichever you choose; in a fight everyone's HP, MP, gauges and conditions, and an enemy's
HP once Libra has told it. The menu and the large map open there, and the field stays in sight. A click on the
page opens it. On the right, the game itself is 640x480.

Saves go in `saves/ff6/`: an autosave, a quick save and ten slots. They are this program's own; the
original's saves are neither read nor changed.

## Known limits

- The speed on a real H700 hasn't been measured yet. `--speed 6` measures it in a minute and a half and writes `speed-ff6.txt`.
  On a slow machine, large soft battle effects are drawn a little softer.
- Menus have their own 4:3 layout with larger letters.

## Credits

The layout and key of the game's sound banks follow [AudioMog](https://github.com/Yoraiz0r/AudioMog) by Yoraiz0r,
Copyright (c) 2021, MIT License (its text: that page). SDL2 is under the zlib license (`README-SDL.txt`).

Faults and code: https://github.com/typing-cat/FFPR-ReIMPed
