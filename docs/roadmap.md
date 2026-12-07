# Roadmap and status

The only roadmap. Sami assigns tasks; do not skip ahead. Each step ends with something Sami can try on his phone. Design rule for the mod API: keep it independent of Bevy types, so engine upgrades never break mods.

## Steps

0. Verify the docs against the code. **Done.**
1. Docs fix (mod-first README, design doc). **Done.**
2. Mod packages: folder format with logic, models, textures, sounds, manifest, load order, conflicts. **Done** (v0.13.0). Textures are used; models and sounds are stored and listed but unused until steps 3 and 6. No in-game screen for switching mods on and off yet.
3. Entities and characters: one animated 3D character standing in the world. Then a checkpoint on phone performance and animation/UI effort in Bevy.
4. Rules and events (death, respawn, damage).
5. Items and inventory.
6. Effects and sound.
7. UI that mods can build or replace; the base menu becomes a mod.
8. Safety limits per mod (memory, entities, effects).
9. Later: player-hosted servers with mod syncing, cross-play, villages, creatures, survival.

## Done outside the steps

Infinite seeded world, saving, day and night, flowing water, sky and haze, sun shadows with quality levels, pollen and fireflies, leaf wind, main menu, settings with a button editor (`Theme` is ready to be opened to mods), horizon out to 4 km with gradual detail, view distance up to 32 chunks, a soft glow in caves. Screen-space AO is in the code but switched off. Nothing visual has been tested on a real phone yet.

## Ideas nobody is assigned to

Suggested by workers, not decided by Sami:

- Horizon: an Auto mode by frame rate, a smooth blend between rings, showing player edits.
- A pause menu with settings in game; a hotbar and inventory (the 9 slots are empty).
- A mod hook for `Theme` (looks only, never settings logic).
- Water shader; wind in the vertex shader; light that spreads from cave mouths.
- An in-game screen to switch mods on and off.
