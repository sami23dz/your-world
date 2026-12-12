# C1-solid-leaves

- **Owner:** C1 (2026-12-13)
- **Goal:** a Video setting "Leaves: See-through / Solid". Solid leaves use the hole-free picture, count as solid blocks for hiding faces (no faces between leaves or leaf and block, no alpha cut-out), so less to draw. Changing it redraws the loaded chunks.
- **Files:** `src/settings.rs` (setting, save, test), `src/render.rs` (`Mesher`, `chunk_mesh` gets a flag, tests), `src/stream.rs` (flag on `Terrain`, redraw on change), docs (`docs/systems/`, `CHANGELOG.md`).
- **Overlap checked:** C3-optimization says it touches no files until a new claim; C1-hair paused (avatar files). Nobody else is on `render.rs`/`stream.rs` right now.
- **Branch:** `claude/solid-leaves`

## Status

- Started.

## Next steps

- Implement, test, screenshot with and without, PR.
