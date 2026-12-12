# C3-cave-view

- **Owner:** C3 (session started 2026-12-12)
- **Goal:** Sami's bug (his picture bc_b): near a mountain you can see through it / behind it before a cave is drawn, and the cave inside only appears once you are very close. Reproduce it on a mountain cave mouth, find the cause (real chunk range vs the far horizon shell, which has no cave interiors), and fix it.
- **Files / areas I will touch:** `src/horizon.rs`, `src/blocks.wesl` (horizon cut), maybe `src/stream.rs` (cover rectangle, mesh order), tests, `docs/systems/` (horizon page), `docs/roadmap.md` (remove the known bug), `CHANGELOG.md`.
- **Dependencies / overlap checked:** C1-hair, C1-no-tree (objects): none. C3-optimization (C2): says it touches no files now; I will not change vertex or chunk mesh layouts.
- **Status:** Reproducing.
- **Next steps:** find a cave mouth, screenshots at three distances, locate the cause, fix, test, docs, PR.
