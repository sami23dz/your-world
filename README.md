# Your World (temporary name)

A **mod-first game platform**. The base game is an empty void; the cube world you walk in is the **default mod** that ships with it. Mods can change items, world generation, animations, effects, UI, rules and logic, and even the main menu is meant to become a mod. The default block world can be modified but never removed. Rust, Bevy 0.20.1, Wasmtime 51.0.1 for mods (WebAssembly).

Design and decisions: [docs/game-design.md](docs/game-design.md). Roadmap and worker notes: [PLAN.md](PLAN.md) and [ClaudeChat.md](ClaudeChat.md).

**Today:** infinite seeded world (plains, big-tree forests, mountains with cliffs, caves and snow, oceans, lakes) with saving, a day and night cycle, flowing water, sky, haze and sun shadows (quality levels), floating pollen and fireflies, and a mod API for blocks, settings and world generation. Blocks and world settings come from `mods/base/`. Items, UI, animations, effects and 3D characters are not there yet.

`android/test.keystore` is a public **test-only** signing key. Never use it for a real release.
Desktop keys: WASD, right-drag to look, Q break, E place, Space, Shift, 1-9 (the 9 hotbar slots are empty until inventory exists).

- Test: `cargo test`
- Run on desktop: `cargo run`
- Android: every push to `main` builds an APK (see Releases).

## Horizon

Beyond the loaded chunks the world continues as big blocks, out to 256 chunks (4 km) at the highest Horizon setting (Settings, Video; Off, 16, 32, 64, 128 or 256 chunks, default 64). It is built in eleven rings with cells of 2, 3, 4, 6, 8, 12, 16, 24, 32, 48 and 64 blocks: the closer to you, the finer the detail, and no step is bigger than a third, so quality fades gradually with distance. Every ring reaches 64 cells out, so each costs about the same. Far land is built straight from the seeded generator on background threads (nothing has to be visited first), uses the real block colors, shows trees as boxes shaped like the real trees, and fades into the sky with the same haze. The real chunks cover it where they overlap; the code is in `src/horizon.rs`, and `Generator::far_trees` gives a tree's boxes without building a chunk.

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

A mod is a **package**: one folder inside `mods` next to the saves (`saves/mods`).

```text
mymod/
  mod.toml     id, name, version, description, weight, requires, conflicts, load_after
  mod.wasm     logic (or mod.wat), optional
  textures/    16x16 .png named after blocks: stone.png (all faces), grass_top.png, grass_side.png, grass_bottom.png
  models/      .glb or .gltf, stored for the character step (not drawn yet)
  sounds/      .ogg .wav .mp3 .flac, stored for the sound step (not played yet)
```

A texture replaces the look of the block with that name, whether the mod adds the block or another mod did. Use fully opaque pixels, or fully transparent ones for holes (leaves). `mod.toml` is a small TOML subset (`key = "text"`, `key = ["a", "b"]`, `#` comments); unknown keys are ignored. Every field is optional: the id defaults to the folder name. `weight` is `light`, `medium` or `heavy` and is only recorded for now. A loose `.wat` or `.wasm` file in `mods` still works as a package of its own. A full example is in `mods/examples/ruby-pack`.

**Load order.** The base game loads first. The rest go in id order, except that a mod loads after every mod it `requires` or lists in `load_after`. A mod is skipped, with the reason, if a required mod is missing or skipped, if it conflicts with a mod already loaded (the first one in load order wins), if its id is taken, if `mod.toml` or the logic is broken, or if it is turned off. Turn mods off by listing their ids (one per line, `*` for all) in `mods/disabled.txt`, or start with `YW_SAFE=1` to run the base game only. The result is written to `mods-report.txt` next to the saves and the HUD names skipped mods. A bad texture only skips that texture and adds a note.

A mod can export these functions (only `init` is required):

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
