# Texture change, before and after (C2, PR #14)

- `texture-sheet-*.png`: the generated 16x16 textures enlarged 6x. Rows top to bottom: grass, dirt, stone, wood, leaves, sand, water, snow. Columns: top, side, bottom. Made with `YW_ATLAS=out.ppm cargo test dump_atlas -- --ignored`.
- `game-*.png`: the menu background camera, seed 7 (`YW_SEED=7`), 1280x720, desktop debug build under `xvfb-run` with software Vulkan, about 40 s after start.

Limits: the menu camera moves, so the two game shots are not the same view. Only dirt and grass are visible in them. No water, shoreline, forest-near/far or mountain shots. Not captured on a phone. "Before" is main with the first dirt/grass change (PR #12); the older look is not captured.
