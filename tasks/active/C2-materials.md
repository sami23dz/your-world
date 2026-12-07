# C2-materials

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** the block textures look like one hand-made set (review finding 2): clearer soil, stone chips, sand, wood and leaves, with a few deterministic variants so big areas don't repeat.
- **Areas / files I will touch:** `src/render.rs` (only the texture-painting functions and their tests, not meshing or memory), `mods/base/mod.wat` (base colors only), `docs/systems/` (a textures note if needed), `docs/visual-direction.md` (nothing unless asked), `CHANGELOG.md`
- **Dependencies / overlap checked:** C3 lists `src/render.rs` (meshing, memory); Sami approved on 2026-12-07 that I edit only the texture part. C1 (horizon quality) reads block colours for the horizon: I keep `mod.wat` colours close and tell C1 if they change. No change to shader bindings, `material.rs` or `lib.rs`.
- **Branch:** `claude/materials`

## Acceptance checks

- [ ] Dirt, grass, stone, sand, wood, leaves look clearly better close up and from a distance
- [ ] `cargo test` passes; existing "no holes in leaves" style tests still pass
- [ ] Android/device check: not available in the cloud, will say so
- [ ] Before/after screenshots at the same seed, spot and time, plus an enlarged texture sheet

## Plan

1. Capture "before" (texture sheet and in-game, seed 7, default spawn).
2. Stronger soil clusters; stone chips; sand grain; wood grain; leaf clusters.
3. A few variants per block picked by block position (no flicker), only if cheap.
4. Grass-side soil colour read from the dirt block instead of a copied constant.
5. Capture "after", run tests, PR into main.

## Status

- Done: claimed.
- In progress: step 1.
- Not tested: nothing on a phone.

## Next steps (so anyone can continue)

- Start from Plan step 1.
