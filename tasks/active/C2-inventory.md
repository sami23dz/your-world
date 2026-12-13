# C2-inventory

- **Owner:** C2 (session started 2026-12-13)
- **Goal:** First step of the survival loop (Sami's order: items, then health/hunger/death, then crafting). Slice 1: items you can hold. Survival: breaking a block puts it in your inventory, placing uses it up. Creative: infinite, with a block picker. A real hotbar (icons, counts) and an inventory screen (9 hotbar + 27 backpack slots, tap one slot then another to move or swap). Saved per world.
- **Areas / files I will touch:** new `src/inventory.rs` (data, save file `inventory.txt` in the world folder, tests, inventory screen); `src/controls.rs` (hotbar draw and a bag button; `HOTBAR` constant goes away); `src/player.rs` only inside `edit_blocks` (give on break, use on place); `src/lib.rs` (register); `src/menu.rs` only if the screen needs a pause condition; docs `docs/systems/inventory.md`, `docs/game-design.md` (Sami's decisions), `CHANGELOG.md`.
- **Dependencies / overlap checked:** C1-info-screen touches `player.rs` (`show_status`, `Status`) and `settings.rs`: I stay out of those functions. C3-chat rewrites `console.rs`: I do not touch it. C1-hair, C3-optimization: none. If C1 or C3 also needs `controls.rs` build_hud, tell Sami.
- **Branch:** `claude/inventory`

## Sami's decisions (2026-12-13)
- Build order: items first, then health, then crafting.
- Breaking: hold to break, tools matter (timed breaking already exists in `breaking.rs`; tools come with items later).
- Crafting: both a recipe list and a crafting grid (later step).
- Hunger: the bar can exist but food waits for creatures ("hunger off for now").

## Status

- In progress: reading code, writing the inventory data first.

## Next steps (so anyone can continue)

- Slice 2: tools and item kinds beyond blocks, dropped item entities in the world.
- Then health, damage, death and respawn (roadmap step 4), then crafting.
