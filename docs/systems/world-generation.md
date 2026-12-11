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

**World map (step 1 of the continent-scale world).** `Generator::continent(x, z)` in `land.rs` is the world map: below -0.22 deep sea, above 0.05 land. A 3,200-block noise makes continents about 6,000 blocks across (about 44% land with seed 7) and a small-scale noise adds islands out at sea. Land rises up to `INLAND_RISE` (20) blocks toward the middle of a continent so rivers always have a way down, and mountain ranges are scaled by distance inland, so coasts and islands are low. Tune the coast with `CONTINENT_SHIFT`. The world is still infinite. Next steps (not built): climate by latitude (cold north, hot south), ranges and big rivers fitted to continents, and more biomes: the biome choice in `land_column` is one list of conditions, so new biomes (for example an always-cold polar one) are added there. Rivers are traced at most 400 steps of 24 blocks (about 9,600 blocks) and the search for a way out of a hollow looks at up to 3,000 cells, so with seed 7 nearly every river reaches the sea (159 of 168 springs; 8 still end in a basin).

**Climate (step 2 of the continent-scale world).** `climate(x, z)` in `land.rs` adds a latitude term to the temperature noise: north (negative z) is cold and south is hot, over `LATITUDE` (12,000 blocks) from the start, so the start is mild and a trip of a few thousand blocks changes the land (pine forest in the far north, desert in the far south). Moisture is higher on coasts (`continent`) and lower inland. Snow line, pines and deserts all follow `climate`. Trees on mountains are pines only where it is not hot. Not built yet: a polar biome (the far north is pine forest all the way), rain shadow behind mountains, jungle and savanna. New biomes go in the condition list in `land_column`.

**Savanna and jungle.** Two biomes from the climate map in the hot south (`land_column`): jungle where it is hot and wet (`t > 0.18`, `m > 0.2`), savanna where it is hot and moderately dry (`t > 0.18`, `m > -0.08`), after desert in the list. Savanna grass is golden olive and has a few lone trees; jungle grass is deep green and has dense trees with many giants (see `grass_tint` and the tree chances in `tree_in`). Far away, jungle looks like forest. They use the existing three tree sizes and leaf block, so the look (acacia shapes, vines, jungle plants, their own leaf colour) is still to design. `/biome` knows both names.

**Acacia.** Savanna Small and House trees are acacias (`Species::Acacia`, `Brush::acacia`): a slim leaning trunk under a wide flat two-layer umbrella of leaves, big ones with a second lower arm. The horizon draws the same shape as a thin trunk box under a wide flat leaf box. Savanna Tower trees stay normal oaks. `tree_in` now returns a `Species` (Oak, Pine, Acacia) instead of a pine flag. Savanna tree chances: small 0.07, house 0.08.

## Tree blocks and colours

Each `Species` (Oak, Pine = spruce and pine, Acacia, Birch, Jungle) has its own log and leaf blocks, named in `Species::names()`: `wood`/`leaves` (oak), `spruce_log`/`pine_leaves`, `acacia_log`/`acacia_leaves`, `birch_log`/`birch_leaves`, `jungle_log`/`jungle_leaves`. They are separate blocks, so a tree can later be planted outside its biome. New blocks go at the end of `mods/base/mod.wat`, so saves keep their block numbers. Colours follow real trees: white birch bark with dark dashes (texture pattern 8) and pale yellow-green leaves, red-brown spruce bark, grey-brown acacia bark under olive leaves, pale grey-green jungle bark under very dark green leaves. Which species grows where: jungle biome = jungle trees; savanna small and house trees = acacia; cold or high land = spruce; birch groves (noise at about 90 blocks) among the plains and forest oaks; everything else oak. Classic worlds stay all oak. A mod without these blocks gets oak instead. Far trees use the same colours (`TreeBox.species`).

**Texture layers.** Tree blocks cost 3 layers each (leaves 6), because every block face has one painting that the shader turns and flips (see `docs/systems/block-textures.md`). A 256-layer card has room for about 60 more blocks, so new species need no shared-painting trick.

**Shapes.** Birch (`Brush::birch`, small and house sizes only): a slim, straight, slightly leaning trunk under a light narrow oval crown, with 2 to 3 tufts on thin side branches. Spruce and pine (`Brush::pine`): tiers of three layers, wide at the bottom where the branches droop and narrowing upward, with gaps of trunk between tiers. Far birches are a thin trunk box under a crown box. Still the old shapes: oak, jungle (tower oak) and palm, baobab, kapok and willow are not built yet.

**Palm and willow.** `Species::Palm`: desert trees (small and house sizes) that grow only where open water lies within about 12 blocks (`near_water`, 8 directions), so they line desert rivers and lakes: a slim curved ringed trunk with 9 drooping fronds. `Species::Willow`: house-size trees on plains and forest banks (any such cell near water gets one with chance 0.45): a short thick leaning trunk, a wide low dome and 16 hanging curtains of leaves. Blocks `palm_log`, `palm_leaves`, `willow_log`, `willow_leaves` (appended to the base mod). `near_water` costs up to 8 column lookups, only when the tree roll already passed. Far trees: palm = thin trunk plus a flat crown box, willow = trunk, dome and curtain boxes.

**Oasis.** `oasis_near` (land.rs): a candidate pond in every 260-block cell (60 percent of cells, hash based), kept only where the climate at its middle is deep desert (temp > 0.14, moisture < -0.06) and the land is at least 3 above the sea. Pond radius 6.5 to 10: a cubic bowl 3 deep with water at the shore level minus 1, a level shore ring clamped to 0 to 1 above the water rising 0.5 per block, blending back into the dunes over 6 to 12 blocks. Desert columns within pond + 9 blocks become `Biome::Oasis` (grass, `/biome oasis`). Palms (chance 0.6 small, 0.45 house) grow in Oasis and Desert only within 12 blocks of open water. Seed 7 has oases around `-3959 8597`.
