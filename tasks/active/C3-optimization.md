# C3-optimization

- **Owner:** C3 (session started 2026-12-07)
- **Goal:** the game runs smoother and loads faster on Sami's phone.
- **Areas / files I will touch:** `src/world.rs` (inside `Chunk` only; `get`/`set`/`top` stay the same), `src/render.rs` (`chunk_mesh` block reads only), `docs/architecture.md`, `CHANGELOG.md`
- **Branch:** `claude/chunk-compression`

## Plan

Round 1 (done, merged 2026-12-07):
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

- Done: round 1, merged (PR #13). Sami says FPS looks clearly better on his phone (not measured).
- In progress: item 7, compressed chunk sections (Sami said go).
- Not tested: nothing yet for item 7.

## Next steps (so anyone can continue)

- Time generate + mesh and count bytes before and after; drop the change if meshing gets much slower.
