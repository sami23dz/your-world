# Roadmap and status

The only roadmap. Sami assigns tasks; do not skip ahead. Multiple Claude workers may work in parallel on separate assigned tasks; claims and overlap rules are in [tasks/README.md](../tasks/README.md). Each step ends with something Sami can try on his phone. Design rule for the mod API: keep it independent of Bevy types, so engine upgrades never break mods.

## Steps

0. Verify the docs against the code. **Done.**
1. Docs fix (mod-first README, design doc). **Done.**
2. Mod packages: folder format with logic, models, textures, sounds, manifest, load order, conflicts. **Done** (v0.13.0). Textures are used; models and sounds are stored and listed but unused until steps 3 and 6. Mods can be switched off per world on the Worlds screens.
3. Entities and characters: one animated 3D character standing in the world (done: bare body, walk/jump/crouch animation, first and third person, avatar pieces from `.glb` files; see `docs/systems/character.md`). Then a checkpoint on phone performance and animation/UI effort in Bevy.
4. Rules and events (death, respawn, damage).
5. Items and inventory. **Started** (blocks as items, hotbar, backpack, saved; see `systems/inventory.md`). Next: tools and other items, dropped items, then health and death (step 4), then crafting.
6. Effects and sound.
7. UI that mods can build or replace; the base menu becomes a mod.
8. Safety limits per mod (memory, entities, effects).
9. Later: player-hosted servers with mod syncing, cross-play, villages, creatures, survival.

## Done outside the steps

Infinite seeded world, saving, day and night, flowing water, sky and haze, sun shadows with quality levels, pollen and fireflies, leaf wind, main menu, settings with a button editor (`Theme` is ready to be opened to mods), horizon out to 4 km with gradual detail, view distance up to 32 chunks, a soft glow in caves. Screen-space AO is in the code but switched off. The documented rendering systems have not been comprehensively validated on a representative real phone; check the latest task evidence and CI before treating device support or performance as verified.

Objects on the grid (Sami's new world rule, first slice done: shape kit, object store, renderer, `/object`; the tree was taken out and comes back later; see `systems/objects.md`). Next, in order: place and break objects by hand and save them, collision, draw by chunk with simple far versions, trees from world generation and the horizon, `.glb` objects from mods, grids inside cells.

Worlds screen: a list of worlds, New world and Edit forms with tabs (name, seed, mods per world, game mode), duplicate and delete (see `systems/menu-and-settings.md`).

## Known bugs

- **See-through mountain before a cave (reported by Sami).** Likely cause fixed on 2026-12-12 (the horizon was hidden over chunks not drawn yet, see `systems/horizon.md`), but it was never seen in a screenshot, so it is unconfirmed. If it still happens, ask Sami for the place and what he sees; a cave mouth just past the loaded chunks still looks solid (the far land has no caves).

## Ideas nobody is assigned to

Suggested by workers, not decided by Sami:

- Horizon: an Auto mode by frame rate, a smooth blend between rings, showing player edits.
- A pause menu with a way back to the menu and settings in game (today a world can only be left by restarting the app); 
- Commands, next parts (see `systems/commands.md`): mods adding commands and command files (`/run`), then effect commands (`/particle`, `/fog`, `/sky`, `/fov`).
- A mod hook for `Theme` (looks only, never settings logic).
- Water shader (surface done, shore foam left); wind in the vertex shader; light that spreads from cave mouths.
