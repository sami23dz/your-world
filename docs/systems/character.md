# Character: the hooded wanderer

Blocky body (hood, scarf, backpack) in `src/character.rs`. Own 64x64 skin painted in code, no outside art.

- Parts: head, hood, neck scarf, body, two arms, two legs, backpack, two-piece scarf tail. Joints are pivot entities; `pose(Motion)` is a pure function (walk, breathing, crouch, jump, fly, arm swing, scarf flap) and is unit-tested.
- Body follows the player's feet; it turns toward the walking direction (max 1.2 rad from where you look).
- First person: a `ViewArm` child of the camera. Swings on Break/Place.
- Third person: `View` button (key V, 6th HUD piece). Camera steps back up to 3.6 blocks, stops at solid blocks. `YW_THIRD=1|front` starts in it (for screenshots).
- Material is lit plus a 0.55 emissive copy of the skin so it stays readable in dim light.
- Camera offset is applied after `edit_blocks`; `move_player` resets it each frame, so targeting is unaffected.

## Outfits (3D clothes and hair)

`src/outfit.rs`. Slots: hair, hat, top, legs, shoes, back, one piece each. A piece is up to 16 little boxes with its own texture (up to 64x64, nearest sampling), fixed to one body part (head, body, arms, legs) and optionally swinging from a hinge. The swing uses the same wind value as the scarf (`Sway`), so pieces blow back when you run and lift when you fall.

- Built in: Long hair (hair), Short cape (back), Straw hat (hat). Painted in code.
- `/wear` lists what you wear and can wear; `/wear hat straw_hat`, `/wear hat none`. `YW_OUTFIT=hair=long_hair,hat=straw_hat` sets the start outfit (default: long hair and cape).
- Mods add pieces in `outfits/<id>.toml` + `<id>.png`; format at the top of `src/outfit.rs` and in `docs/mods.md`. A mod piece with the same id and slot replaces the built-in one.
- Not done yet: a customise screen, colours, saving the outfit, top/legs/shoes pieces (the slots exist), pieces that hide the body underneath, outfit pieces in first person, sync to other players.
- Tests cover parsing, errors, the built-in textures fitting, `/wear`, and loading a mod folder. The swing was only checked in stills.
