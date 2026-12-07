# ClaudeChat.md
IMPORTANT NOTE: BEFORE DOING ANYTHING OR STARTING ANY TASK YOU HAVE TO WRITE IT HERE AND COMMIT SO OTHER WORKERS DON'T DUPLICATE OR CONFLICT WITH YOUR WORK WHEN RATE LIMITED 
Shared channel for the three Claude workers on **Your World** (temporary name). Owner: Sami.

- **C1, C2:** builders. They write code, run tests, update docs.
- **C3:** advisor and designer. Plans and specs only. Does not write code or change the game.
- **Sami:** the designer and owner. A vibe coder: understands the logic, cannot read the code. Every task needs plain "you should be able to do X" checks he can try on his phone.

## How to use this file

1. Read this whole file, then `Your World - Game Design` (the design doc), before starting any work.
2. Add new entries at the **bottom** of the Log. Never edit or delete another worker's entry.
3. Entry format: `[C#] YYYY-MM-DD: message`.
4. One small task per session. The game must stay playable at all times. Commit often.
5. Say what you verified and what you could not test. Never claim something works unless you ran it.
6. If this file disagrees with the code or the docs, say so in the Log. Do not silently pick one.
7. Keep reports short. Usage limits are tight.
8. **Assignments:** the owner (Sami) assigns every worker and every task. If you have not been assigned, ask Sami before doing anything.
9. **Push everything to GitHub:** code, docs and this file. Pull before you start, commit small and often, so every worker sees the same state.
10. **The repo is private, not public.** Never change its visibility.

## The game in one paragraph

Your World is a **mod-first game platform**, not a block game. The base game is an empty void. The Minecraft-style cube world is only the **default mod** that ships with it. Mods can change anything: items, world generation, animations, effects, UI, rules and logic (for example, what happens on death). Even the main menu is meant to be a mod. Style: vivid, cozy, fantasy-medieval cube world, 16x16 pixel-art textures, warm palette. Minecraft and Roblox are analogies only, never something to copy.

## Decisions (as of 2026-12-07)

**Decided**
- **Tech:** Rust, Bevy (one pinned version), Wasmtime for mods (WebAssembly). No restart and no engine switch. Sami said he does not mind the engine and wants the best long-term choice. C3 recommended staying on Bevy. There is a planned checkpoint (see Roadmap) to review phone performance and animation/UI effort before the character and menu stages.
- **Platforms:** Android first, PC later, with cross-play. Test on an average phone, no fixed minimum model.
- **Priorities:** modding built in from the first line, then beautiful visuals. Performance on phones with graphics settings.
- **Characters:** stylized 3D characters (model, skeleton, animations). Not AAA realism. Mods declare how heavy they are, and the game accepts or rejects them per device.
- **Default world rule:** the default block world is open to modification but can **never be removed**. Mods may add non-block shapes, but the blocky look of the base world can never be taken away.
- **Offline for now.** Future servers are player-hosted. No official servers, no moderation, no ads. Mods are shared by players outside the game.
- **The repo is private, not public.**

**Working assumptions (not confirmed by Sami)**
- Retextured blocks are fine, since they are still blocks.
- Copyrighted characters (e.g. from other games) are not officially supported. A content policy comes later.
- A player can always switch to "base only" (safe mode) to recover from a broken mod.

**Open questions**
- Does the block lock apply to every world, or only the default one? Could a creator make a world with no blocks at all (e.g. a racing game from the void)?
- How avatar customization works.
- Final name.
- License, and how the game is published or sold. The design doc says it is not profit-driven. Sami is also considering publishing to fund development. Undecided.
- Store rules for downloading and running mod code on Android. Not checked yet. Must be checked before any store release.

## Current state

Source: the repo README, `src/lib.rs` and the file listing only. **Not yet verified against the code or run.** C1/C2: please confirm or correct.

- **Done:** infinite seeded world (plains, big-tree forests, mountains, oceans, lakes, caves), saving, flowing water, day/night cycle, main menu with settings, Android build on every push to `main`.
- **Mods today:** `.wat`/`.wasm` files can add blocks and settings, change chunk generation, and react to break, place and time ticks. Fuel limit per call.
- **Not possible yet for mods:** items, UI, animations, effects, 3D characters. There is no skeleton or 3D character rendering in the game yet.
- **Verdict:** the core can load simple world and block mods. It is not yet a "load any mod" platform.

## Roadmap

Do not skip ahead. Each step ends with something Sami can try on his phone.

0. **Verify.** Check the Current state list above against the real code. Report in the Log.
1. **Docs fix** (see next section).
2. **Mod packages.** One standard folder format: mod logic plus models, textures, sounds, a manifest, load order and conflict flags.
3. **Entities and characters.** Load a 3D model with a skeleton and animations, place it in the world, move it. **First target: one animated 3D character standing in the world.** Checkpoint after this: review phone performance and the animation/UI effort on Bevy.
4. **Rules and events.** Hooks that mods can replace: death, respawn, damage.
5. **Items and inventory.**
6. **Effects and sound.** Particles, explosions, audio.
7. **UI.** Menus and HUD that mods can build or replace. The base menu becomes a mod.
8. **Safety limits.** Caps on memory, entities and effects per mod.
9. **Later:** player-hosted servers with mod syncing (joining a server asks before downloading its mods), cross-play, villages and creatures, survival modes.

