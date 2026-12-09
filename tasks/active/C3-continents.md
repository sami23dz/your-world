# C3-continents

- **Owner:** C3 (session started 2026-12-10)
- **Goal:** Step 1 of the continent-scale world: continents about 6,000 blocks across with plenty of ocean and some islands, a gentle slope from the interior to the sea so rivers run the whole way, spawn always on land. Later steps (not in this task): climate by latitude, ranges and big rivers fitted to continents, more biomes (the biome choice stays one table so new biomes can be added and replace places, e.g. an always-cold polar biome).
- **Areas / files I will touch:** `src/generate/land.rs` (continent field and inland slope), `src/generate.rs` (spawn search range, tests), `docs/systems/world-generation.md`, `docs/game-design.md` (decision line, only Sami's words), `CHANGELOG.md`
- **Dependencies / overlap checked:** C2-bugfixes (bugs, not generation) and C3-optimization (no files right now): no overlap. `src/generate/rivers.rs` read only.
- **Branch:** `claude/continents`

## Status
Claimed, starting. Sami's picks: continents about 6,000 blocks, plenty of ocean with islands, cold north and hot south (step 2), old worlds change too.

## Next steps
Continent field + islands, map picture to tune, inland slope, spawn, tests, PR.
