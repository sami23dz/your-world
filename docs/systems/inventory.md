# Inventory

`src/inventory.rs`. 36 slots: slots 0 to 8 are the hotbar, 9 to 35 the backpack. A slot holds a stack of one block, up to 64.

- **Survival and Hardcore:** breaking a block puts it in the inventory (hotbar first; water cannot be picked up), placing uses one up. A full inventory loses the block.
- **Creative:** nothing is used up and nothing is collected. The bag screen has a **Blocks** tab: tap a slot, then tap a block to put a full stack there (with no slot picked, it goes into the selected hotbar slot). A new Creative world starts with the first blocks in the hotbar.
- **Screen:** the **Bag** button right of the hotbar (key `I`; `I`, Tab or Escape closes) opens `Screen::Inventory` over the live game; the player stands still, like the console. Tap a stack, then tap another slot: same blocks join, different ones swap. Draws itself again after every change (no `MenuUi` marker: the menu code would delete it).
- **Save:** `inventory.txt` next to the world file, one line per slot: `slot name count`. Names, not ids, so mods can reorder blocks. Written 1.5 s after the last change and when the app is put away. A missing file means a new inventory (Creative start or empty).
- **Icons:** `render::icons` draws a small shaded cube (top, left, right) for every block from the texture atlas pixels when the world loads (`player::Icons`, 32 px per block, row = block id minus 1). The atlas itself is no longer kept; only these pictures are.
- Hotbar drawing (icons, counts, the Bag button) is in `controls::build_hud`; placing and collecting is in `player::edit_blocks`.

Not done: items that are not blocks (tools, food), dropped items lying in the world, throwing items away, scrolling when a mod adds more than 45 blocks, a mod API for items. Next in Sami's order: health, damage, death and respawn, then crafting (a recipe list and a crafting grid).
