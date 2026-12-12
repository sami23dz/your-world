# C1-objects

- **Owner:** C1 (session started 2026-12-11)
- **Goal:** the first step of Sami's new world rules: a grid cell can hold a free-shape object (not only a block), and a thin curved tree built from such shapes that Sami can place with a command and look at on his phone.
- **Areas / files I will touch:** new files only for the core: `src/shapes.rs` (shape kit: box, wedge, cylinder, sphere, cone, tapered curved tube), `src/objects.rs` (objects in cells, multi-cell footprint and rotation, the thin tree builder), `src/object_render.rs` (own meshes and material, StandardMaterial like outfits). Small edits: `src/lib.rs` (register one plugin, in its own `add_systems` call), `src/commands.rs` (`/object` command), docs (`docs/systems/objects.md`, `docs/architecture.md`, `docs/game-design.md`, `docs/roadmap.md`), `CHANGELOG.md`.
- **Not touching:** `src/render.rs`, `src/material.rs`, shaders, `src/horizon.rs` (C2's chunk shader work), `src/generate.rs` and saves (next steps).
- **Dependencies / overlap checked:** C3-optimization (C2, chunk vertex shader in render.rs/material.rs/shaders): no shared files. C1-hair is paused and only touches avatar files (branch `claude/hair`, not merged); it shares only `src/outfit.rs` style code, no overlap.
- **Branch:** `claude/objects`

## Sami's decisions (2026-12-11)

- World is a grid; a cell can hold anything (small block, circle, any shape); big objects like a bed take 2 cells; later grids inside grids.
- Not only blocks: curves, triangles, complex shapes. Trees get thinner with real branches.
- First version: objects on the grid, ground stays blocks. Shapes: built-in kit plus `.glb` for mods. Objects live in their own files. First proof: thin curved tree.

## Acceptance checks

- [ ] `/object tree` places a thin curved tree at the crosshair; it is visible and lit like the world
- [ ] `cargo test` passes (shape and footprint tests)
- [ ] Screenshots from the game
- [ ] Phone check: Sami (I cannot run a phone)

## Plan

1. Shape kit producing meshes (position, normal, uv, colour).
2. Object store: cell -> object, footprint (cells it covers), rotation; chunk-grouped.
3. Renderer for objects, separate from chunk meshes.
4. Curved thin tree builder (flared base, tapering trunk, branches, leaf clumps).
5. `/object` command, docs, PR.

## Status

- Started.

## Next steps (so anyone can continue)

- After this slice: place and break objects in play, save them, collision, then trees from world generation (replace block trees, horizon trees), `.glb` objects from mods, grids inside grids.
