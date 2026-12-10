# C1-avatars

- **Owner:** C1 (session started 2026-12-10)
- **Goal:** players and mods can add real 3D avatar pieces (hoodie, pants, boots, hair, face, body parts) as `.glb` model files. Each piece fits one slot and moves with the body; any slot can be swapped alone. This is the loader and the limits; online sharing and the "show players' skins" setting come with multiplayer.
- **Areas / files I will touch:** `src/outfit.rs` (pieces get several parts; a part is boxes or a loaded mesh), new `src/avatar.rs` (.glb reader with size limits), `src/package.rs` (find `outfits/*.glb`), `Cargo.toml` (the `gltf` crate, already in the dependency tree through Bevy), docs (`docs/systems/character.md`, `docs/mods.md`, `docs/game-design.md`), `CHANGELOG.md`, one sample model.
- **Dependencies / overlap checked:** only other active claim is C3-optimization, which lists no files. `src/character.rs` untouched except the existing joint names.
- **Branch:** `claude/avatars`

## Acceptance checks

- [ ] A sample `.glb` in a mod folder shows on the character, follows the body and can be swapped/removed with `/wear`
- [ ] Too-big or broken files are skipped with a note, not a crash (tested)
- [ ] `cargo test` passes
- [ ] Phone check not possible here; screenshots instead

## Plan

1. Multi-part pieces in `outfit.rs`.
2. `.glb` reader: nodes named after body parts (head, body, arm_left, arm_right, leg_left, leg_right), vertex colours or an embedded PNG, limits on triangles/texture/size.
3. Mod folder loading, sample model, docs.

## Status

- Done: Sami's decisions (real 3D pieces loaded as mods; online shown only with a setting; the box-look branch `claude/look` is dropped, not merged).
- In progress: starting step 1.
- Not tested: phone.

## Next steps (so anyone can continue)

- Build step 1 on branch `claude/avatars`.
- Later: "show players' skins" setting and syncing avatars online (needs multiplayer), face styles, body build, tattoos, customise screen, saving the look.
