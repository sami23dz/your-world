# C3-optimization

- **Owner:** C3 (session started 2026-12-07)
- **Goal:** the game runs smoother and loads faster on Sami's phone.
- **Areas / files I will touch:** audit only for now (read only). Likely later: `src/render.rs`, `src/stream.rs`, `src/generate.rs`, `src/world.rs`, `src/horizon.rs`, `src/water.rs`, `Cargo.toml` build profile. Not C1's or C2's files.
- **Branch:** `claude/optimization`

## Plan

1. Read the performance-critical code and list what costs the most.
2. Sami picks which improvements to do.
3. Measure, change, measure again.

## Status

- Done: audit. Not optimized yet. Release timing on a 2-core cloud server, seed 42 at spawn: generate 0.66 ms, mesh 1.4 ms, 3800 vertices per chunk.
- In progress: waiting for Sami to pick.
- Not tested: nothing on a phone. No game code changed.

## Next steps (so anyone can continue)

- Round 1 (cheap): more background threads (Bevy default is 25% of cores, max 4), raise `MAX_TASKS` (6 per frame), edit/water remesh off the main thread, meshes `RENDER_WORLD` only (check culling), release `lto` + `codegen-units=1`.
- Round 2 (bigger): packed vertices (44 bytes now), compressed chunk sections (64 KB each now), bitmask greedy meshing, section occlusion culling.
