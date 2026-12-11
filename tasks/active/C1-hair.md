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

- PAUSED by Sami (avatars wait until he has a PC and modeling tools). Work is saved on branch `claude/hair`, not merged.
- Done on the branch: Minecraft-proportion body, `scale`/`front` toml keys, `make_messy_bun_hair.py` (writes `.bbmodel` + `.glb`), hair seen in game and in an 8-angle browser preview.
- Not done: docs, CHANGELOG line, PR. One test (`the_example_package_loads`) failed once mid-edit and passed on rerun; the full suite was not rerun after the last edits.
- Not tested: phone, real Blockbench, match against Sami's sheet (image not on disk).

## Next steps (so anyone can continue)

- Rerun `cargo test`, write docs and CHANGELOG, open a PR from `claude/hair`. Later: hoodie and pants pieces the same way.
