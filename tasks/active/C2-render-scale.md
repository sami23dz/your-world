# C2-render-scale

- **Owner:** C2 (session started 2026-12-13)
- **Goal:** a "Resolution" setting (100%, 85%, 75%, 60%, 50%) that draws the 3D world smaller and stretches it, so phones reach 30 fps; HUD stays sharp.
- **Areas / files I will touch:** new `src/scale.rs`, `src/settings.rs` (new setting `scale`, DEFS grows to 7), `src/lib.rs` (register system), docs/systems, CHANGELOG. No shaders, no stream.rs.
- **Dependencies / overlap checked:** active claims C1-hair (avatar/outfit) and C3-optimization (mine, other items only). No overlap.
- **Branch:** `claude/render-scale`

## Plan

1. 3D camera renders into an Image of window size x scale; a full-screen UI ImageNode (behind the HUD) on a Camera2d shows it.
2. At 100% nothing changes (no extra camera, no image).

## Status

- In progress: implementing.

## Next steps (so anyone can continue)

- Auto mode: lower the scale when fps stays low (ask Sami).
