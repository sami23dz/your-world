# Horizon

Code: `src/horizon.rs`, `Generator::far_trees` in `src/generate.rs`, the `HORIZON` branch of `src/blocks.wesl`.

Beyond the loaded chunks the world continues as big blocks, out to 256 chunks (4 km) at the highest Horizon setting (Settings, Video; Off, 16, 32, 64, 128 or 256 chunks, default 64). It is built in eleven rings with cells of 2, 3, 4, 6, 8, 12, 16, 24, 32, 48 and 64 blocks: the closer to you, the finer the detail, and no step is bigger than a third, so quality fades gradually with distance. Every ring reaches 64 cells out, so each costs about the same. Far land is built from the seeded generator on background threads (nothing has to be visited first) and then corrected with what the player changed: edited chunks that are not loaded are compared with the pristine chunk, and every column whose ground differs (a tower, a house, a pit, a chopped tree) shows in its own block color, while trees standing on changed ground are left out. Tiles that show an edited chunk are rebuilt within about half a second after it unloads or changes (`FarEdits`, `Horizon::follow_edits`). Small edits can be missed by the coarsest rings: a cell shows the biggest change inside it, so a lone block far away may show as a whole cell or not at all. Far land wears the real block textures (the shader places them from the world position: small cells show a texture whole, cells over 4 blocks repeat it every 4; far trees repeat it every 2) with the block colors as the fallback, shows trees as boxes shaped like the real trees, and fades into the sky with the same haze. The real chunks cover it where they overlap; the code is in `src/horizon.rs`, and `Generator::far_trees` gives a tree's boxes without building a chunk.


## Known limitations

The current horizon is a simplified representation (generator plus a summary of player edits), not a full distant copy of the editable world. Far trees use simplified box geometry. Areas still to validate or improve:

- Check for visible transitions or bands between LOD rings while moving; the rings do not yet have a demonstrated seamless morphing solution.
- Player-built structures and terrain edits may not appear in the distant representation because it is generated from the seed generator rather than a complete edited-world snapshot.
- Distant terrain does not currently receive the same directional shadow treatment as nearby chunk geometry.
- Compare distant tree silhouettes and lighting against loaded chunks.

First look at screenshots ([before set](../screenshots/c1-horizon-before/README.md)): the far trees being smooth, untextured and bigger than real trees is clearly visible and swaps in plain view; ring bands and a lighting seam are not obvious in stills (not tested while moving); missing edits is confirmed by the code.

These are known review concerns, not approved implementation tasks. See [the visual rendering review](../reviews/2026-12-07-visual-rendering-review.md). Capture and profile before selecting a fix.

Each ring starts a little under the finer one before it (from 0.8 of that distance), so cliffs on a ring border show no sky through them; trees do not overlap. Far mountain rock is shaded by shape (ridges lighter, gullies dimmer, walls darker at the foot).
