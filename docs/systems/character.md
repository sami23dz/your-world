# Character and outfits

`src/character.rs` is the bare body: Minecraft-like blocky proportions (head 9, body 8x12x4, arms 4x12x4, legs 4x11x4 pixels, 32 tall), skin, a face, an undershirt and shorts. Everything else is an outfit piece (`src/outfit.rs`). Look reference from Sami: a dark hoodie, wide pants over boots, messy 3D hair with a bun.

## Body

- Own 64x64 skin painted in code (`skin_pixels(Looks)`): skin tone and eye colour come from `Looks` and the texture is redrawn when they change.
- Joints are pivot entities; `pose(Motion)` is a pure function (walk, breathing, crouch, jump, fly, arm swing, wind) and is unit-tested.
- Body follows the player's feet and turns toward the walking direction (max 1.2 rad from where you look).
- First person: a `ViewArm` child of the camera; it also wears the right sleeve and cuff pieces. Swings on Break/Place.
- Third person: `View` button (key V, 6th HUD piece). Camera steps back up to 3.6 blocks and stops at solid blocks. `YW_THIRD=1|front` starts in it (for screenshots).
- Materials are lit plus a 0.55 emissive copy of the texture so they stay readable in dim light.

## Outfits (3D clothes and hair)

A piece is boxes with their own texture (up to 64x64, nearest sampling), grouped in parts. Each part is fixed to one body part (head, body, arms, legs) and can swing from a hinge, so one piece can have a stiff cap, swinging locks and a bun, or a hoodie with a body and two sleeves. Swing uses the same wind value as before (`Sway`): pieces blow back when you run and lift when you fall. Transparent pixels are holes (the hoodie's neckline, the hood's face window).

- Slots, one piece each: hair, hat, top, legs, shoes, back, neck.
- Built in: Messy hair with a bun, Oversized hoodie, Wide pants, Boots (the default look), plus Hood, Scarf, Backpack (the old wanderer), Short cape, Straw hat.
- Colour: the png is multiplied by the piece's colour, so built-in textures are greys and any piece can be any colour.
- Commands: `/wear` lists everything; `/wear hat straw_hat [colour]`, `/wear hat none`, `/paint <slot> <colour>`, `/skin <colour>`, `/eyes <colour>`. Colours are names (teal, red, blonde, pale, deep...) or `#rrggbb`. `YW_OUTFIT=hair=messy_hair,top=hoodie` sets the start outfit.
- Mods add pieces in `outfits/<id>.toml` + `<id>.png`; format at the top of `src/outfit.rs` and in `docs/mods.md`. A mod piece with the same id and slot replaces the built-in one.
- Not done yet (Sami wants them): face styles, body build (taller, wider, thinner), tattoos and scars, a customise screen, saving the look between sessions, hair/clothes colour presets in a menu, pieces for other players (multiplayer).
- Tests: parsing, errors, multi-part pieces, built-in textures fit and do not overlap, colours, `/wear` and `/paint`, loading a mod folder. The swing and recolouring were only checked by tests and still images.
