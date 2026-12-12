# C3-rain-shadow

- **Owner:** C3 (session started 2026-12-12)
- **Goal:** Step 4 of the real-world generation (Sami: "2"): prevailing wind from the west; land downwind of a mountain range gets drier (rain shadow, deserts), the windward side a little wetter. Biomes then follow the mountains.
- **Files / areas I will touch:** `src/generate/land.rs` (`climate`), `src/generate.rs` (a small cache field, tests), `docs/systems/world-generation.md`, `docs/game-design.md` (decision note), `CHANGELOG.md`.
- **Dependencies / overlap checked:** C1-hair, C1-no-tree (objects): none. C3-optimization (C2): none (no render or stream files).
- **Status:** Starting.
- **Next steps:** shadow function with a coarse cache, wire into moisture, biome map before and after, tests, docs, PR.
