# Cave light

Code: `src/cave_light.rs` (how strong), the end of the lighting in `src/blocks.wesl` (the light itself), `lamp` in `src/material.rs`.

A soft warm glow follows the player underground. It fades in over about a second as the player goes 3 to 12 blocks below the surface, reaches 14 blocks, and falls off smoothly, so nearby walls and ceiling are readable and what is farther fades to dark. Above ground it is off, so the surface looks exactly as before. It is added to the plain texture colour, so the dark baked shading of deep rock does not swallow it. It costs a few shader operations per pixel and one uniform write when the depth changes.

Tune it with `REACH`, `STRENGTH` and `FADE_IN` in `cave_light.rs`, and the warm tint in `blocks.wesl`.

**Not done:** light that spreads from cave mouths (a cave is brighter near its entrance), glowing ores or mushrooms, and torches. Pools of water in caves still look brighter than the rock around them.

**To look at a cave** in the sandbox: `cargo test cave_save -- --ignored`, then run with `YW_DIR=/tmp/claude-0/ywc YW_SEED=42` and press Play.
