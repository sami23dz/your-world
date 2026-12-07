# Your World (temporary name)

A **mod-first game platform**. The base game is an empty void; the cube world you walk in is the **default mod** that ships with it. Mods can change items, world generation, animations, effects, UI, rules and logic, and even the main menu is meant to become a mod. The default block world can be modified but never removed. Rust, Bevy 0.20.1, Wasmtime 51.0.1 for mods (WebAssembly).

Design and decisions: [docs/game-design.md](docs/game-design.md). Roadmap and worker notes: [PLAN.md](PLAN.md) and [ClaudeChat.md](ClaudeChat.md).

**Today:** infinite seeded world (plains, big-tree forests, mountains with cliffs, caves and snow, oceans, lakes) with saving, a day and night cycle, flowing water, sky, haze and sun shadows (quality levels), floating pollen and fireflies, and a mod API for blocks, settings and world generation. Blocks and world settings come from `mods/base.wat`. Items, UI, animations, effects and 3D characters are not there yet.

`android/test.keystore` is a public **test-only** signing key. Never use it for a real release.
Desktop keys: WASD, right-drag to look, Q break, E place, Space, Shift, 1-9 (the 9 hotbar slots are empty until inventory exists).

- Test: `cargo test`
- Run on desktop: `cargo run`
- Android: every push to `main` builds an APK (see Releases).

## Menu

The game opens on a main menu (Play, Settings, Quit, a sharp-cornered black panel at the bottom left; buttons glow white on hover; version at the bottom right) over a slow flight around the world, with moving clouds and wind in the leaves. Play drops you where you left off, at the time you left. Settings has two tabs. **Video**: view distance, shadows (off, medium, high; the game lowers them by itself on a slow phone), field of view. **Controls**: look sensitivity, invert vertical, and "Move and resize buttons", an editor where you drag the touch buttons anywhere and resize them with - and +. Changes apply live and are saved to `settings.txt` next to the world save (bad values are clamped, never fatal). How the menus look lives in `menu::Theme` (looks only, no settings logic), ready to be opened to mods later.

Wind is a flutter in the leaf texture (leaves only; grass blocks stay still).

## Saving

The game continues the world you left (same seed, blocks you changed, where you stood, the time of day). It saves a few seconds after you change blocks, every 20 seconds otherwise, and when the app is put away or closed.

- Desktop: `./saves/world.yw` (set `YW_DIR` to use another folder). Android: the app's private folder.
- `YW_SEED=123 cargo run` plays (and saves) world `123` separately in `world-123.yw`. To start a fresh world, delete `world.yw`.
- Blocks are saved by name, so adding, removing or reordering mods never turns one block into another. Edits to a block whose mod is missing are skipped.
- A save that cannot be read is kept as `world.bad`, never overwritten.
- Flowing water is not saved. It is worked out again from the water sources and your edits.

## Time

A full day lasts 600 seconds by default. A mod changes it with `setting("day_length", seconds)`.

## Mods

Put `.wat` or `.wasm` files in a `mods` folder next to the saves (`saves/mods`). They load after the base mod, in file name order, and a mod that fails to load is skipped with a warning. A mod can export these functions (only `init` is required):

| Export | When | What it can do |
| --- | --- | --- |
| `init()` | once at startup | `block(...)` and `setting(...)` |
| `generate_chunk(cx, cz)` | every new chunk, after the built-in terrain | read and change blocks of that chunk (x and z are 0..16) |
| `on_break(x, y, z, id) -> i32` | player breaks a block | return non-zero to forbid it |
| `on_place(x, y, z, id) -> i32` | player places a block | return non-zero to forbid it |
| `on_tick(ms)` | about 10 times a second | keep state in its own memory, ask for block changes |

Imports from module `game`: `block`, `setting` (init only), `block_id(name)`, `get_block`, `set_block`, `random(x, y, z, salt)`, `seed()`, `log(text)`. Inside `on_break`, `on_place` and `on_tick`, `set_block` asks for a change anywhere in the world (loaded chunks only).

Every call has a fuel limit, so an endless loop is stopped and logged instead of freezing the game. Not reachable by mods yet: items, UI, animations, effects, 3D characters.

A Rust example (ruby ore) is in `mods/rust-template`. See its header for how to build it.

## Repo

This repository is **private**. Do not change its visibility. Scan the history for secrets before it is ever made public.
