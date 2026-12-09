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

**Grass tint.** There is one grass block. Its colour depends on where it is: `Generator::grass_tint(biome)` gives a colour shift from plains grass (plains 1, forest deeper green, pines darker and bluer), and `tint_nodes(chunk)` blends the biomes around 3x3 points 8 blocks apart so the colour fades over biome edges (the same point gives the same value in every chunk that shares it). The mesher writes the tint into the vertex colour of grass faces per vertex and the plain shade into `uv_b.y` plus one; `blocks.wesl` applies the tint only to green texels, so the dirt under the turf keeps its colour. The far horizon uses the biome tint per cell (`Cell.hue`), averaged over the 3x3 cells around it so it fades over biome edges. To change a biome colour, edit `grass_tint`. Placed grass takes the colour of its place. It also applies to old worlds.
