# World generation

Code: `src/generate.rs` (blocks, caves, trees), `src/generate/land.rs` (the new land), `src/generate/rivers.rs`, `src/noise.rs`.

Each world has a **recipe** (`recipe=` in `world.txt`). It is fixed at creation, so updates never reshape an existing world.

- **1, classic:** worlds made before December 2026: ocean, plains, forest, mountains.
- **2, current:** every new world. Grassland, broadleaf forest, pine forest, desert with dunes, snowy mountains up to about 340 blocks, oceans, lakes and rivers. A new world starts by a river with mountains nearby when it can find such a spot.

**Rivers** start at springs in high land and follow the lowest way down a 24-block grid to the sea. In a hollow they pool and cut out through the lowest rim; a drop of 5 or more is a waterfall in up to three ragged tiers with a pool under each (water seen from the side is drawn as moving white strands, in `blocks.wesl`); they widen downstream and rivers that meet share the rest of the way. Each river is a pure function of its spring, so the order chunks load never changes the land. Paths are cached while the game runs.

Biomes blend gradually: heights come from smooth weights, while ground cover and tree kind are speckled across a wide band.

Known limits:

- Water does not push the player yet (no current).
- Narrow rivers can look broken or vanish in the far horizon.
- Climate is noise only: no rain shadow or north and south.
- Mods have one `forest_amount`, `hill_height`, `mountain_height` for both recipes.

The world is 384 blocks tall. Saves are `YWSAVE2` (two bytes of height per edit); `YWSAVE1` saves still load.

**Pine grass.** The base mod has a block `pine_grass` (id 10, appended after `pine_leaves` so old saves keep their ids), a darker green (0x3a7d4e) that matches the pine trees. The generator uses it instead of `grass` as the surface in the Pines biome, and the far horizon paints Pines ground with it (`Kind::PineGrass`). A mod that does not define it falls back to `grass`. Biome edges change colour in one step, not a blend.
