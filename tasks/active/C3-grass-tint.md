# C3-grass-tint

- **Owner:** C3 (session started 2026-12-09)
- **Goal:** One grass block whose colour depends on where it is (plains, forest, pines), blending smoothly across biome edges, near and far. Replaces the separate `pine_grass` block from PR #38.
- **Areas / files I will touch:** `src/generate.rs` (tint function, remove pine_grass), `src/render.rs` (mesher: tint per vertex), `src/blocks.wesl` (vertex colour use only, not WATER branch), `src/stream.rs` (compute tint in the mesh job), `src/horizon.rs` (far grass colour), `mods/base/mod.wat`, `src/mods.rs`, `src/breaking.rs`, docs, `CHANGELOG.md`
- **Dependencies / overlap checked:** C3-optimization claims none of these files right now.
- **Branch:** `claude/grass-tint`

## Status
Claimed, starting.

## Next steps
Revert pine_grass, add tint, screenshots at a pine/plains edge, tests, PR.
