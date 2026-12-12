# Objects (free shapes in grid cells)

Sami's new world rule (2026-12-11): the world is a grid, but a cell does not have to hold a block. It can hold any object that fits: a small block, a circle, a blocky thin tree. A big object (a bed) covers two cells. Later a cell can hold a smaller grid. The ground stays blocks for now; objects stand on it.

Built so far (first slice): the shape kit, the object store, a renderer and the `/object` command. No object ships yet: the blocky tree built in this slice was taken out at Sami's request (2026-12-12) and comes back later. Not built yet: placing and breaking objects by hand, saving them, collision, trees from world generation (the block trees are untouched), `.glb` objects from mods, grids inside cells.

## Files

| File | What it does |
| --- | --- |
| `src/shapes.rs` | The shape kit. `Geo` collects triangles (vertex colours, no texture). `add_box`, `add_wedge`, `add_cylinder`, `add_cone`, `add_blob` (uneven rounded lump for leaves and rocks), `add_tube` (tapered curve), `add_voxels` (small cubes on a fine grid, with texture coordinates), `place`, `bake_light`. No Bevy types except `Geo::mesh`. |
| `src/objects.rs` | `ObjectDef` (id, footprint in cells, build function), `Object` (def, origin cell, quarter turn, seed), `Objects` (the store: which object covers which cell, `place`, `remove_at`, `clear`, a `version` that changes with every edit), and the list of built-in objects (empty for now). |
| `src/object_render.rs` | One mesh per object, drawn when `Objects::version` changes. Unlit material with the light baked into the vertex colours, dimmed and cooled by the clock at night. Also `YW_OBJECTS` for screenshots. |

Nothing here touches the chunk meshes or the block shader (`render.rs`, `material.rs`).

## Rules

- Local space of an object: x and z in blocks from the middle of its origin cell, y above that cell's floor, facing +Z. A turn is a quarter turn about Y (+Z becomes +X). `objects::turned` gives the cell offsets and is tested to turn the same way as `Geo::place`.
- A footprint is width (x), height (y), depth (z) in cells before turning. Placing fails if any covered cell holds another object or a solid block.
- An object's footprint is its solid cells; parts of the shape may reach outside it (a tree's branches would).

## The tree (taken out, comes back later)

Two versions were built and merged (PRs 61 and 63): a smooth curved one, then Sami's blocky one made of quarter-block log cubes and half-block leaf cubes, with a straight trunk, straight branches and a painted texture (bark, log-end rings, leaves). All of it was removed; the git history has the code. What stays from it, because it is the grid design: `Geo::add_voxels` (small cubes on a fine grid, hidden faces left out, per-face texture coordinates from a strip of 16-pixel tiles), `Cube`, and the other shapes. Lessons for the next try: quarter-block leaves cost about 4 times the triangles of half-block ones (9,000 to 14,000 against about 3,000 to 4,500 per tree), too much for many trees on a phone; draw by chunk and simpler far versions must come before trees from world generation.

## Try it

Console (the `/` button): `/object` lists the objects (none yet); `/object <name> [seed]` stands one where you look; `/object remove` takes away the one you look at; `/object clear` removes all. Objects are not saved and are cleared when a world loads. For screenshots: `YW_OBJECTS='name@-649,866,3;name@-656,864,5'` stands objects at those x,z (seed after the second comma).

## Not tested

A real phone. Draw cost with many objects. The command is tested with a test object, since none ships.
