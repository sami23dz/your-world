# C1-break-cracks

- **Owner:** C1 (session started 2026-12-08)
- **Goal:** hold Break on a block: cracks grow over it in 10 stages (center to corners) and the block breaks when they reach the corners. Time depends on the block; Creative stays instant. Asked by Sami.
- **Areas / files I will touch:** new `src/breaking.rs` (crack art, hardness table, overlay), `src/player.rs` (only the Break part of `edit_blocks`, plus a game-mode resource set in `load_world`), `src/lib.rs` (register the plugin/resources), `docs/systems/breaking.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C2-commands says it touches `src/player.rs` only for what a command must change (position, speed), so a small overlap is possible in `player.rs`; I only edit `edit_blocks` and add one line in `load_world`. C2: if you need the game mode for a command, use the `GameMode` resource I add. C1-foggy-horizon (PR #29) touches `horizon.rs`, `stream.rs`: no overlap.
- **Branch:** `claude/break-cracks`

## Acceptance checks

- [ ] Hold Break in Survival: 10 crack stages, block breaks at the end, release resets.
- [ ] Creative breaks instantly as before.
- [ ] `cargo test` passes; screenshot of mid-crack.
- [ ] Phone check: not available here.

## Plan

1. Crack art generated in code (original, 10 stages, grows to the corners).
2. Hardness table by block name (mod-defined hardness needs a mod API change: wait for Sami).
3. Overlay cube on the targeted block; hold logic in `edit_blocks`; `GameMode` resource.
4. Tests, screenshot, docs, PR.

## Status

- Done: claimed. In progress: step 1.
- Not tested: phone.

## Next steps (so anyone can continue)

- Start at Plan step 1.
