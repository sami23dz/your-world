# Architecture

Rust, Bevy (one pinned version), Wasmtime. Everything is in one crate; `src/lib.rs` wires the systems, `src/main.rs` only starts it. Read the `//!` comment at the top of a file for what it is for.

## Modules

| File | What it does |
| --- | --- |
| `world.rs` | Loaded chunks (stored as 16-block sections with a palette; use `get`/`set`), player edits, picking and collision. No rendering. |
| `generate.rs`, `generate/land.rs`, `noise.rs` | Seed and recipe to terrain, water, caves and trees. Deterministic. `far_trees` gives trees as boxes for the horizon. See `systems/world-generation.md`. |
| `stream.rs` | Generates and meshes chunks around the player on background threads; view distance, fog and quality (Auto). |
| `render.rs`, `material.rs`, `blocks.wesl` | Chunk meshes, the block material and its shader (texture array, baked shading, haze, wind, horizon cut). |
| `horizon.rs` | Far terrain and trees as blocks, in rings. See `systems/horizon.md`. |
| `sky.rs`, `sky.wesl`, `clock.rs` | Sky dome and time of day. |
| `lighting.rs`, `prepass.wesl` | Sun light, shadow quality, screen-space AO (switched off, `SSAO_READY`). |
| `particles.rs`, `particles.wesl` | Pollen and fireflies. |
| `water.rs` | Flowing water. |
| `commands.rs`, `console.rs` | Typed commands (`/tp`, `/time`, `/fill`, ...) and the command line. See `systems/commands.md`. |
| `cave_light.rs` | Soft glow around the player underground. See `systems/cave-light.md`. |
| `player.rs`, `controls.rs` | The player, touch controls, keyboard, HUD. |
| `menu.rs`, `settings.rs`, `settings_ui.rs` | Main menu, settings and their screens. |
| `worlds.rs`, `worlds_ui.rs` | The worlds on disk (list, create, rename, duplicate, delete, per-world mod list) and their screens. |
| `shapes.rs`, `objects.rs`, `object_render.rs` | Free-shape objects in grid cells (not blocks): the shape kit, the store, the renderer, the thin tree. See `systems/objects.md`. |
| `save.rs` | Saving a world. |
| `mods.rs`, `package.rs` | WebAssembly mods and mod packages. See `mods.md`. |

## Traps (each one cost someone time)

- **Block shader bindings** (group `MATERIAL_BIND_GROUP`): 0 textures, 1 sampler, 2 sky, 3 range (x fog start, y fog end, w daylight), 4 sun, 5 warm, 6 free (was wind; time now comes from Bevy's `globals.time`), 7 cover (the square the real chunks cover), 8 lamp (the cave glow). Take the next free number and change `material.rs` and `blocks.wesl` together.
- **Update systems:** one `add_systems` tuple holds at most 20 systems. `src/lib.rs` is full: add new systems in their own `add_systems(Update, ...)` call.
- **Two workers editing `lib.rs`, `material.rs` or `blocks.wesl`** conflict easily: say so in your claim file.
- **Stacked PRs:** a PR based on another feature branch, merged after that branch's PR was merged, never reaches `main`. Always base PRs on `main`.
- **Chunk and horizon meshes are `RENDER_WORLD` only:** their data is gone from `Assets<Mesh>` after the first frame. Rebuild from blocks; never read a shown mesh back.
- **Chunk meshes have 12 byte vertices** (`pack`, `PACKED` and `Builder` in `render.rs`, unpacked by `src/chunk.wesl`): three `u32` words hold position (eighths of a block), texture layer, turn, baked shade, grass flag, how the picture lies on the face, and the grass tint. The attribute reuses the position attribute's id with format `Uint32x3`, so Bevy finds it; `material.rs` `specialize` gives chunk kinds (not the horizon) `chunk.wesl` as vertex shader, in the main and the depth/shadow pass, and adds `VERTEX_UVS_A/B` and `VERTEX_COLORS` so the standard `VertexOutput` has the fields the fragment shaders read. The mesh has no real positions, so `Builder::mesh` sets `final_aabb` for culling. Positions must be multiples of 1/8 (water sits 0.125 lower). The picture coordinate is the position along two axes (`uv_selector`), only the part after the point matters. Bevy's own `COMPRESS_POSITION` made every chunk invisible in 0.20.1 (cause not found), hence the own shader. Indices are 16 bit when the mesh has under 65536 vertices. The horizon mesh keeps the standard 44 byte vertices.
- **Bevy 0.20:** `bevy::ui_widgets::{Button, Activate, ActivateOnPress}` (the old `Button` is a deprecated alias); global `Activate` observers via `app.add_observer`; `MessageReader` and `MessageWriter`; shader imports from `bevy_pbr::render::mesh_view_bindings`.
- **Worlds:** `player::load_world` builds everything that belongs to a world (mods, atlas, terrain, horizon, clock, save slot). It runs at startup and whenever `PendingWorld` is set. A new world-owned resource must be (re)inserted there, and anything it spawned must be removed there (see `Terrain::despawn_all`).
- **Text boxes:** a `TextInput` only takes focus on tap if it also has `TabIndex(0)`.
- **Fonts:** the default font has no degree sign; write "deg".
- **Saves:** blocks are saved by name, never by id. Settings go to `settings.txt` (validated and clamped).
- **Hooks:** a "you have unpushed commits" warning can be stale. Check with `git ls-remote --heads origin <branch>`.

## Parallel worker coordination

Sami may assign several Claude workers to separate tasks at the same time. Check [tasks/README.md](../tasks/README.md) and all active claims before editing. Treat shared integration points as conflict-sensitive: especially src/lib.rs, material.rs, shader bindings, world loading, save formats and shared resources. Do not assume separate task names imply separate files. Sami resolves ownership; each worker keeps its branch based on main and opens a PR into main.
- **Never write to `Assets<BlockMaterial>` every frame.** `iter_mut`/`get_mut` mark the material changed, and Bevy then re-checks every chunk entity that uses it. Compare with `iter()` first and write only on a real change. Shader time comes from `globals.time` (the prepass declares its own `globals` at group 0 binding 1).
