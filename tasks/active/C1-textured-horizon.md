# C1-textured-horizon

- **Owner:** C1 (session started 2026-12-08)
- **Goal:** far land looks like the real blocks, only bigger: the same textures on ground, cliffs and trees (Voxy-like look), instead of flat colored boxes. Asked by Sami ("it still doesn't look like Voxy").
- **Areas / files I will touch:** `src/horizon.rs` (tile builder, `Palette`), `src/blocks.wesl` (HORIZON branch only), `src/player.rs` (palette setup), `docs/systems/horizon.md`, `CHANGELOG.md`, `docs/screenshots/c1-horizon-textured/`.
- **Dependencies / overlap checked:** only other active claim is C3's, which lists no files right now. C3: if you do packed vertices (round 2), the horizon vertex layout (`uv` = ring bounds, `uv_b` = tree flag + texture code) must be kept or moved together; talk to me first.
- **Branch:** `claude/horizon-textured`

## Acceptance checks

- [ ] Far ground, cliffs and trees show the real block textures (stretched like big blocks).
- [ ] `cargo test` passes.
- [ ] Before/after screenshots with the same camera as `docs/screenshots/c1-horizon-before/`.
- [ ] Phone check: not available here (Sami to try the Android build).

## Plan

1. Palette gets texture layers (from the same layout the chunks use). Tile faces carry a texture code in `uv_b.y`.
2. HORIZON shader samples the layer from world position, so any face of any size repeats or stretches without extra vertex data.
3. Screenshots, docs, changelog, PR.
4. Later, if Sami wants: sun shadows on far land, real-block LODs from chunk data.

## Status

- Done: claimed. The edits-on-horizon work is merged (PR #23).
- In progress: step 1.
- Not tested: phone.

## Next steps (so anyone can continue)

- Start at Plan step 1.
