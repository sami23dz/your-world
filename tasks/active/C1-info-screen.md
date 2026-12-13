# C1-info-screen

- **Owner:** C1 (session started 2026-12-13)
- **Goal:** A Minecraft-style info panel (position, chunk, facing, biome, time, looking-at block, chunks loaded, GPU) that Sami can cycle Basic / Full / Off with an "i" button, F3, or a Video setting.
- **Areas / files I will touch:** `src/player.rs` (`show_status`, `Status` node), `src/settings.rs` (new `info` setting), `src/console.rs` (second button next to "/"), new `src/info.rs` (text builder), `src/lib.rs` (register), docs `docs/systems/menu-and-settings.md`, `CHANGELOG.md`
- **Dependencies / overlap checked:** C1-hair (mine, no overlap), C3-optimization (C2; touches no files per its claim). None.
- **Branch:** `claude/info-screen`

## Acceptance checks

- [ ] "i" button / F3 cycles Basic, Full, Off; choice is saved
- [ ] Full panel shows XYZ, block, chunk, facing, biome, time, target block, chunks, GPU
- [ ] `cargo test` passes
- [ ] Real phone layout not testable here (screenshots on desktop only)
- [ ] Screenshots Basic / Full

## Plan

1. Settings `info` (0 Basic, 1 Full, 2 Off). 2. `info.rs` builds text from a plain data struct (testable). 3. Button + F3. 4. Screenshots, docs, PR.

## Status

- Done: claim
- In progress: code
- Not tested: phone

## Next steps (so anyone can continue)

- Implement per plan on branch `claude/info-screen`.
