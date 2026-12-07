# C1-horizon-quality

- **Owner:** C1 (session started 2026-12-07)
- **Goal:** distant terrain looks like the same world as the loaded chunks (review finding 1, assigned by Sami). Capture first, then fix what the pictures show.
- **Areas / files I will touch:**
  - Phase A (capture): `src/player.rs` (`load_world`: dev env vars `YW_CAM`, `YW_TIME`, `YW_PLAY` for repeatable screenshots), `docs/visual-direction.md` (capture recipe), `docs/reviews/screenshots/` (PNGs for ChatGPT), `docs/systems/horizon.md`.
  - Phase B (fixes, **not started, needs Sami's OK**): `src/horizon.rs`, `src/blocks.wesl` (HORIZON branch), maybe `src/generate.rs` (`far_trees`). **Overlap:** C3's claim lists `src/horizon.rs` (mesh settings only). Sami to confirm before I touch it.
- **Branch:** `claude/horizon-quality`

## Plan

1. Add the capture env vars. Capture "before" shots at fixed seed, position, direction and time: ground level, forest near/far, mountain skyline, shoreline, horizon from a hill.
2. Commit the shots under `docs/reviews/screenshots/2026-12-07-horizon-before/` with a README (commit, settings, limits).
3. Check each horizon finding against the pictures: ring bands, far tree shapes, lighting seam, missing edits. Say confirmed / not confirmed.
4. Ask Sami which fixes to do. Then fix, capture "after" with the same shots, update docs and changelog.

## Status

- Done: claimed.
- In progress: phase A.
- Not tested: nothing on a phone (screenshots are software Vulkan, they show looks, not speed).

## Next steps (so anyone can continue)

- Start at Plan step 1.
