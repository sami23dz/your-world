# C2-cave-light

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** Walk into a cave and see it softly lit, dim near the entrance and getting darker deeper, so caves are visible but still feel like caves.
- **Areas / files I will touch:** `src/render.rs` (baked shading per vertex), `src/blocks.wesl` and `src/material.rs` only if the shader needs a uniform, `src/stream.rs` only for cave-related meshing, `docs/systems/` (new `cave-light.md`), `docs/roadmap.md`, `CHANGELOG.md`. Not `menu.rs`, `save.rs`, `player.rs`, `package.rs` (C1).
- **Branch:** `claude/cave-light`

## Plan

1. Read how chunks are shaded today (baked vertex shading, daylight, `hide_caves`) and what a cave looks like now.
2. Decide the light model with a cheap per-vertex value (sky exposure and depth), keep it phone-cheap.
3. Implement, add tests, look at screenshots under software Vulkan inside a cave.
4. Docs, changelog, PR.

## Status

- Done: claimed.
- In progress: reading the code.
- Not tested: nothing built yet.

## Next steps (so anyone can continue)

- Start at Plan step 1.
