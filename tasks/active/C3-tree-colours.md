# C3-tree-colours

- **Owner:** C3 (session started 2026-12-10)
- **Goal:** Each biome's trees get real-life log and leaf colours as their own blocks (Sami chose separate blocks so trees can be planted anywhere later). Step 1 of 2: colours only. Step 2 (later): new tree shapes per biome (birch, palm, baobab, kapok, willow, spruce).
- **Areas / files I will touch:** `mods/base/mod.wat` (new blocks appended after `pine_leaves`), `src/render.rs` (birch bark pattern, per-pattern variant caps in `Layout`), `src/generate.rs` (tree species to blocks), `src/horizon.rs` (far tree colours), `src/breaking.rs`, `src/player.rs`, `src/mods.rs` tests, docs and CHANGELOG
- **Dependencies / overlap checked:** C1-look (character files), C3-optimization (no files right now): no overlap.
- **Branch:** `claude/tree-colours`

## Status
Claimed, starting.

## Next steps
Add blocks, species mapping, far colours, tests, screenshots, PR.
