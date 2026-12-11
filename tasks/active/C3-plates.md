# C3-plates

- **Owner:** C3 (session started 2026-12-11)
- **Goal:** Step 1 of the real-world generation (Sami: "your pick"): continents about 12,000 blocks across (now 6,000), tectonic plates, and mountains only as long rare ranges where plates collide (about 5% of land, as tall as now). The "spawn in sight of peaks" rule is removed. Volcanoes later. Rivers, erosion and rain shadow are separate later steps.
- **Areas / files I will touch:** `src/generate/land.rs` (continent scale, range source, spawn), new `src/generate/plates.rs`, tests in `src/generate.rs`, `docs/systems/world-generation.md`, `docs/game-design.md`, `docs/roadmap.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C1-hair (avatar files): none. C3-optimization (C2): render and mesh files, not these.
- **Branch:** `claude/plates`

## Status
Claimed, starting.

## Next steps
Write plates.rs, hook into shape(), measure mountain share and peak height, screenshots, fix tests, PR.
