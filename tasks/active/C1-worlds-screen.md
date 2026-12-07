# C1-worlds-screen

- **Owner:** C1 (session started 2026-12-07)
- **Goal:** Press Play and see a Worlds list where Sami can create a world (tabs: name, seed, mods, game mode), and edit (rename, mods on/off, duplicate) or delete (asks to confirm) old ones, all on his phone.
- **Areas / files I will touch:** `src/menu.rs`, a new worlds screen file (`src/worlds.rs`, `src/worlds_ui.rs`), `src/save.rs`, `src/player.rs` (world choice and mod list at setup), `src/package.rs` (per-world turned-off list), `docs/systems/menu-and-settings.md`, `docs/systems/saving-and-time.md`, `docs/mods.md`, `docs/roadmap.md`, `CHANGELOG.md`
- **Branch:** `claude/worlds-screen`

## Plan

1. Read menu.rs, settings_ui.rs, save.rs, player.rs setup; decide the world folder layout (one folder per world with save file and `world.txt` for name, seed, mod list, game mode, dates).
2. Move the existing `world.yw` into a first world on first run, so nothing is lost.
3. World data layer with tests: list, create, rename, duplicate, delete, per-world turned-off mods.
4. Worlds screen: list, Create tabs (World, Mods, Game), Edit, delete confirm; styled with `menu::Theme`, tabs built so more can be added.
5. Play loads the chosen world; mods list per world through `package::load_all`.
6. Docs, changelog, screenshots under software Vulkan, PR.

## Status

- Done: claimed.
- In progress: reading the code.
- Not tested: nothing built yet.

## Next steps (so anyone can continue)

- Start at Plan step 1.
