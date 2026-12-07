# C2-block-variants

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** blocks look like classic blocky pixel art (original, in the spirit of Minecraft, no copied assets) and no two neighbouring blocks look identical: each block shows one of 3-4 painted variants, turned a random way by its position.
- **Areas / files I will touch:** `src/render.rs` (texture painting, the chunk mesher's face merging and texture-layer choice, `layers()`, their tests), `src/blocks.wesl` only if the layer or UV handling needs it, `src/material.rs` only if a binding must change (I will announce it first), `src/horizon.rs` untouched, `mods/base/mod.wat` (base colours), `docs/systems/` textures page, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C3 (optimization) lists `src/render.rs` for mesh memory/threading and has PR #13 open; Sami OK'd render.rs edits for texture work (2026-12-07) and chose per-block variants, which also touch the mesher. I will merge main after #13 lands and re-run tests, and measure triangle counts before/after. C1 (horizon quality) reads block colours and `blocks.wesl` HORIZON branch: I won't touch the horizon path; I tell C1 if colours change.
- **Branch:** `claude/block-variants` (revert of PR #14 first on `claude/textures-revert`)

## Acceptance checks

- [ ] PR #14 look is reverted (dirt/grass from PR #12 stay)
- [ ] Each block of one type shows one of 3-4 variants and a 90-degree turn, chosen from its position, the same every time
- [ ] Classic blocky pixel look for grass, dirt, stone, wood, leaves, sand (water and snow later)
- [ ] `cargo test` passes; face count before/after reported; mods' own textures still replace the look
- [ ] Android/device check: not available in the cloud, will say so
- [ ] Before/after screenshots, same seed and spot

## Plan

1. Revert PR #14 (own PR, merge).
2. Measure the mesher: faces per chunk now.
3. Add variants: texture layers per block, variant + turn by position, no merging across different variants.
4. Paint the new look, 3-4 variants per block.
5. Screenshots and measurements, PR.

## Status

- Done: claimed.
- In progress: step 1.
- Not tested: nothing on a phone.

## Next steps (so anyone can continue)

- Start from Plan step 1.
