# Character: the hooded wanderer

Blocky body (hood, scarf, backpack) in `src/character.rs`. Own 64x64 skin painted in code, no outside art.

- Parts: head, hood, neck scarf, body, two arms, two legs, backpack, two-piece scarf tail. Joints are pivot entities; `pose(Motion)` is a pure function (walk, breathing, crouch, jump, fly, arm swing, scarf flap) and is unit-tested.
- Body follows the player's feet; it turns toward the walking direction (max 1.2 rad from where you look).
- First person: a `ViewArm` child of the camera. Swings on Break/Place.
- Third person: `View` button (key V, 6th HUD piece). Camera steps back up to 3.6 blocks, stops at solid blocks. `YW_THIRD=1|front` starts in it (for screenshots).
- Material is lit plus a 0.55 emissive copy of the skin so it stays readable in dim light.
- Camera offset is applied after `edit_blocks`; `move_player` resets it each frame, so targeting is unaffected.
