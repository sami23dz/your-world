# C2-hud-editor-bug

- **Owner:** C2 (session started 2026-12-07)
- **Goal:** In Settings > Controls > "Move and resize buttons", the -, +, Reset and Done buttons work, and dragging buttons works, on Sami's phone.
- **Areas / files I will touch:** `src/settings_ui.rs`, `src/controls.rs` (editor and HUD only), `src/settings.rs` if needed, `docs/systems/menu-and-settings.md`, `CHANGELOG.md`. Not `menu.rs`, `save.rs`, `player.rs`, `package.rs` (C1).
- **Branch:** `claude/hud-editor-bug`

## Plan

1. Reproduce in the sandbox by clicking each editor button.
2. Find the cause (suspects: touch versus mouse input, buttons covered by the HUD layer, nothing selected).
3. Fix, add a test that would have caught it, check by screenshot.
4. PR.

## Status

- Done: claimed.
- In progress: reproducing.
- Not tested: nothing yet.

## Next steps (so anyone can continue)

- Start at Plan step 1.
