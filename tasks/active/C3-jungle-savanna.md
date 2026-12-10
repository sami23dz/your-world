# C3-jungle-savanna

- **Owner:** C3 (session started 2026-12-10)
- **Goal:** Two new biomes in the hot south: savanna (warm, drier, golden grass, sparse trees) and jungle (hot and wet, deep green, dense and tall trees). They come from the climate map and replace parts of the south's forest, plains and desert-edge.
- **Areas / files I will touch:** `src/generate/land.rs` (biome conditions), `src/generate.rs` (Biome enum, grass tint, tree chances, tests), `src/horizon.rs` (far look), `src/commands.rs` (biome list), `docs/systems/world-generation.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C2-bugfixes (not generation) and C3-optimization (no files right now): no overlap.
- **Branch:** `claude/jungle-savanna`

## Status
Claimed, starting. Looks (tree shapes beyond the existing three sizes, jungle plants, savanna acacia shapes) are left for Sami to decide later.

## Next steps
Add the biomes, biome map to tune, screenshots, tests, PR.
