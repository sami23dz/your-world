# C2-tree-textures

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** tree trunks (wood) and leaves look good, in the same classic pixel style as the rest.
- **Areas / files I will touch:** `src/render.rs` (only the wood and leaves arms of `pixel` and their tests), `docs/systems/block-textures.md`, `CHANGELOG.md`, `docs/screenshots/c2-tree-textures/`.
- **Dependencies / overlap checked:** C3 (optimization, PR #13) lists `src/render.rs` for meshing/memory, I only touch the painting code; C1 (horizon quality) reads block colours for far trees: I keep the wood and leaves base colours in `mods/base/mod.wat` unchanged unless I tell C1.
- **Branch:** `claude/tree-textures`

## Acceptance checks

- [ ] Trunk and leaves look better close up and at tree distance
- [ ] Hole share of leaves stays in the tested range; `cargo test` passes
- [ ] Before/after pictures in `docs/screenshots/c2-tree-textures/`
- [ ] Not tested on a phone (cloud only)

## Plan

1. Look at the current tree up close (sheet and in-game).
2. Repaint wood and leaves, check, PR.

## Status

- Done: claimed.
- In progress: step 1.

## Next steps (so anyone can continue)

- Start from the plan.
