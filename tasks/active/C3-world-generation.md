# C3-world-generation

- **Owner:** C3 (session started 2026-12-08)
- **Goal:** A new world on the phone has tall snowy mountains, river valleys, grassland, broadleaf forest, pine forest and desert, blending gradually. Old worlds keep their land.
- **Areas / files I will touch:** src/generate.rs, new src/land.rs, src/lib.rs, src/world.rs (HEIGHT), src/save.rs (format), src/worlds.rs, src/player.rs, src/horizon.rs, mods/base, docs/, CHANGELOG.md
- **Dependencies / overlap checked:** only C3-optimization.md active (claims no files now)
- **Branch:** `claude/world-generation`

## Acceptance checks

- [ ] New worlds show the new land; old worlds unchanged
- [ ] cargo test
- [ ] Android/device check: Sami (APK from CI)
- [ ] Screenshots

## Plan

1. Height 384 + save format that still reads old saves.
2. Per-world recipe; new land in src/land.rs; pine trees.
3. Horizon, spawn, tests, screenshots, PR.

## Status

- Starting.

## Next steps (so anyone can continue)

- Follow the plan above on the branch.
