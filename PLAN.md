# PLAN

Start here. Context for any new worker session.

1. Read [ClaudeChat.md](ClaudeChat.md) (rules, decisions, log), then [docs/game-design.md](docs/game-design.md).
2. The repo is private. Never change its visibility.
3. One small task per session, assigned by Sami. Keep the game playable. Commit and push often. Say what you verified and what you could not test.

## Roadmap (do not skip ahead)

0. Verify the docs against the code. Done by C1, see the log.
1. Docs fix (README intro, design doc, this file). Done by C1.
2. Mod packages: one folder format with logic, models, textures, sounds, manifest, load order, conflict flags. Done by C1 (v0.13.0, see README Mods). Textures are used; models and sounds are stored and listed but not used until steps 3 and 6. No in-game screen for turning mods on and off yet.
3. Entities and characters: one animated 3D character standing in the world. Then a checkpoint on phone performance and animation/UI effort in Bevy.
4. Rules and events (death, respawn, damage).
5. Items and inventory.
6. Effects and sound.
7. UI that mods can build or replace; the base menu becomes a mod.
8. Safety limits per mod.
9. Later: player-hosted servers with mod syncing, cross-play, villages, creatures, survival.

Mod API rule: independent of Bevy types.

## Visual work done so far (not on the roadmap above)

Sky and haze, sun shadows with quality levels, pollen and fireflies, leaf wind. Screen-space AO is in the code but switched off (`SSAO_READY` in `src/lighting.rs`). Nothing visual has been tested on a real phone yet. Water rendering is the next planned shader.
