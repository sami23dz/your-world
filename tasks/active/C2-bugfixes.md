# C2-bugfixes

- **Owner:** C2 (session started 2026-12-09)
- **Goal:** fix the bugs from Sami's bug hunt, in priority order: command crashes and freezes, then mod limits, then chunk-border shading.
- **Areas / files I will touch:** `src/commands.rs`, `src/console.rs`, `src/mods.rs`, `src/render.rs` (meshing and Layout only), `docs/systems/commands.md`, `docs/mods.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C1-character touches player.rs/controls.rs/settings.rs (I stay out of them; the stuck-input bug there waits). C3-far-grass-fade touches horizon.rs only. C3-optimization claims no files.
- **Branch:** `claude/bugfixes`

## Acceptance checks

- [ ] `/é`, huge `/fill`, `/clone`, `/tp` no longer crash or freeze (tests)
- [ ] `/setblock` on yourself does not trap the player
- [ ] A failed command keeps its text in the box
- [ ] Mods: bad block id is ignored, memory capped, many blocks stay inside 256 texture layers
- [ ] Border faces shaded like interior ones

## Status

- Done: claimed

## Next steps (so anyone can continue)

1. commands/console fixes. 2. mods.rs limits + render.rs Layout. 3. chunk-border shading.
