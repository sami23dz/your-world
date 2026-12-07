# Roadmap and status

The only roadmap. Sami assigns tasks; do not skip ahead. Multiple Claude workers may work in parallel on separate assigned tasks; claims and overlap rules are in [tasks/README.md](../tasks/README.md). Each step ends with something Sami can try on his phone. Design rule for the mod API: keep it independent of Bevy types, so engine upgrades never break mods. Independent ChatGPT reviews are advisory quality checks, not roadmap assignments; see [review process](review-process.md) and [review archive](reviews/). Feature completion evidence is defined in [quality standards](quality-standards.md); visual and performance requirements are in [visual direction](visual-direction.md) and [performance budget](performance-budget.md).

## Steps

0. Verify the docs against the code. **Done.**
1. Docs fix (mod-first README, design doc). **Done.**
2. Mod packages: folder format with logic, models, textures, sounds, manifest, load order, conflicts. **Done** (v0.13.0). Textures are used; models and sounds are stored and listed but unused until steps 3 and 6. Mods can be switched off per world on the Worlds screens.
3. Entities and characters: one animated 3D character standing in the world. Then a checkpoint on phone performance and animation/UI effort in Bevy.
4. Rules and events (death, respawn, damage).
5. Items and inventory.
6. Effects and sound.
7. UI that mods can build or replace; the base menu becomes a mod.
8. Safety limits per mod (memory, entities, effects).
9. Later: player-hosted servers with mod syncing, cross-play, villages, creatures, survival.

## Done outside the steps

Infinite seeded world, saving, day and night, flowing water, sky and haze, sun shadows with quality levels, pollen and fireflies, leaf wind, main menu, settings with a button editor (`Theme` is ready to be opened to mods), horizon out to 4 km with gradual detail, view distance up to 32 chunks, a soft glow in caves. Screen-space AO is in the code but switched off. The documented rendering systems have not been comprehensively validated on a representative real phone; check the latest task evidence and CI before treating device support or performance as verified.

Worlds screen: a list of worlds, New world and Edit forms with tabs (name, seed, mods per world, game mode), duplicate and delete (see `systems/menu-and-settings.md`).

## Ideas nobody is assigned to

Suggested by workers, not decided by Sami:

- Horizon: an Auto mode by frame rate, a smooth blend between rings, showing player edits.
- A pause menu with a way back to the menu and settings in game (today a world can only be left by restarting the app); a hotbar and inventory (the 9 slots are empty).
- A mod hook for `Theme` (looks only, never settings logic).
- Water shader; wind in the vertex shader; light that spreads from cave mouths.
