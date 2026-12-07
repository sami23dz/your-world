# Saving and time

Code: `src/save.rs`, `src/clock.rs`.

## Saving

The game continues the world you left (same seed, blocks you changed, where you stood, the time of day). It saves a few seconds after you change blocks, every 20 seconds otherwise, and when the app is put away or closed.

- Every world has its own folder: `saves/worlds/<id>/` with `world.yw` (the save), `world.txt` (name, seed, game mode, dates, mods turned off) and `mods-report.txt`. Desktop: `./saves` (set `YW_DIR` to use another folder). Android: the app's private folder. See `menu-and-settings.md` for the screens that make, edit and delete worlds.
- An old `saves/world.yw` from before the Worlds list is moved in as the world "My world" the first time. A save that cannot be read is left where it is.
- `YW_SEED=123 cargo run` opens the world with seed 123, or makes one called "Seed 123".
- `YW_SCREEN=worlds|new|edit` opens that Worlds screen at start, for looking at it without clicking.
- Blocks are saved by name, so adding, removing or reordering mods never turns one block into another. Edits to a block whose mod is missing are skipped.
- A save that cannot be read is kept as `world.bad`, never overwritten.
- Flowing water is not saved. It is worked out again from the water sources and your edits.

## Time

A full day lasts 600 seconds by default. A mod changes it with `setting("day_length", seconds)`.
