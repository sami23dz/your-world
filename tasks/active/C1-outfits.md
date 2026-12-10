# C1-outfits

- **Owner:** C1 (session started 2026-12-10)
- **Goal:** the wanderer can wear 3D hair, a cape and a hat made of little blocks, which swing when he moves; pieces can come from mod files.
- **Areas / files I will touch:** `src/character.rs` (outfit slots, attach + swing), new `src/outfit.rs` (piece format, built-ins), `src/package.rs` and `src/mods.rs` (read a mod's outfit pieces, small addition only), `src/settings.rs` only if a test needs it, `docs/systems/character.md`, `docs/mods.md`, `docs/game-design.md`, `docs/roadmap.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** only other active claim is C3-optimization, which lists no files right now. No overlap.
- **Branch:** `claude/outfits`

## Acceptance checks

- [ ] In game, the wanderer shows 3D long hair, a cape and a hat; hair and cape swing when walking
- [ ] A mod folder can add a piece (boxes + texture) and it shows up
- [ ] `cargo test` passes
- [ ] Phone check not possible here; screenshots instead

## Plan

1. Piece format: boxes with size, offset and texture rectangle, a body part to attach to, a swing amount.
2. Slots: hair, hat, top, legs, shoes, back. Built-in: long hair, cape, hat.
3. Mod loading of pieces from the package folder.
4. Docs, screenshots, PR.

## Status

- Done: design answers from Sami (little blocks with own texture, simple swing, system plus 3 samples, mod files with some built in).
- In progress: reading package.rs / mods.rs.
- Not tested: phone.

## Next steps (so anyone can continue)

- Build step 1 on branch `claude/outfits`.
