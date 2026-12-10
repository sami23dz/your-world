# C3-long-rivers

- **Owner:** C3 (session started 2026-12-10)
- **Goal:** Rivers reach the sea across a whole continent instead of ending early. Measured with seed 7 (168 springs): 122 reach the sea, 14 hit the length limit, 32 end inland because the search for a way out of a hollow gives up after 500 cells.
- **Areas / files I will touch:** `src/generate/rivers.rs` (limits and the escape search), `docs/systems/world-generation.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C2-bugfixes (not generation) and C3-optimization (no files right now): no overlap.
- **Branch:** `claude/long-rivers`

## Status
Claimed, measuring.

## Next steps
Raise `LENGTH` and the escape limit, re-measure, check loading time, tests, PR.
