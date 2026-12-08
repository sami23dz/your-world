# C1-foggy-horizon

- **Owner:** C1 (session started 2026-12-08)
- **Goal:** far land keeps the same block size as the near land (no big chunky cells just outside the real chunks) and fades into fog the farther it is, like Voxy. Asked by Sami.
- **Areas / files I will touch:** `src/horizon.rs` (ring sizes, which tiles are built), `src/blocks.wesl` (haze curve), `src/stream.rs` (fog start/end only), `docs/systems/horizon.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C3-optimization claims no files; C3-rivers touches `src/generate*` only. None.
- **Branch:** `claude/horizon-fog`

## Acceptance checks

- [ ] First far ring has 1-block cells and the land fades smoothly into fog instead of staying crisp.
- [ ] `cargo test` passes; triangle count per reach measured and written in `docs/systems/horizon.md`.
- [ ] Before/after screenshots, same camera as `docs/screenshots/c1-horizon-textured/`.
- [ ] Phone check: not available here. Finer cells mean more triangles, so Sami should try it on the Redmi.

## Plan

1. Haze curve: stronger, starts near the real chunk edge, fully opaque at the end.
2. Ring sizes 1,2,3,4,6,8,12,16,24,32 with `outer = 128 * cell`; skip tiles hidden under the real chunks.
3. Measure triangles, screenshots, docs, PR.

## Status

- Done: claimed.
- In progress: step 1.
- Not tested: phone.

## Next steps (so anyone can continue)

- Start at Plan step 1.
