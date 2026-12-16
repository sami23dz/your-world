# C2-block-icons

- **Owner:** C2 (session started 2026-12-16)
- **Goal:** blocks look like little 3D cubes (top and two sides, shaded) in the hotbar and bag, not a flat texture.
- **Areas / files I will touch:** `src/render.rs` (new `icons()` that draws the cubes from the atlas pixels, plus a test), `src/player.rs` (one new `Icons` resource next to `Atlas`, made in `load_world`), `src/controls.rs` (hotbar icon only), `src/inventory.rs` (icon helper), docs, CHANGELOG.
- **Dependencies / overlap checked:** C1-hair, C1-info-screen (touches `show_status` in player.rs, not `load_world`), C3-optimization (not these files). No overlap.
- **Branch:** `claude/block-icons`

## Status

- In progress.

## Next steps

- None after this PR.
