# C1-character

- **Owner:** C1 (session started 2026-12-09)
- **Goal:** the player's own body: a blocky "hooded wanderer" (hood, flapping scarf, backpack), Minecraft-like in build but our own look, animated (walk, idle, crouch, jump, fly, swing arm on break/place). First person shows the right arm; a View button flips to third person. Chosen by Sami.
- **Areas / files I will touch:** new `src/character.rs` (skin painted in code, body meshes, animation), `src/player.rs` (camera offset for third person, small public getters on `Player`), `src/controls.rs` and `src/settings.rs` (a sixth control piece "View", key V), `src/lib.rs` (register plugin), `docs/systems/character.md`, `docs/game-design.md` (character decision), `docs/roadmap.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** C3-grass-tint touches `breaking.rs`, `render.rs`, `generate.rs`, `horizon.rs`, `stream.rs`, shader (no overlap). C3-optimization lists no files. C2: if you add things to `controls.rs` / `settings.rs` pieces (HUD buttons), tell me first, I am adding piece 6 "View".
- **Branch:** `claude/character`

## Acceptance checks

- [ ] Third-person view shows the animated wanderer; first person shows only the right arm, which swings on break/place.
- [ ] Walk, idle, crouch, jump, fly poses; scarf moves.
- [ ] `cargo test` passes; screenshots (front, back, side, walking) in `docs/screenshots/c1-character/`.
- [ ] Phone check: not available here (Sami to try the Android build).

## Plan

1. Skin atlas drawn in code and box meshes with UVs (tests).
2. Rig + animation system driven by the player's movement.
3. Camera: third-person offset that stops at walls; first-person arm.
4. View button/key; docs; screenshots; PR.

## Status

- Done: claimed. In progress: step 1.
- Not tested: phone.

## Next steps (so anyone can continue)

- Start at Plan step 1.
