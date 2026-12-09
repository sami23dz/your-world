# C3-haze-light

- **Owner:** C3 (session started 2026-12-09)
- **Goal:** Haze and golden light closer to Sami's reference pictures: valleys fading into blue layers, warm low sun, mist in valleys.
- **Areas / files I will touch:** `src/blocks.wesl` (the fog and lighting end of the fragment only, not the WATER branch), `src/clock.rs` (colour functions), `src/sky.wesl` (haze only), `docs/systems/block-textures.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C2-autocomplete (console only), C3-optimization (no files right now): no overlap.
- **Branch:** `claude/haze-light`

## Status
Claimed. Taking baseline screenshots at sunrise, noon and sunset.

## Next steps
Tune fog tint by distance and height, golden-hour light colour, then screenshots, tests, PR.
