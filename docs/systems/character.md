# Character and avatar pieces

`src/character.rs` is the bare body: Minecraft-like blocky proportions (head 9, body 8x12x4, arms 4x12x4, legs 4x11x4 pixels, 32 tall = 1.8 blocks), skin, a simple face, a plain undershirt and shorts. It is the default: nothing else is worn at start. Everything else is an avatar piece (`src/outfit.rs`, `src/avatar.rs`). Sami's own avatars are real voxel/3D models, not Minecraft skins; the blocky body is only the starting point.

## Body

- Own 64x64 texture painted in code (`skin_pixels(Looks)`); skin tone and eye colour (`/skin`, `/eyes`) redraw it.
- Joints are pivot entities; `pose(Motion)` is a pure function (walk, breathing, crouch, jump, fly, arm swing, wind) and is unit-tested.
- The body follows the player's feet and turns toward the walking direction (max 1.2 rad from where you look).
- First person: a `ViewArm` child of the camera; it also wears the right-arm parts of pieces. Swings on Break/Place.
- Third person: `View` button (key V). Camera steps back up to 3.6 blocks and stops at solid blocks. `YW_THIRD=1|front` starts in it (for screenshots).
- Materials are lit plus a small emissive glow so they stay readable in dim light.

## Avatar pieces

A piece has one slot (hair, hat, top, legs, shoes, back, neck; one piece each) and one or more parts. Each part follows one body part (head, body, arms, legs) and can swing from a hinge in the wind (`Sway`). Parts are either:

- **3D models** (`.glb`, `src/avatar.rs`): real geometry from Blockbench, MagicaVoxel (via glTF) or any modelling tool. Nodes are named after the body part they move with (`head`, `arm_left`...), optionally `swing=0.4 hinge=x,y,z`. Vertex colours or one embedded PNG. Limits (2 MiB, 20 000 triangles, 256x256 texture, within 3 m of the body) keep avatars cheap and stop anyone blocking other players' view. Rules in the doc comment at the top of `src/avatar.rs` and in `docs/mods.md`. Example with its generator script: `mods/examples/sample-avatar`.
- **Boxes + a small png** (the simple format, `outfits/<id>.toml` + `.png`): a few boxes with an unfolded texture, good for quick mod pieces.

A piece's colour multiplies its texture or vertex colours, so any piece can be recoloured. Built in: only two box samples (Short cape, Straw hat) for testing; the real built-in hair and clothes come later.

Commands: `/wear` lists everything; `/wear <slot> <piece|none> [colour]`, `/paint <slot> <colour>`, `/skin <colour>`, `/eyes <colour>`. Colours are names (teal, red, blonde, pale, deep...) or `#rrggbb`. `YW_OUTFIT=hair=voxel_hair,back=cape` sets the start outfit.

## Online and the "show players' skins" setting (not built; needs multiplayer)

Sami's design: other players see your avatar, but custom avatars can be heavy, so a setting "show players' skins" turns it on. When it is off, other players are drawn as the plain default body. The limits above are what keeps a malicious or accidental huge avatar harmless; they must also be checked on the receiving side when avatars are sent over the network.

## Not done yet

Face styles, body build (taller, wider, thinner), tattoos and scars, a customise screen, saving the look between sessions, built-in hair and clothes, per-piece animation beyond swing, bending (skinned) meshes.
