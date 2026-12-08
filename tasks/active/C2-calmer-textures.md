# C2-calmer-textures

- **Owner:** C2 (session started 2026-12-08)
- **Goal:** grass, dirt and stone textures are less noisy (lower contrast, fewer specks); trees and everything else stay as they are.
- **Areas / files I will touch:** `src/render.rs` (only the grass, dirt and stone arms and the soil helper of `pixel`), `docs/systems/block-textures.md` (a line), `CHANGELOG.md`, `docs/screenshots/c2-calmer-textures/`.
- **Dependencies / overlap checked:** C3 lists `src/render.rs` for meshing, I touch only the painting; C1 horizon: no base colour change.
- **Branch:** `claude/calmer-textures`

## Acceptance checks

- [ ] Visibly calmer grass, dirt, stone; trees, sand, water, snow untouched
- [ ] `cargo test` passes
- [ ] Before/after pictures; not tested on a phone

## Plan

1. Lower tone range and speck rates, check pictures, PR.

## Status

- Done: claimed.

## Next steps (so anyone can continue)

- Start from the plan.
