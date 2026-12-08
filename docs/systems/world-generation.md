# World generation

Code: `src/generate.rs` (blocks, caves, trees), `src/generate/land.rs` (the new land), `src/noise.rs`.

Each world has a **recipe** (`recipe=` in `world.txt`). It is fixed at creation, so updates never reshape an existing world.

- **1, classic:** worlds made before December 2026: ocean, plains, forest, mountains.
- **2, current:** every new world. Grassland, broadleaf forest, pine forest, desert with dunes, snowy mountains up to about 340 blocks, oceans, lakes and rivers. A new world starts by a river with mountains nearby when it can find such a spot.

Biomes blend gradually: heights come from smooth weights, while ground cover and tree kind are speckled across a wide band.

Known limits:

- Rivers are valleys cut to sea level, so they are flat: no downhill flow or waterfalls yet.
- Climate is noise only: no rain shadow or north and south.
- Mods have one `forest_amount`, `hill_height`, `mountain_height` for both recipes.

The world is 384 blocks tall. Saves are `YWSAVE2` (two bytes of height per edit); `YWSAVE1` saves still load.
