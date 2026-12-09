# C3-far-grass-fade

- **Owner:** C3 (session started 2026-12-09)
- **Goal:** Far grass colour fades over biome edges like the near grass, instead of a hard step.
- **Areas / files I will touch:** `src/horizon.rs` (grass colour of far cells only), docs/systems/world-generation.md, `CHANGELOG.md`
- **Dependencies / overlap checked:** no other claim touches horizon.rs (C3-optimization claims none).
- **Branch:** `claude/far-grass-fade`

## Status
Claimed, starting.

## Next steps
Blend each far cell's grass colour with its neighbours, screenshot, tests, PR.
