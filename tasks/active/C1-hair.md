# C1-hair

- **Owner:** C1 (session started 2026-12-11)
- **Goal:** match Sami's hair reference sheet (layered hair, loose strands, side curtains, a bun): a generator that writes a Blockbench `.bbmodel` (to edit by hand) and the same model as `.glb` (loaded by the game). Body gets exact Minecraft proportions (8 head, 12 legs) so Blockbench pieces fit.
- **Areas / files I will touch:** `src/character.rs` (body proportions, face painting), `src/avatar.rs` (joint positions, a `scale` setting for imported models), `src/outfit.rs` (read `scale` from the toml), `mods/examples/sample-avatar/` (new hair model, generator), docs (`docs/systems/character.md`, `docs/mods.md`), `CHANGELOG.md`.
- **Dependencies / overlap checked:** only other active claim is C3-optimization (now C2's chunk vertex shader work in `src/render.rs`, `src/material.rs`, shaders). No overlap.
- **Branch:** `claude/hair`

## Acceptance checks

- [ ] Eight-angle preview of the hair next to Sami's reference sheet looks close
- [ ] The `.glb` shows on the character in the game; `.bbmodel` generated (not tested in real Blockbench, I cannot run it here)
- [ ] `cargo test` passes

## Plan

1. Body to Minecraft proportions; `scale` for imported models.
2. Generator: cubes (some rotated) with a hair texture, writes `.bbmodel` and `.glb`.
3. Preview in a browser renderer from 8 angles, compare, refine.
4. Docs, PR.

## Status

- Done: Sami's decisions (exact Minecraft proportions; hair first).
- In progress: step 1.
- Not tested: phone, real Blockbench.

## Next steps (so anyone can continue)

- Build step 1 on branch `claude/hair`. Later: hoodie and pants pieces the same way.
