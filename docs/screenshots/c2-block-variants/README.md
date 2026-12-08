# Block variants and classic pixel look (C2)

- `variants-sheet.png`: every variant enlarged 4x. Per block two rows (top, then side), columns are the 8 variants. Order: grass, dirt, stone, wood, leaves, sand, water (1 variant), snow. Made with `YW_ATLAS=out.ppm cargo test dump_variants -- --ignored`.
- `game-after.png`: menu background camera, seed 7, 1280x720, desktop debug build under `xvfb-run` with software Vulkan, about 40 s after start.
- `game-before-pr12.png`: the same setup before this change (after PR #12). The menu camera moves, so the two views differ slightly.

Cost: terrain vertices per chunk 7,893 before, 9,953 after (+26%), seed 42, 36 chunks, from `cargo test vertex_count -- --ignored --nocapture` in a debug build. Not measured on a phone.
Limits: only grass and dirt show in the game shots; no water, forest or mountain shots; not captured on a phone.
