# Mods

Code: `src/mods.rs`, `src/package.rs`. Examples: `mods/base`, `mods/examples/ruby-pack`, `mods/rust-template`.

A mod is a **package**: one folder inside `mods` next to the saves (`saves/mods`).

```text
mymod/
  mod.toml     id, name, version, description, weight, requires, conflicts, load_after
  mod.wasm     logic (or mod.wat), optional
  textures/    16x16 .png named after blocks: stone.png (all faces), grass_top.png, grass_side.png, grass_bottom.png
  models/      .glb or .gltf, stored (not drawn yet)
  outfits/     avatar pieces: <name>.toml + <name>.glb (3D model) or <name>.png (boxes), see below
  sounds/      .ogg .wav .mp3 .flac, stored for the sound step (not played yet)
```

A texture replaces the look of the block with that name, whether the mod adds the block or another mod did. Use fully opaque pixels, or fully transparent ones for holes (leaves). `mod.toml` is a small TOML subset (`key = "text"`, `key = ["a", "b"]`, `#` comments); unknown keys are ignored. Every field is optional: the id defaults to the folder name. `weight` is `light`, `medium` or `heavy` and is only recorded for now. A loose `.wat` or `.wasm` file in `mods` still works as a package of its own. A full example is in `mods/examples/ruby-pack`.

**Load order.** The base game loads first. The rest go in id order, except that a mod loads after every mod it `requires` or lists in `load_after`. A mod is skipped, with the reason, if a required mod is missing or skipped, if it conflicts with a mod already loaded (the first one in load order wins), if its id is taken, if `mod.toml` or the logic is broken, or if it is turned off. Turn mods off for every world by listing their ids (one per line, `*` for all) in `mods/disabled.txt`, for one world on the Mods tab of its Edit or New world screen, or start with `YW_SAFE=1` to run the base game only. The result is written to `mods-report.txt` in the world's folder and the HUD names skipped mods. A bad texture only skips that texture and adds a note.

**Avatar pieces (3D clothes and hair).** Each piece is `outfits/<id>.toml` next to its model. Two kinds:

*3D model, `outfits/<id>.glb`.* The toml only says what it is:

```
name  = "Voxel hair"
slot  = "hair"           # hair, hat, top, legs, shoes, back or neck
color = "255 255 255"    # normal colour, multiplies the model's colours (optional)
```

Model the piece around a standing character (1.8 m tall, faces glTF's usual +Z, units are metres) and export glTF binary (.glb). Put every mesh inside a node (a group) whose name starts with the body part it moves with: `head`, `body`, `arm_left`, `arm_right`, `leg_left` or `leg_right`. A hoodie has a `body` node and two arm nodes; nodes inside move with it. After the name you can add `swing=0.4` (wind makes it swing, 0 is stiff) and `hinge=x,y,z` (where it swings from, in the model's coordinates). Example node name: `head swing=0.4 hinge=0,1.75,-0.2`. Colours come from vertex colours or one PNG texture inside the .glb. Limits, checked on load: file 2 MiB, 20 000 triangles, texture 256x256, nothing farther than 3 m from the body. A piece that breaks them or has no matching node is skipped with a note in the mod report. A worked example with a generator script is in `mods/examples/sample-avatar`.

*Boxes, `outfits/<id>.png` (at most 64x64).* A quick way to make simple pieces without a modelling tool:

```
name   = "Messy hair"
slot   = "hair"
color  = "96 74 66"           # optional
attach = "head"               # starts a part: head, body, arm_left, arm_right, leg_left, leg_right
hinge  = "0 8 4"              # swing pivot, pixels from the body part's joint (optional)
swing  = "0.4"                # 0 = stiff (optional)
boxes  = ["-5 8 -5  10 2 10  0 0", "-5 1.5 3.5  10 7 2  0 12"]   # x y z  w h d  u v
attach = "arm_left"           # the next part; hinge, swing and boxes belong to the part above them
boxes  = [...]
```

Pixels are the body's pixels (the body is 32 tall), Y up, Z toward the back. Box sizes are whole numbers 1 to 32; `u v` is the top-left of the box's unfolded net (width 2*(w+d), height h+d) in the png. At most 32 boxes in 8 parts. Transparent png pixels are holes.

Players use `/wear <slot> <id> [colour]`, `/paint <slot> <colour>`, `/skin <colour>` and `/eyes <colour>`. A mod piece with the same id and slot replaces a built-in one.

A mod can export these functions (only `init` is required):

| Export | When | What it can do |
| --- | --- | --- |
| `init()` | once at startup | `block(...)` and `setting(...)` |
| `generate_chunk(cx, cz)` | every new chunk, after the built-in terrain | read and change blocks of that chunk (x and z are 0..16) |
| `on_break(x, y, z, id) -> i32` | player breaks a block | return non-zero to forbid it |
| `on_place(x, y, z, id) -> i32` | player places a block | return non-zero to forbid it |
| `on_tick(ms)` | about 10 times a second | keep state in its own memory, ask for block changes |

Imports from module `game`: `block`, `setting` (init only), `block_id(name)`, `get_block`, `set_block`, `random(x, y, z, salt)`, `seed()`, `log(text)`. Inside `on_break`, `on_place` and `on_tick`, `set_block` asks for a change anywhere in the world (loaded chunks only).

Every call has a fuel limit, so an endless loop is stopped and logged instead of freezing the game. A mod instance can hold at most 32 MB of memory. `set_block` with a block id that does not exist is ignored. The graphics card allows 256 texture layers at least (the game reads the real number, up to 496), so `block` returns 0 (refused) once the blocks would need more than the limit minus 6 (3 layers each, 6 for leaves): about 80 blocks on a 256 card, more on a bigger one. Not reachable by mods yet: items, UI, animations, effects, whole custom characters (clothes and hair are reachable as outfits).

A Rust example (ruby ore) is in `mods/rust-template`. See its header for how to build it.
