# The original's engine, and ours

## The original

- **Unity 2019.4, compiled with IL2CPP.** The game code is native (`GameAssembly.dll`). Class and method names come from `global-metadata.dat`. FFVI shares almost all of its engine with the other five Pixel Remasters; the differences sit in classes ending in `FF6` and in the data.
- **Data first.** Nearly everything the game does is in data:
  - 96 master CSV tables (see [DATA-TABLES.md](DATA-TABLES.md)). Everything is tied together by ids: content → item/weapon/armor/ability, command → ability group, monster → AI script, map → script.
  - Tiled-style maps (JSON): tile layers, collision, object groups.
  - A script machine for story scenes (`sc_e_*.json`) and one for monster AI (`sc_ai_*.json`). Both use the same shape: `Mnemonics` of `{mnemonic, operands {iValues[8], rValues[8], sValues[8]}}`, and `Segments` with labels and entry points.
  - Effects as JSON timelines of sprites, particles and sounds.
- **Names in the metadata that matter for FFVI:**
  - `BattleProgressATB` and `BattleProgressATBFF6`, with methods `ATBCalc`, `GetChantingTime` and `CheckAndChangeDyingSpecialAbility` (desperation attacks). Also `BattleATBGauge` and `ATBBattleType` (Active/Wait).
  - The script commands are methods named after their mnemonics. `SysCall` dispatches on a Japanese name; its handlers are in native code, and only the strings are in the metadata.
  - Shops opened by SysCall (`ショップを開く:<place>`) are tied to product groups in native code. See [MAPS.md](MAPS.md) for how ours ties them.
- **Screen.** The original draws its field in a 320×180 view (wide), with the UI at full resolution over it. Battles use a 16:9 layout with the party panel at the bottom right.
- **Saving.** Steam saves are encrypted. Ours never reads or writes them; it has its own JSON saves.

## Ours

The same Rust engine runs all six games (`src/`). The FFVI parts are:

| Original | Ours |
|---|---|
| Master tables | `data/mod.rs` reads the copied CSVs as they are |
| Maps (tile layers, collision, objects) | `world/map.rs`, `field/` |
| Scene script machine | `script/` (`run`, `sys_call`, puppets/`Job`, `route_code` for routes) |
| `BattleProgressATBFF6` | `battle/turns.rs` `run_atb` (FFVI only); the other games keep their own order |
| FFVI damage and magic | `battle/six_sums.rs` `six_physical`, `six_magic` |
| Monster AI scripts | `battle/foes.rs` `foe_choice`, and `six_turn` for FFVI's turn tables |
| Effects | `fx/mod.rs` and `fx/paint.rs` (the effect timelines), `import/effects.rs` |
| Bird view (march on Narshe, airship views) | `world/bird.rs` |
| Screen filters (sepia, mono, wash) | `draw/gfx.rs` `sepia`, `grey`, `Img::fade` |
| Music (HCA) and sounds | `import/hca.rs`, `import/sead.rs`, `device/audio.rs` |
| Shops | `screens/shop.rs` |
| Menus | `screens/menu.rs`, `game/ui.rs` |
| Naming | `screens/title.rs` `name_entry`, `script/party.rs` `rename` |

Ours draws at 640×480 (each field dot doubled) with a 320×240 field view. The 60 extra rows over the original's 180 are handled where it matters: people the original keeps out of sight stay out of sight (see MECHANICS.md, "Out of view").
