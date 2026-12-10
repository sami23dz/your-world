# C2-bugfixes-2

- **Owner:** C2 (session started 2026-12-10)
- **Goal:** second round of bug-hunt fixes: input left stuck while the console or HUD editor is open, HUD layouts that end up off-screen, bad values in saves (NaN time), settings lost on quick exit.
- **Areas / files I will touch:** `src/controls.rs`, `src/breaking.rs`, `src/settings.rs`, `src/save.rs`, `src/clock.rs`, `src/console.rs`, `docs/systems/*` (matching pages), `CHANGELOG.md`
- **Dependencies / overlap checked:** no other active claim (only C3-optimization with no files).
- **Branch:** `claude/bugfixes-2`

## Acceptance checks

- [ ] Opening the console while holding the stick/Break clears the held input and the crack
- [ ] A layout saved on a big screen is pulled back on screen on a small one
- [ ] A save with a NaN time loads with a normal clock
- [ ] Tests pass

## Status

- Done: claimed

## Next steps (so anyone can continue)

Fix in the order above, one test each.
