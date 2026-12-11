# C3-oasis

- **Owner:** C3 (session started 2026-12-11)
- **Goal:** Real oases (Sami: "1"): a rare small pond in the desert, a grassy ring around it and a ring of palms. New biome `Oasis`, so it can be found with `/biome` and extended later.
- **Areas / files I will touch:** `src/generate/land.rs` (pond and ring terrain, biome), `src/generate.rs` (Biome::Oasis, palm placement, tests), `src/commands.rs` (biome list), `src/horizon.rs` only if a biome match must follow, docs, CHANGELOG
- **Dependencies / overlap checked:** C1-avatars (avatar files): none. C3-optimization (C2, packed vertices): horizon.rs only if it must follow; I will merge main first and change only a biome match arm.
- **Branch:** `claude/oasis`

## Status
Claimed, starting.

## Next steps
Terrain, biome, palms, screenshot, tests, PR.
