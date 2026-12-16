# Breaking blocks

Outside Creative, breaking takes time: hold Break on a block and cracks grow over it in ten stages, from the middle out to the corners (the last stage touches all four), and the block breaks when they get there. Letting go or looking at another block starts over. Creative breaks at once, as before.

- Time per block: `breaking::seconds(name)` (leaves 0.25 s, snow 0.3, sand 0.45, dirt 0.55, grass 0.65, wood 1.2, stone 2.0, unknown blocks 1.0). Mods cannot set their own yet: that needs a mod API change, which Sami decides.
- Crack art is original and drawn in code (`breaking::crack_pixels`), a 16x16 image per stage, shown on a slightly bigger cube around the targeted block (`CrackMark`, a plain unlit alpha material).
- `GameMode` (resource, set from the world's mode when it loads) says whether breaking is instant. Survival and Hardcore are treated the same here.
- Hold logic is in `player::edit_blocks`; mods still get `on_break` and can cancel.
- Survival collects the broken block into the inventory (see `inventory.md`).
- Not done: breaking sound, dropped items lying in the world, tools that speed things up.
