# C3-big-rivers

- **Owner:** C3 (session started 2026-12-12)
- **Goal:** Rivers reach the sea across 12,000-block continents (Sami: "finish the rivers"). Measure how many springs reach the sea on the new map, then raise the limits or change the search so nearly all do, without slowing area loading much.
- **Files / areas I will touch:** `src/generate/rivers.rs` (limits, escape search), tests in `src/generate.rs`, `docs/systems/world-generation.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C1-hair (avatar files): none. C3-optimization (C2, packed vertices and meshing): none, I do not touch render or stream code.
- **Status:** Measuring first.
- **Next steps:** Probe test for the share of springs that reach the sea; tune; tests; docs; PR.
