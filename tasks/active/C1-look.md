# C1-look

- **Owner:** C1 (session started 2026-12-10)
- **Goal:** the default character looks like Sami's reference picture: bare blocky body with a face, puffy layered 3D clothes (hoodie, cuffs, wide pants, boots), messy 3D strand hair with a bun; every piece and the skin can be recoloured.
- **Areas / files I will touch:** `src/character.rs` (bare body, face, skin tone; wanderer parts removed from the body), `src/outfit.rs` (tint, new built-in pieces, wanderer pieces), `src/commands.rs` + `src/console.rs` only if `/wear` needs a colour argument, `docs/systems/character.md`, `docs/mods.md`, `docs/game-design.md`, `CHANGELOG.md`.
- **Dependencies / overlap checked:** only other active claim is C3-optimization, which lists no files. No overlap.
- **Branch:** `claude/look`

## Acceptance checks

- [ ] Screenshots front and back show a bare-body character in the layered hoodie/pants/boots outfit with messy hair and a bun
- [ ] `/wear` can set a colour per piece and `/skin` a skin tone
- [ ] `cargo test` passes
- [ ] Phone check not possible here; screenshots instead

## Plan

1. Bare body (skin + face) and the wanderer parts moved into outfit pieces.
2. Tint colour on pieces (greyscale textures times colour).
3. New built-in pieces: hoodie (body + sleeves + cuffs), wide pants + cuffs, boots, messy hair with bun.
4. Docs, screenshots, PR.

## Status

- Done: Sami's answers (wanderer becomes pieces, skin/face/body build/colours wanted, tattoos and scars possibly later, rebuild the look first).
- In progress: reading character.rs skin code.
- Not tested: phone.

## Next steps (so anyone can continue)

- Build step 1 on branch `claude/look`.
- Later (not this task): face styles, body build, tattoos and scars, customise screen, saving the outfit.
