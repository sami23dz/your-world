# C1-no-tree

- **Owner:** C1 (2026-12-12)
- **Goal:** Sami: remove the tree, keep the grid/object design; the tree comes back later.
- **Files:** `src/objects.rs` (drop the tree and its colours), `src/object_render.rs` (drop the painted tree texture), `src/commands.rs` (`/object` helper testable without the tree), docs (`docs/systems/objects.md`, `docs/roadmap.md`, `docs/game-design.md`), `CHANGELOG.md`, tree screenshots.
- **Overlap:** none (C3-optimization: chunk meshing and generation; C1-hair paused).
- **Branch:** `claude/no-tree`

## Status

- Started.

## Next steps

- Remove the tree, keep shapes, object store, renderer, `/object`, voxel cubes with UVs; update docs; PR.
