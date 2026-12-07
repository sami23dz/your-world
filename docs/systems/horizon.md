# Horizon

Code: `src/horizon.rs`, `Generator::far_trees` in `src/generate.rs`, the `HORIZON` branch of `src/blocks.wesl`.

Beyond the loaded chunks the world continues as big blocks, out to 256 chunks (4 km) at the highest Horizon setting (Settings, Video; Off, 16, 32, 64, 128 or 256 chunks, default 64). It is built in eleven rings with cells of 2, 3, 4, 6, 8, 12, 16, 24, 32, 48 and 64 blocks: the closer to you, the finer the detail, and no step is bigger than a third, so quality fades gradually with distance. Every ring reaches 64 cells out, so each costs about the same. Far land is built straight from the seeded generator on background threads (nothing has to be visited first), uses the real block colors, shows trees as boxes shaped like the real trees, and fades into the sky with the same haze. The real chunks cover it where they overlap; the code is in `src/horizon.rs`, and `Generator::far_trees` gives a tree's boxes without building a chunk.
