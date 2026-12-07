# Saving and time

Code: `src/save.rs`, `src/clock.rs`.

## Saving

The game continues the world you left (same seed, blocks you changed, where you stood, the time of day). It saves a few seconds after you change blocks, every 20 seconds otherwise, and when the app is put away or closed.

- Desktop: `./saves/world.yw` (set `YW_DIR` to use another folder). Android: the app's private folder.
- `YW_SEED=123 cargo run` plays (and saves) world `123` separately in `world-123.yw`. To start a fresh world, delete `world.yw`.
- Blocks are saved by name, so adding, removing or reordering mods never turns one block into another. Edits to a block whose mod is missing are skipped.
- A save that cannot be read is kept as `world.bad`, never overwritten.
- Flowing water is not saved. It is worked out again from the water sources and your edits.

## Time

A full day lasts 600 seconds by default. A mod changes it with `setting("day_length", seconds)`.
