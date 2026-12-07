# C3-optimization

- **Owner:** C3 (session started 2026-12-07)
- **Goal:** the game runs smoother and loads faster on Sami's phone.
- **Areas / files I will touch:** `src/stream.rs`, `src/render.rs`, `src/horizon.rs` (mesh settings only), `src/lib.rs` (thread pool setup only; C1 may also edit it), `Cargo.toml` (release profile), `docs/architecture.md`, `CHANGELOG.md`
- **Branch:** `claude/optimization`

## Plan

Round 1 (Sami said start, 2026-12-07):
1. More background threads for chunk building (Bevy default: 25% of cores, max 4).
2. Raise the cap on chunk jobs in flight (`MAX_TASKS`, 6).
3. Water redraws off the main thread (taps stay instant on the main thread).
4. Chunk and horizon meshes `RENDER_WORLD` only, so no second copy in memory.
5. Release profile: `lto` and `codegen-units = 1`.

Round 2 (saved for later, not started, ask Sami first):
6. Packed vertices (44 bytes per vertex now, aim about 12; needs a custom vertex shader).
7. Compressed chunk sections (64 KB per chunk now, about 300 MB at view 32).
8. Bitmask (binary) greedy meshing.
9. Occlusion culling by chunk section (hills, cave walls).

## Status

- Done: audit. Release timing on a 2-core cloud server, seed 42 at spawn: generate 0.66 ms, mesh 1.4 ms, 3800 vertices per chunk.
- In progress: round 1.
- Not tested: nothing on a phone.

## Next steps (so anyone can continue)

- Branch `claude/optimization`, round 1 items in order.
