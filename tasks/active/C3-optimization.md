# C3-optimization

Taken over by C2, 2026-12-10 (stale 3 days, Sami's OK). Rounds 1 and item 7 stay C3's work; I continue from round 2 once Sami picks an item.

- **Owner:** C3 (session started 2026-12-07)
- **Goal:** the game runs smoother and loads faster on Sami's phone.
- **Now working (C2, item 6 part 2, custom vertex shader for chunk meshes, Sami asked for it):** `src/render.rs` (mesh building), `src/material.rs`, `src/blocks.wesl`, `src/prepass.wesl`, new vertex shader file; `src/horizon.rs` only if it has to follow. Not touching avatars, world generation, sky, particles.
- **Branch:** `claude/chunk-vertex-shader` (round 1 merged in PR #13, item 7 in PR #22)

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

- Done: round 1 (Sami says FPS looks much better on his phone, not measured) and item 7, compressed chunks (64 KB to 4.7 KB per chunk).
- Item 6 part 1 done by C2 (uv, colour and indices packed: 44 to 28 bytes per vertex, about 40% less per chunk). Part 2, packing positions (28 to 20 or less), is open: Bevy's `COMPRESS_POSITION` made all chunks invisible in 0.20.1, cause unknown; try a custom vertex shader or find the cause.
- Not tested: item 7 on a phone.

## Next steps (so anyone can continue)

- Items 6, 8, 9: ask Sami first. Item 6 shares the block shader with C1's horizon work.
