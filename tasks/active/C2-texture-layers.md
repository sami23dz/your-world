# C2-texture-layers

- **Owner:** C2 (session started 2026-12-10)
- **Goal:** stop the texture layer limit (256) from squeezing block looks: read the real limit from the graphics card; share tree pictures with tints; later rotate/flip variants in the shader.
- **Areas / files I will touch:** `src/render.rs` (Layout, layer budget), `src/mods.rs` (layer cap), `src/lib.rs` (one PreStartup system), `src/blocks.wesl` + `src/material.rs` only for the later steps, `docs/systems/block-textures.md`, `docs/mods.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C1-look touches character/outfit/commands/console; C3-optimization lists no files (stale 3 days).
- **Branch:** `claude/layer-limit`

## Acceptance checks

- [ ] Budget follows the card's `max_texture_array_layers` (capped at 480), 240 on a card with 256
- [ ] Mod block cap follows the same limit
- [ ] Tests pass; desktop run shows textures unchanged
- [ ] Not testable here: a real phone

## Status

- Done: claimed

## Next steps (so anyone can continue)

1. layer limit detection. 2. tinted tree blocks. 3. (needs Sami's OK on the look) rotate/flip in the shader.