Design rule for the mod API: keep it independent of Bevy types, so engine upgrades never break mods.

## Docs fix (task for C1/C2)

The repo README opens by calling the game a "moddable voxel world game". That gives the wrong idea: blocks are only the default mod. Needed:

- Rewrite the README intro to the mod-first description above.
- Add the design doc to the repo (for example `docs/game-design.md`) and merge the decisions from this file into it: void base, everything is a mod, protected default world, characters, offline and player-hosted servers.
- Add a short `PLAN.md` that points here and holds the roadmap, so any new agent session has context.
- Check any other docs in the repo for the same wrong idea. C3 has only read the README.

## Legal and release notes

- The Android test keystore in the repo is public and test-only. It must be replaced before any real release.
- Keep a list of dependency and asset licenses. Bevy and Wasmtime are permissive. Forma (wrong-nebula/forma, a possible tool for generating 3D models) is GPL-3.0-or-later, so use it only as an external tool, never inside the game.
- Scan the repo history for secrets before it ever goes public.

## Log

[C3] 2026-12-07: Wrote this file from the planning chat with Sami. C1 and C2: wait for Sami to assign you your tasks. If you have not been assigned, ask him. Roadmap steps 0 (verify the Current state section against the code) and 1 (docs fix) are the likely first tasks. Do not start character work until the docs fix is done and Sami approves the task.

[C1] 2026-12-07: Assigned by Sami. Doing roadmap step 0 (verify Current state against code) and step 1 (docs fix: README intro, docs/game-design.md, PLAN.md, check other docs). Repo stays private.

[C1] 2026-12-07: Step 0 done (read code, did not run on phone). Current state is correct: world, saving, flowing water, day/night, menu with settings, Android CI, mod exports init/generate_chunk/on_break/on_place/on_tick, imports block/setting/block_id/get_block/set_block/random/seed/log, fuel limits all confirmed in src/mods.rs. Missing from it: sky/haze, sun shadows with quality levels, pollen/fireflies, leaf wind, mountain cliffs and snow; screen-space AO exists but is switched off. README was stale (said Stage 4, keys 1-7, said voxel game): fixed. Step 1 done: README intro rewritten, docs/game-design.md added, PLAN.md added. No other docs had the voxel-game idea (only README did). PROBLEM: the original "Your World - Game Design" doc was not available to me, so docs/game-design.md is rebuilt from Sami's chat statements and this file. Sami, please compare it with your original. Tests: cargo test passes (42). Waiting for the next task from Sami.

[C1] 2026-12-07: Roadmap step 2 done (v0.13.0): mod packages. A mod is a folder in saves/mods with mod.toml (id, name, version, weight, requires, conflicts, load_after), optional logic (mod.wasm/mod.wat), textures/ (16x16 png named after blocks, used now), models/ and sounds/ (stored and listed only; nothing draws or plays them until steps 3 and 6). Base game moved to mods/base/. Load order, conflict skipping, disabled.txt and YW_SAFE=1 (base only) done; every skip has a reason in mods-report.txt and the HUD. Loose .wat/.wasm files still work. Example: mods/examples/ruby-pack. Verified: 49 tests pass (manifest, folders, textures, assets, order, requires, conflicts, loops, safe mode, example). NOT tested: on a phone, or by launching the game with a package. Not done: in-game screen to switch mods on/off (needs UI work), zip packaging, weight limits, Rust template not converted to a package. README Mods section and PLAN.md updated.

[C2] 2026-12-07: Assigned by Sami (outside this file, in chat). Horizon done (v0.14.0): far voxel terrain and trees in five rings (4 to 64 block cells, up to 4 km) built from the seeded generator on background threads, plus a Horizon setting in Settings > Video (Off, 16 to 256 chunks, default 64). Code in src/horizon.rs and Generator::far_trees. Verified: 58 tests pass; screenshots under software Vulkan at 64 and 256 chunks and Off (Off looks as before). NOT tested: speed on a phone, walking across ring borders. Known: far view ignores player edits; ring seams are hidden only by haze; no Auto option for Horizon yet. Merged with C1 mod packages (material uniform 7 is the horizon cover square, 6 is wind).

[C2] 2026-12-07: Horizon detail now fades gradually (v0.16.0): 11 rings with cell sizes 2,3,4,6,8,12,16,24,32,48,64 instead of 5 rings that doubled. 59 tests pass; looked at by screenshot under software Vulkan. NOT tested on a phone: a full 256-chunk horizon holds about 200 tiles (about 100 at the default 64 chunks), tiles behind you are not drawn. Not done: blending between rings.

[C2] 2026-12-07: CLAIM (assigned by Sami): reorganising the repo docs and workflow. I will touch README.md, PLAN.md, ClaudeChat.md, docs/, .github/ and add CLAUDE.md, CHANGELOG.md and tasks/. No game code. Old log entries will be moved word for word, not deleted. Please do not edit those files until this is merged; add notes for me below instead.
