# Objects (free shapes in grid cells)

Sami's new world rule (2026-12-11): the world is a grid, but a cell does not have to hold a block. It can hold any object that fits: a small block, a circle, a blocky thin tree. A big object (a bed) covers two cells. Later a cell can hold a smaller grid. The ground stays blocks for now; objects stand on it.

Built so far (first slice): the shape kit, the object store, a renderer, one object (a blocky thin tree) and the `/object` command. Not built yet: breaking and placing objects by hand, saving them, collision, trees from world generation (the block trees are untouched), `.glb` objects from mods, wind on leaves, grids inside cells.

## Files

| File | What it does |
| --- | --- |
| `src/shapes.rs` | The shape kit. `Geo` collects triangles (vertex colours, no texture). `add_box`, `add_wedge`, `add_cylinder`, `add_cone`, `add_blob` (uneven rounded lump for leaves and rocks), `add_tube` (tapered curve), `add_voxels` (small cubes on a fine grid), `place`, `bake_light`. No Bevy types except `Geo::mesh`. |
| `src/objects.rs` | `ObjectDef` (id, footprint in cells, build function), `Object` (def, origin cell, quarter turn, seed), `Objects` (the store: which object covers which cell, `place`, `remove_at`, `clear`, a `version` that changes with every edit), the built-in objects and the tree builder. |
| `src/object_render.rs` | One mesh per object, drawn when `Objects::version` changes. Unlit material with the light baked into the vertex colours, dimmed and cooled by the clock at night. Also `YW_OBJECTS` for screenshots. |

Nothing here touches the chunk meshes or the block shader (`render.rs`, `material.rs`).

## Rules

- Local space of an object: x and z in blocks from the middle of its origin cell, y above that cell's floor, facing +Z. A turn is a quarter turn about Y (+Z becomes +X). `objects::turned` gives the cell offsets and is tested to turn the same way as `Geo::place`.
- A footprint is width (x), height (y), depth (z) in cells before turning. Placing fails if any covered cell holds another object or a solid block.
- The tree covers one cell; its branches and leaves reach out of it freely (they are not solid).

## The tree

Sami wants it blocky, not smooth: square logs and cubes of leaves, but smaller than Minecraft's full blocks, straight logs, and a texture. `objects::tree(seed)` is built from small cubes: logs are quarter-block cubes (`SMALL`), leaves half-block cubes (`LEAF`). 11 to 16 blocks tall. The trunk is perfectly straight (tested): 4 cubes wide at the foot (a root flare), 2 through most of it, 1 at the very top. 5 to 8 straight branches: each runs out of the trunk along one side (a different side each time), then turns straight up; lower ones are longer. A clump of leaf cubes with gaps sits on each branch tip, with a bigger crown on top. Built with `Geo::add_voxels` (small cubes on a fine grid, hidden faces left out), also the tool for later "grids inside grids".

Texture: `object_render::strip_pixels()` paints a 48x16 strip in code (bark with grain and cracks, the cut end of a log with square rings, leaves with flecks), 16 pixels per block. Cubes line up with the grid, so a cube shows the patch of the tile that belongs to where it stands, and a patch never crosses a tile edge. Vertex colours only tint (leaf tones, small bark shade changes) and carry the baked light. Pixels are nearest-neighbour, like the blocks.

Cost: about 3,000 to 4,500 triangles per tree (the test allows 6,000). Quarter-block leaves look finer but cost about 4 times more, too much for a phone, so `LEAF` is 2. A forest of hundreds would still be heavy: draw by chunk and simpler far versions must come before trees from world generation. The smooth first version is gone; its shapes (`add_tube`, `add_blob`) stay in the kit.

## Try it

Console (the `/` button): `/object` lists the objects; look at the ground and type `/object tree` (or `/object tree 7`, the number picks the shape); `/object remove` takes away the one you look at; `/object clear` removes all. Objects are not saved and are cleared when a world loads.

For screenshots: `YW_OBJECTS='tree@-649,866,3;tree@-656,864,5'` stands trees at those x,z (seed after the second comma).

## Not tested

A real phone. Draw cost with many objects.
