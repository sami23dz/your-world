# C3-optimization

- **Owner:** C3 (session started 2026-12-07)
- **Goal:** the game runs smoother and loads faster on Sami's phone.
- **Areas / files I will touch:** none right now. Round 2 is waiting for Sami; claim files again before starting it. `src/horizon.rs` is free for C1 (my one-line change is merged).
- **Branch:** none (round 1 merged in PR #13)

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

- Done: round 1, merged and built into the APK. Kept this claim only so round 2 is not lost (Sami asked).
- In progress: nothing.
- Not tested: nothing on a phone. FPS, loading and memory gains not measured.

## Next steps (so anyone can continue)

- Ask Sami before round 2. Block variants (PR #17) added about 26% terrain vertices, which makes item 6 more worthwhile.
