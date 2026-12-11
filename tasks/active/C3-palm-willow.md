# C3-palm-willow

- **Owner:** C3 (session started 2026-12-11)
- **Goal:** Step 3 of real-life trees (Sami: "2"): palms along desert rivers and lakes (oases) and willows on the banks of rivers and lakes in plains and forest, each with its own log and leaf blocks, shapes, and far boxes.
- **Areas / files I will touch:** `mods/base/mod.wat` (4 new blocks appended), `src/generate.rs` (species, placement near water, shapes, far boxes), `src/horizon.rs` (palette array size), `src/breaking.rs`, `src/mods.rs` tests, docs and CHANGELOG
- **Dependencies / overlap checked:** C1-avatars (avatar files): none. C3-optimization (C2, packed vertices): its claim says horizon.rs only if it has to follow; I change one array size and the tree colour lookup in horizon.rs (a few lines), C2 please merge main before touching those.
- **Branch:** `claude/palm-willow`

## Status
Claimed, starting.

## Next steps
Blocks, species, placement, shapes, screenshot, tests, PR.
