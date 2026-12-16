# Your World - Game Design

Temporary name. Owner and designer: Sami (solo vibe coder, not profit-driven, in no hurry). All decisions are here; the roadmap is in [roadmap.md](roadmap.md).

> Note from C1: the original "Your World - Game Design" document was not available to me. This file is rebuilt from what Sami told us in chat plus the decisions of the old ClaudeChat.md (now in docs/history/). Sami: please compare it with your original and tell us what is missing or wrong.

## What it is

A **mod-first game platform**, not a block game. The base game is an empty void. The cube world is only the **default mod**. Mods can change anything: items, world generation, animations, effects, UI, rules and logic (for example what happens on death, or inheritable generational superpowers with clans). Even the main menu is meant to be a mod. Minecraft and Roblox are analogies only, never something to copy, and no Minecraft assets go in the repo or the APK.

Why: Sami wants a game where anything he or others imagine can be made, without ideas being turned down by other games.

## Decisions

- **Tech:** Rust (firm requirement), Bevy (one pinned version), Wasmtime for mods (WebAssembly). The mod API stays independent of Bevy types so engine upgrades never break mods.
- **Platforms:** Android first (test phone: Redmi Note 11 Pro 5G, any average phone counts), PC later, cross-play. Offline for now.
- **Priorities:** modding built in from the first line; visual quality and Android performance are balanced requirements, supported by scalable graphics settings. Do not assume either can be sacrificed without an explicit decision.
- **Style:** vivid, cozy fantasy-medieval cube world with a deliberate mix of pixel-art textures and procedural materials. Keep 16x16 as the current texture baseline; procedural detail must be controlled and art-directed rather than random noise. Warm, readable palette. Nature sounds only for now; music later.
- **Default world rule (Sami, 2026-12-11, replaces "the blocky look stays"):** the world is a grid, but a cell can hold anything that fits: a smaller block, a round shape, any object; big objects (a bed) cover several cells; later a cell can hold a smaller grid. Not only blocks: curves, triangles and complex shapes, so trees get thin, with real branches. Sami, 2026-12-12: the look stays blocky (square logs and cube leaves) but built from cubes smaller than a full block, not smooth shapes; the first tree was removed for now and comes back later. First version: objects stand on a ground that is still blocks; shapes come from a built-in kit plus `.glb` models for mods. The block ground can still be modified. First step built: `docs/systems/objects.md`. Open: does the ground itself become shapes later, and does the block lock (open question below) still apply.
- **Characters:** stylized 3D (model, skeleton, animations), not AAA realism. Mods declare how heavy they are; the game accepts or rejects them per device. Avatar customization is not designed yet. Player character (Sami, decided): the default is a plain empty blocky body (Minecraft-like proportions, first-person arm, third-person toggle). Everything else is a separate avatar piece: hair, hoodie, pants, boots, face and body parts can each be swapped alone. Avatars are real voxel/3D models, not Minecraft cube skins; the game ships some built-in hair and clothes (later), but players make their own and load them as mods. Other players see them online, but since that can be heavy a setting "show players' skins" turns it on; when off, others are the plain default body. Customisation wanted: skin tone, face (eyes, brows, mouth), body build, colours of every piece, possibly tattoos and scars. Built so far: loading `.glb` pieces with size limits, slots, colours, skin tone and eye colour. Not built: the setting and online sharing (need multiplayer), face styles, body build, tattoos, a customise screen, saving the look.
- **Servers:** player-hosted only. No official servers, moderation or ads. Joining a server asks before downloading its mods (auto-download is a setting). Friends can join over hotspot or online. Mods are shared by players outside the game.
- **Mod conflicts:** flexible load order; the game flags conflicting systems and lets the owner pick parts.
- **Safety:** a player can always switch to "base only" (safe mode) to recover from a broken mod. Fuel limits per call exist; memory, entity and effect caps come later.

## Working assumptions (not confirmed by Sami)

- Retextured blocks are fine, since they are still blocks.
- Copyrighted characters are not officially supported; a content policy comes later.
- A player can always switch to "base only" (safe mode) to recover from a broken mod.

## Default game

- Infinite seeded open world, fully buildable and destructible. Random spawn per seed, start with nothing.
- First and third person. Modes: survival (crafting, health, hunger), creative, hardcore. Floating blocks (no block physics) for now.
- Day is 10 minutes by default (a mod can change it). Planned: seasons, weather, 365-day years, no aging by default (mods can add aging and size changes).
- Death: respawn, keeping or losing items by setting (mods can change it).
- Survival loop (Sami, 2026-12-13): build order is items and inventory first, then health/damage/death, then crafting. Breaking is hold-to-break, tools make it faster. Crafting gets both a recipe list and a crafting grid. Hunger waits until there is food from creatures.
- Block changes persist; water flows; caves have a soft warm player-following glow. Cave-mouth light spread, torches and other local light sources remain future work.
- Biomes: plains, big-tree forests (trees from tiny to house-sized to tower-sized), mountains with cliffs, caves and snow, oceans, lakes. Desert (a huge golden desert), jungle and other real-world biomes. Biomes blend gradually into each other (Sami, 2026-12; replaces "clear biome borders").
- World direction (Sami, 2026-12): semi-realistic but fantasy, with real rules like real rivers, oceans and climates; cinematic views; a tall world. First the land and trees; living things later.
- World scale (Sami, 2026-12-10): continents about 6,000 blocks across with plenty of ocean and islands, cold north and hot south (climate step still to build), existing worlds change too. Many more biomes will be added later and replace places, for example an always-cold polar biome like Antarctica, so biome choice must stay easy to extend.
- Later: zombies, skeleton archers and fighters, maybe elves and mythical creatures; fantasy medieval villages of all sizes (some walled) with shops, a town hall, guards and residents who turn hostile if attacked; random structures.
- UI: carefully designed to match the vibe (circles, a square menu button top right), no generic controls. Mods can add, remove and redesign UI.

## Open questions

- Does the block lock apply to every world, or only the default one (could a creator make a blockless racing game)?
- Avatar customization.
- Final name.
- License and how the game is published or sold.
- Store rules for downloading and running mod code on Android (must be checked before any store release).

## Visual targets

Big grassy lands and hills, big trees, snowy mountains touching clouds, a huge golden desert, sky and fog that feel alive.

- **World generation direction (Sami, 2026-12-11).** Make the generation follow real-world rules as closely as possible instead of tuning numbers again and again; lands bigger than today, mountains less common; real beaches with a shallow shelf, some rocky or cliff coasts. Decided 2026-12-11: mountains only where tectonic plates collide (long rare ranges, about 5% of land, big lowlands between); continents about 12,000 blocks across; volcanoes later; no "spawn in sight of peaks" rule. Next steps: erosion, winds by latitude. Rain shadow (wind from the west) is built.
