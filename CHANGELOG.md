# Changelog

One line per change, newest first. Add yours in the same PR as the change. The full text of the older worker log is in [docs/history/](docs/history/).

## Unreleased

- New info screen: the "i" button (or F3, or Video setting Info screen) cycles Basic / Full / Off; Full shows exact position, chunk, facing, biome, time, block looked at, chunks loaded and GPU, like Minecraft's F3 (C1, asked by Sami; not checked on a phone)
- Blocks show as little 3D cubes (top and two shaded sides) in the hotbar and bag instead of a flat texture (C2, asked by Sami).
- The command line is now a chat: plain text is a message, `/` starts a command, recent messages fade over the game, and an on-screen keyboard makes typing work on phones (C3, asked by Sami).
- Inventory: breaking a block in Survival puts it in your bag, placing uses it up; real hotbar with icons and counts, a Bag button and screen (Creative has a Blocks tab with infinite blocks); saved per world (C2).
- New "Resolution" setting (100% to 50%): the 3D world is drawn smaller and stretched, the HUD stays sharp; phones start at 75% (C2, from the fps audit; not measured on a phone).
- New Video setting Leaves: See-through or Solid. Solid leaves have no holes and hide faces behind them, about 26% fewer vertices in forest chunks (C1, asked by Sami)
- Less CPU work per frame: the game no longer rewrites every chunk material each frame (leaf-wind timer and auto-quality did), which made Bevy re-check every chunk each frame; shaders now read Bevy's own clock (C2, from a code audit for low fps; not measured on a phone).
- Rain shadow: wind from the west, so land east of a mountain range is drier and the west side wetter; deserts and plains follow the ranges (C3, asked by Sami).
- The far land is only hidden over chunks that are really drawn, so a chunk still loading no longer leaves a see-through hole in a mountain (C3, Sami's cave bug; likely cause, not confirmed in a screenshot).
- Rivers can run longer (600 steps, bigger hollow search) so almost all reach the sea across the 12,000-block continents: 97 to 99% of springs on seeds 7 and 1 (C3, asked by Sami).
- Chunk vertices are 12 bytes instead of 44, with an own vertex shader (`chunk.wesl`) and 16 bit indices: 149 KB per chunk instead of about 500 KB, no change in looks. The water surface is now exactly 1/8 block lower (was 0.12) (C2, optimization item 6).
- New world rule, first step: grid cells can hold free-shape objects, not only blocks. A shape kit (boxes, wedges, cylinders, cones, blobs, curved tubes, small cubes on a fine grid), an object store with multi-cell footprints and turns, and the `/object` command (C1, asked by Sami). No object ships yet: the tree built for it was taken out at his request and comes back later. Not saved yet.
- Mountains come as a few long ranges where tectonic plates collide (3 to 5% of land instead of 9%), continents are about 12,000 blocks across, and spawn no longer looks for peaks (C3, asked by Sami).
- Real beaches: coasts get a shallow shelf and a gentle sandy slope (median 10 blocks of sand instead of 3), and fewer cliffs (C3, asked by Sami).
- Chunk meshes take about 40% less memory: vertices go from 44 to 28 bytes and indices to 16 bit (308 KB per chunk instead of about 500 KB), no change in looks. Positions are not packed yet (C2, optimization item 6, part 1).
- Desert oases: a rare pond with a grass ring and palms, in a new Oasis biome (C3, asked by Sami).
- Palms grow beside desert rivers and lakes and willows on plains and forest banks, each with its own log and leaf blocks and shape (C3, asked by Sami).
- Birch and spruce have their own shapes: a slim birch with a light oval crown and side tufts, a spruce of drooping tiers (C3, asked by Sami).
- Block variants are now one painting per face that each block turns and flips by its position (grass sides and bark stay upright), instead of 3 to 8 painted copies. Saves texture layers: base blocks use about 63 instead of 222, leaving room for mods (C2, asked by Sami).
- Texture layers: the game reads the graphics card's real layer limit (256 or more, up to 496) instead of always assuming 256, so mods get more room on phones that allow it (C2, asked by Sami).
- Every tree type has its own log and leaf blocks with real-life colours: oak, birch (white bark), spruce, acacia, jungle (C3, asked by Sami).
- Savanna has its own tree: a slim leaning acacia under a wide flat umbrella, near and far (C3, asked by Sami).
- More bug-hunt fixes: held stick/buttons and the break crack are released when the console or a menu opens; HUD pieces saved off-screen come back on screen; a damaged save time no longer breaks the sky; settings are written when the app is closed or put away (C2).
- Bug fixes from the bug hunt: commands no longer crash on non-English letters or freeze on huge /fill, /clone, /tp; a block placed on you lifts you out; a typo keeps its text; mods are capped at 32 MB and at the texture layer limit and cannot write unknown block ids; cliff faces at chunk edges are no longer shaded as deep underground (C2, bug hunt).
- Two new biomes in the hot south: savanna (golden grass, a few lone trees) and jungle (deep green, dense trees with many giants) (C3, asked by Sami).
- Climate by latitude: cold north, hot south, mild around the start; wetter coasts and drier inland; hot mountains no longer have pines (C3, asked by Sami).
- Rivers run all the way to the sea across a whole continent (longer limit, and they find a way out of big basins); islands are lower (C3, asked by Sami).
- World map: continents about 6,000 blocks across with plenty of ocean and islands; land rises gently inland and mountain ranges stand inland. Old worlds change too (C3, asked by Sami).
- Far grass colour fades over biome edges instead of a hard step (C3, asked by Sami).
- Avatar pieces from real 3D models: mods ship `.glb` files (hair, clothes, anything) in `outfits/`, one piece per slot, with size limits; the default character is now a plain empty body, and pieces can be recoloured (`/paint`, `/wear <slot> <piece> <colour>`), plus `/skin` and `/eyes` (C1, asked by Sami).
- 3D hair and clothes: long hair, a cape and a straw hat made of little blocks that swing in the wind, `/wear` to change them, and mods can add pieces in `outfits/` (C1, asked by Sami).
- Player character: a blocky hooded wanderer with a flapping scarf and backpack, walk/jump/crouch animation, first-person arm and a View button for third person (C1, asked by Sami).
- Grass is one block whose colour follows the biome (plains, forest, pines) and fades smoothly over biome edges, near and far (C3, asked by Sami).
- Valley mist drifts in patches over low land at dawn and dusk, and soft light rays fan out from a low sun (C3, asked by Sami).
- Golden hour: the low sun lights land warmer and stronger, shade turns cool violet, and far land toward the sun glows through the haze (C3, asked by Sami).
- Water surface has gentle moving ripples, a sky reflection that grows toward the horizon, and a sun glint (C3, asked by Sami).
- Breaking takes time outside Creative: hold Break and cracks grow over the block in ten stages until it breaks; time depends on the block (C1, asked by Sami).
- Waterfalls fall in tiers with moving white water, and the stone pillars beside them are gone (C3, asked by Sami).
- Command line suggestions: tappable buttons for command names, block names, times and biomes while typing (C2, asked by Sami).
- Command system: a "/" button (or the / key) opens a command line; /help /pos /tp /kill /time /setblock /fill /clone /seed /say /fly /speed /locate (C2, asked by Sami).
- Rivers run downhill from the mountains to the sea, with waterfalls and pools; worlds on the new land change to match (C3, asked by Sami).
- Horizon: far land starts with real-size 1-block cells and fades into thick fog (Voxy-like); settings now 18/36/72/144/288 chunks, default 36; flat far ground is merged into long quads; new horizon tiles wait until every real chunk in view is loaded and drawn (C1, asked by Sami).
- Grass, dirt and stone textures calmer: lower contrast and fewer specks (C2).
- Distant mountains show their shape, and the see-through slits in them are gone (C3, asked by Sami).
- Grassy hillsides are green: turf runs down one-block steps (C3, asked by Sami).
- New worlds use new land: taller world (384), snowy peaks, river valleys, pine forests, desert, gradual biome blends, new small trees. Old worlds keep their land (C3, asked by Sami).
- Horizon wears the real block textures (grass, stone, sand, snow, leaves, trunks, built blocks), so far land looks like the near blocks, only bigger (C1, asked by Sami).
- Horizon shows what you built or dug in chunks that are not loaded (towers, houses, pits, chopped trees), and far trees no longer stand on changed ground (C1).
- Screenshot variables `YW_PLAY`, `YW_TIME`, `YW_CAM` and a first set of horizon "before" screenshots for review (C1).
- Performance: chunks are stored compressed, using much less memory (C3).
- Performance: chunks build on more cores, water redraws off the main thread, meshes are no longer kept twice in memory, optimized release build (C3).
- Trunk and leaf textures back to the original look (C2, asked by Sami).
- Tree textures: warmer, lighter bark with ridges and grooves; leaves in clumps with fewer dark gaps (C2).
- Repo cleanup 2: removed docs/visual-direction.md and the last review mentions (C2, asked by Sami).
- Repo cleanup: removed the ChatGPT review role and the extra standards, testing, performance and decision documents; kept the worker rules, claims and design docs (C2).
- Block textures repainted in a classic pixel look, and every block shows one of 8 variants (4 paintings, turned or mirrored) chosen from its position, so ground no longer repeats; +26% terrain vertices (C2).
- Undid the stone/wood/leaf/sand/dirt-clod texture pass (PR #14) because it was not the look Sami wants; the new dirt colour and grass fringe stay (C2).
- Documentation: established multi-worker task coordination, independent review workflow, visual direction, quality standards, Android performance measurement and testing guidance.

- Textures: dirt is a lighter, warmer brown with softer grain; grass blocks show soil with a ragged green fringe on the sides and soil underneath (C2).
- Fixed the button editor: -, +, Reset and Done did nothing because the on-screen controls layer blocked taps (C2).
- Worlds screen: Play opens a list of worlds; New world and Edit forms with World, Mods and Game tabs; rename, duplicate, delete; mods can be turned off per world; old save moved in as "My world" (C1).
- Soft warm light in caves: a glow around the player that fades in underground (C2).
- Repo reorganised: short README, one page per topic in `docs/`, `CLAUDE.md` for workers, `tasks/` for claims, tests in CI (C2).

## 0.16.0

- Horizon detail fades gradually: 11 rings with 2 to 64 block cells (C2).

## 0.15.0

- View distance can be set by hand up to 32 chunks; Auto stays at 8 (C2).

## 0.14.0 and 0.12.0

- Horizon: far voxel terrain and trees built from the generator, with a Horizon setting (C2).
- Screen-space AO groundwork (switched off); leaf wind time shared with the depth pass.

## 0.13.0

- Mod packages: folders with manifest, textures, assets, load order, conflicts, safe mode (C1).

## 0.11.0

- Settings screen with Video and Controls tabs, button editor, `Theme` (C2).
- Main menu over a live flyover; pollen by day and fireflies by night.

## 0.10.0

- Main menu (Play, Settings, Quit) with wind in the leaves (C2).

## 0.9.0 and 0.8.0

- Sun shadows with quality levels, empty hotbar; sky dome with sun, moon, stars, clouds and haze.

## 0.7.0

- Saving, day and night, flowing water, wider mod API, Rust mod template (C2).

## 0.6.0 and earlier

- Richer mountains, 16x16 textures, infinite seeded world with biomes, caves, water and trees, touch controls, Wasmtime test mod and Android build.
