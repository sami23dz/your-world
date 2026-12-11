//! WebAssembly mods. A mod can register blocks and settings once at startup
//! (`init`), reshape every new chunk (`generate_chunk`), react to the player
//! (`on_break`, `on_place`) and run logic over time (`on_tick`).
//! Every call has a fuel budget, so a broken mod errors out instead of freezing the game.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use bevy::math::{IVec2, IVec3};
use wasmtime::{Caller, Config, Engine, Error, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

use crate::noise::unit;
use crate::world::{CHUNK, Chunk, HEIGHT};

#[derive(Debug, Clone, PartialEq)]
pub struct BlockType {
    pub name: String,
    pub top: u32,
    pub side: u32,
    pub bottom: u32,
    pub pattern: u32,
    /// Pixels (16x16 RGBA) from a mod's textures folder for top, side and bottom. `None` keeps the generated look.
    pub custom: Option<Arc<[Option<Vec<u8>>; 3]>>,
}

pub const GRASS: u32 = 1;
pub const LEAVES: u32 = 5;
pub const WATER: u32 = 6;

const INIT_FUEL: u64 = 50_000_000;
const CHUNK_FUEL: u64 = 20_000_000;
const EVENT_FUEL: u64 = 2_000_000;
const MAX_QUEUED: usize = 4096;
/// Each block needs 3 texture layers (leaves 6) even with one painting; the card allows `layer_limit()`.

fn min_layers(pattern: u32) -> usize {
    3 * (1 + (pattern == LEAVES) as usize)
}

/// The most memory one mod instance may hold.
const MOD_MEMORY: usize = 32 << 20;


/// What a mod can see and change while one of its functions runs.
#[derive(Default)]
struct Host {
    blocks: Vec<BlockType>,
    settings: HashMap<String, f32>,
    /// Final block names, so mods can look up other mods' blocks.
    names: Arc<Vec<String>>,
    /// After `init`, blocks and settings are locked.
    frozen: bool,
    seed: u64,
    /// Present only inside `generate_chunk`.
    chunk: Option<Chunk>,
    /// Block changes asked for by event hooks (world coordinates).
    queued: Vec<(IVec3, u8)>,
    limits: StoreLimits,
}

/// Keeps a mod from growing its memory or tables without end.
fn guard(store: &mut Store<Host>) {
    store.data_mut().limits = StoreLimitsBuilder::new().memory_size(MOD_MEMORY).table_elements(10_000).instances(4).build();
    store.limiter(|host| &mut host.limits);
}

struct Events {
    store: Store<Host>,
    on_break: Option<TypedFunc<(i32, i32, i32, u32), i32>>,
    on_place: Option<TypedFunc<(i32, i32, i32, u32), i32>>,
    on_tick: Option<TypedFunc<u32, ()>>,
}

/// Block changes a mod asked for, and whether the player's action may go ahead.
#[derive(Default, Debug, PartialEq)]
pub struct Reply {
    pub cancel: bool,
    pub changes: Vec<(IVec3, u8)>,
}

#[derive(Clone)]
pub struct Mod {
    pub name: String,
    engine: Engine,
    module: Module,
    linker: Linker<Host>,
    has_generate: bool,
    events: Arc<Mutex<Events>>,
}

impl fmt::Debug for Mod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mod").field("name", &self.name).finish_non_exhaustive()
    }
}

/// Everything mods registered. Block id 0 is air, id N is `blocks[N - 1]`.
#[derive(Default, Debug, Clone)]
pub struct Registry {
    pub blocks: Vec<BlockType>,
    pub settings: HashMap<String, f32>,
    pub mods: Arc<Vec<Mod>>,
    /// What happened to each package at startup, base game first.
    pub report: Vec<crate::package::ModReport>,
    /// Models and sounds shipped by packages.
    pub assets: Vec<crate::package::Asset>,
    /// 3D clothes and hair shipped by packages.
    pub outfits: Vec<crate::outfit::Piece>,
}

impl Registry {
    /// Id of the newest block with this name, so later mods can replace one.
    pub fn id(&self, name: &str) -> u8 {
        self.blocks.iter().rposition(|b| b.name == name).map_or(0, |i| i as u8 + 1)
    }

    /// Gives the newest block with this name its own pixels for the faces given. False if there is no such block.
    pub fn retexture(&mut self, name: &str, faces: [Option<Vec<u8>>; 3]) -> bool {
        let Some(block) = self.blocks.iter_mut().rev().find(|b| b.name == name) else { return false };
        let mut merged = block.custom.as_deref().cloned().unwrap_or([None, None, None]);
        for (slot, face) in merged.iter_mut().zip(faces) {
            if face.is_some() {
                *slot = face;
            }
        }
        block.custom = Some(Arc::new(merged));
        true
    }

    /// The startup report as text: one line per package.
    pub fn report_text(&self) -> String {
        self.report.iter().map(|r| r.line() + "\n").collect()
    }

    pub fn setting(&self, name: &str, default: f32) -> f32 {
        self.settings.get(name).copied().filter(|v| v.is_finite()).unwrap_or(default)
    }

    /// Loads another mod after the ones already loaded. A mod that fails is skipped.
    pub fn load(&mut self, name: &str, source: &[u8]) -> Result<(), Error> {
        let (module, blocks, settings) = Mod::start(name, source, &self.blocks, &self.settings)?;
        self.blocks = blocks;
        self.settings = settings;
        Arc::make_mut(&mut self.mods).push(module);
        // Every mod learns the final block names.
        let names: Arc<Vec<String>> = Arc::new(self.blocks.iter().map(|b| b.name.clone()).collect());
        for m in self.mods.iter() {
            if let Ok(mut events) = m.events.lock() {
                events.store.data_mut().names = names.clone();
            }
        }
        Ok(())
    }

    /// Lets every mod reshape a freshly generated chunk.
    pub fn generate(&self, seed: u64, pos: IVec2, chunk: &mut Chunk) {
        for m in self.mods.iter().filter(|m| m.has_generate) {
            m.generate(seed, pos, chunk, &self.blocks);
        }
    }

    pub fn on_break(&self, cell: IVec3, id: u8) -> Reply {
        self.event(|e| e.on_break.clone(), cell, id)
    }

    pub fn on_place(&self, cell: IVec3, id: u8) -> Reply {
        self.event(|e| e.on_place.clone(), cell, id)
    }

    fn event(&self, pick: impl Fn(&Events) -> Option<TypedFunc<(i32, i32, i32, u32), i32>>, cell: IVec3, id: u8) -> Reply {
        let mut reply = Reply::default();
        for m in self.mods.iter() {
            let Ok(mut guard) = m.events.lock() else { continue };
            let events = &mut *guard;
            let Some(func) = pick(events) else { continue };
            if events.store.set_fuel(EVENT_FUEL).is_err() {
                continue;
            }
            match func.call(&mut events.store, (cell.x, cell.y, cell.z, id as u32)) {
                Ok(0) => {}
                Ok(_) => reply.cancel = true,
                Err(error) => bevy::log::warn!("mod {} failed: {error}", m.name),
            }
            reply.changes.append(&mut events.store.data_mut().queued);
        }
        reply
    }

    /// Time passes: `ms` milliseconds since the last call.
    pub fn on_tick(&self, ms: u32) -> Vec<(IVec3, u8)> {
        let mut changes = Vec::new();
        for m in self.mods.iter() {
            let Ok(mut guard) = m.events.lock() else { continue };
            let events = &mut *guard;
            let Some(func) = events.on_tick.clone() else { continue };
            if events.store.set_fuel(EVENT_FUEL).is_err() {
                continue;
            }
            if let Err(error) = func.call(&mut events.store, ms) {
                bevy::log::warn!("mod {} failed: {error}", m.name);
            }
            changes.append(&mut events.store.data_mut().queued);
        }
        changes
    }
}

fn read_text(caller: &mut Caller<'_, Host>, ptr: u32, len: u32) -> Option<String> {
    let memory = caller.get_export("memory")?.into_memory()?;
    let end = (ptr as usize).checked_add(len as usize)?;
    let bytes = memory.data(&caller).get(ptr as usize..end)?;
    (bytes.len() <= 64).then(|| String::from_utf8_lossy(bytes).into_owned())
}

fn in_chunk(x: i32, y: i32, z: i32) -> bool {
    (0..CHUNK).contains(&x) && (0..HEIGHT).contains(&y) && (0..CHUNK).contains(&z)
}

fn linker(engine: &Engine) -> Result<Linker<Host>, Error> {
    let mut linker: Linker<Host> = Linker::new(engine);

    // block(name_ptr, name_len, top_rgb, side_rgb, bottom_rgb, pattern) -> id (0 if refused)
    linker.func_wrap(
        "game",
        "block",
        |mut caller: Caller<'_, Host>, ptr: u32, len: u32, top: u32, side: u32, bottom: u32, pattern: u32| -> u32 {
            let name = read_text(&mut caller, ptr, len);
            let host = caller.data_mut();
            match name {
                Some(name)
                    if !host.frozen
                        && host.blocks.len() < 255
                        && host.blocks.iter().map(|b| min_layers(b.pattern)).sum::<usize>() + min_layers(pattern) <= crate::render::layer_limit() - 6 =>
                {
                    host.blocks.push(BlockType { name, top, side, bottom, pattern, custom: None });
                    host.blocks.len() as u32
                }
                _ => 0,
            }
        },
    )?;
    // setting(name_ptr, name_len, value)
    linker.func_wrap("game", "setting", |mut caller: Caller<'_, Host>, ptr: u32, len: u32, value: f32| {
        if let Some(name) = read_text(&mut caller, ptr, len)
            && !caller.data().frozen
            && caller.data().settings.len() < 256
        {
            caller.data_mut().settings.insert(name, value);
        }
    })?;
    // block_id(name_ptr, name_len) -> id, 0 if no block has this name
    linker.func_wrap("game", "block_id", |mut caller: Caller<'_, Host>, ptr: u32, len: u32| -> u32 {
        let Some(name) = read_text(&mut caller, ptr, len) else { return 0 };
        let host = caller.data();
        let names: &[String] = if host.frozen { &host.names } else { &[] };
        let found = names.iter().rposition(|n| *n == name);
        found.map_or_else(
            || host.blocks.iter().rposition(|b| b.name == name).map_or(0, |i| i as u32 + 1),
            |i| i as u32 + 1,
        )
    })?;
    // log(ptr, len)
    linker.func_wrap("game", "log", |mut caller: Caller<'_, Host>, ptr: u32, len: u32| {
        if let Some(text) = read_text(&mut caller, ptr, len) {
            bevy::log::info!("mod: {text}");
        }
    })?;
    // seed() -> the world seed
    linker.func_wrap("game", "seed", |caller: Caller<'_, Host>| -> i64 { caller.data().seed as i64 })?;
    // random(x, y, z, salt) -> 0..1, the same for the same seed and arguments
    linker.func_wrap("game", "random", |caller: Caller<'_, Host>, x: i32, y: i32, z: i32, salt: i32| -> f32 {
        unit(caller.data().seed.wrapping_add((salt as u32 as u64).wrapping_mul(0x2545_F491_4F6C_DD1D)), x, y, z)
    })?;
    // get_block(x, y, z) -> id. Inside generate_chunk, x and z are 0..16 in the chunk.
    linker.func_wrap("game", "get_block", |caller: Caller<'_, Host>, x: i32, y: i32, z: i32| -> u32 {
        match &caller.data().chunk {
            Some(chunk) if in_chunk(x, y, z) => chunk.get(x, y, z) as u32,
            _ => 0,
        }
    })?;
    // set_block(x, y, z, id). Inside generate_chunk it edits the chunk (x, z in 0..16);
    // in on_break, on_place and on_tick it asks for a change in the world.
    linker.func_wrap("game", "set_block", |mut caller: Caller<'_, Host>, x: i32, y: i32, z: i32, id: u32| {
        let host = caller.data_mut();
        // Only blocks that exist; an unknown id would crash the mesher.
        if id as usize > host.names.len() {
            return;
        }
        let id = id as u8;
        if let Some(chunk) = host.chunk.as_mut() {
            if in_chunk(x, y, z) {
                chunk.set(x, y, z, id);
            }
        } else if host.frozen && host.queued.len() < MAX_QUEUED && (0..HEIGHT).contains(&y) {
            host.queued.push((IVec3::new(x, y, z), id));
        }
    })?;
    Ok(linker)
}

impl Mod {
    /// Compiles a mod (text `.wat` or binary `.wasm`) and runs its `init`.
    fn start(
        name: &str,
        source: &[u8],
        blocks: &[BlockType],
        settings: &HashMap<String, f32>,
    ) -> Result<(Mod, Vec<BlockType>, HashMap<String, f32>), Error> {
        let mut config = Config::new();
        // Android uses its own crash signals and limits address space.
        config.signals_based_traps(false);
        config.memory_reservation(1 << 24);
        config.consume_fuel(true);
        let engine = Engine::new(&config)?;
        let module = Module::new(&engine, source)?;
        let linker = linker(&engine)?;
        let host = Host { blocks: blocks.to_vec(), settings: settings.clone(), ..Host::default() };
        let mut store = Store::new(&engine, host);
        guard(&mut store);
        store.set_fuel(INIT_FUEL)?;
        let instance = linker.instantiate(&mut store, &module)?;
        instance.get_typed_func::<(), ()>(&mut store, "init")?.call(&mut store, ())?;

        let data = store.data_mut();
        data.frozen = true;
        let (blocks, settings) = (data.blocks.clone(), data.settings.clone());
        data.names = Arc::new(blocks.iter().map(|b| b.name.clone()).collect());
        let events = Events {
            on_break: instance.get_typed_func(&mut store, "on_break").ok(),
            on_place: instance.get_typed_func(&mut store, "on_place").ok(),
            on_tick: instance.get_typed_func(&mut store, "on_tick").ok(),
            store,
        };
        let has_generate = module.get_export("generate_chunk").is_some();
        let this = Mod { name: name.to_string(), engine, module, linker, has_generate, events: Arc::new(Mutex::new(events)) };
        Ok((this, blocks, settings))
    }

    /// Runs `generate_chunk(chunk_x, chunk_z)` on a fresh instance, so chunks can be
    /// built on any thread in any order. The mod sees only this chunk.
    fn generate(&self, seed: u64, pos: IVec2, chunk: &mut Chunk, blocks: &[BlockType]) {
        let names = Arc::new(blocks.iter().map(|b| b.name.clone()).collect());
        let host = Host {
            names,
            frozen: true,
            seed,
            chunk: Some(std::mem::replace(chunk, Chunk::empty())),
            ..Host::default()
        };
        let mut store = Store::new(&self.engine, host);
        guard(&mut store);
        let result = (|| -> Result<(), Error> {
            store.set_fuel(CHUNK_FUEL)?;
            let instance = self.linker.instantiate(&mut store, &self.module)?;
            instance.get_typed_func::<(i32, i32), ()>(&mut store, "generate_chunk")?.call(&mut store, (pos.x, pos.y))
        })();
        if let Err(error) = result {
            bevy::log::warn!("mod {} failed on chunk {pos}: {error}", self.name);
        }
        if let Some(done) = store.into_data().chunk {
            *chunk = done;
        }
    }
}

/// The game's own blocks and settings, written as a mod.
pub const BASE: &[u8] = include_bytes!("../mods/base/mod.wat");

pub fn base_mod() -> Result<Registry, Error> {
    let mut registry = Registry::default();
    registry.load("base", BASE)?;
    Ok(registry)
}

/// Compiles one mod on its own, for tests and tools.
pub fn run_mod(source: &str) -> Result<Registry, Error> {
    let mut registry = Registry::default();
    registry.load("mod", source.as_bytes())?;
    Ok(registry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_mod_registers_blocks_and_settings() {
        let r = base_mod().unwrap();
        let names: Vec<_> = r.blocks.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["grass", "dirt", "stone", "wood", "leaves", "sand", "water", "snow", "pine_leaves",
            "birch_log", "spruce_log", "acacia_log", "jungle_log", "birch_leaves", "acacia_leaves", "jungle_leaves", "palm_log", "willow_log", "palm_leaves", "willow_leaves"]);
        assert_eq!(r.setting("sea_level", 0.0), 64.0);
        assert_eq!(r.setting("cave_size", 0.0), 1.0);
        assert_eq!(r.setting("day_length", 0.0), 600.0);
        assert_eq!(r.id("water"), 7);
    }

    #[test]
    fn broken_mod_is_an_error_not_a_crash() {
        assert!(run_mod("(module (func (export \"init\") unreachable))").is_err());
        assert!(run_mod("not a mod").is_err());
        // An endless loop runs out of fuel instead of freezing the game.
        assert!(run_mod("(module (func (export \"init\") (loop (br 0))))").is_err());
    }

    /// A mod that adds a block, puts it at the bottom of every chunk, forbids breaking
    /// it, and turns every placed block into the new one on tick.
    const TEST_MOD: &str = r#"
        (module
          (import "game" "block" (func $block (param i32 i32 i32 i32 i32 i32) (result i32)))
          (import "game" "block_id" (func $block_id (param i32 i32) (result i32)))
          (import "game" "get_block" (func $get (param i32 i32 i32) (result i32)))
          (import "game" "set_block" (func $set (param i32 i32 i32 i32)))
          (memory (export "memory") 1)
          (data (i32.const 0) "ruby")
          (data (i32.const 8) "grass")
          (func (export "init")
            (drop (call $block (i32.const 0) (i32.const 4) (i32.const 0xff0000) (i32.const 0xff0000) (i32.const 0xff0000) (i32.const 0))))
          (func (export "generate_chunk") (param $cx i32) (param $cz i32)
            (call $set (i32.const 3) (i32.const 1) (i32.const 4) (call $block_id (i32.const 0) (i32.const 4))))
          (func (export "on_break") (param i32 i32 i32 i32) (result i32)
            (i32.eq (local.get 3) (call $block_id (i32.const 0) (i32.const 4))))
          (func (export "on_place") (param i32 i32 i32 i32) (result i32)
            (call $set (local.get 0) (i32.add (local.get 1) (i32.const 1)) (local.get 2) (local.get 3))
            (i32.const 0))
          (func (export "on_tick") (param i32)
            (call $set (i32.const 0) (i32.const 9) (i32.const 0) (i32.const 1))))
    "#;

    #[test]
    fn mods_can_add_blocks_shape_chunks_and_set_rules() {
        let mut r = base_mod().unwrap();
        r.load("test", TEST_MOD.as_bytes()).unwrap();
        let ruby = r.id("ruby");
        assert_eq!(ruby, 21);

        let mut chunk = Chunk::empty();
        r.generate(1, IVec2::new(0, 0), &mut chunk);
        assert_eq!(chunk.get(3, 1, 4), ruby);

        assert!(r.on_break(IVec3::ZERO, ruby).cancel);
        assert!(!r.on_break(IVec3::ZERO, 1).cancel);
        let placed = r.on_place(IVec3::new(5, 10, 5), 2);
        assert!(!placed.cancel);
        assert_eq!(placed.changes, [(IVec3::new(5, 11, 5), 2)]);
        assert_eq!(r.on_tick(100), [(IVec3::new(0, 9, 0), 1)]);
        // The queue is emptied after each call.
        assert!(r.on_tick(100).len() == 1);
    }

    #[test]
    fn a_mod_that_fails_while_generating_leaves_the_chunk_usable() {
        let mut r = base_mod().unwrap();
        let bad = r#"(module (memory (export "memory") 1)
            (func (export "init"))
            (func (export "generate_chunk") (param i32 i32) (loop (br 0))))"#;
        r.load("bad", bad.as_bytes()).unwrap();
        let mut chunk = Chunk::empty();
        chunk.set(1, 2, 3, 4);
        r.generate(1, IVec2::ZERO, &mut chunk);
        assert_eq!(chunk.get(1, 2, 3), 4);
    }

    #[test]
    fn a_mod_cannot_grab_unlimited_memory_or_write_unknown_blocks() {
        // Asking for 4 GB of memory up front is refused, not granted.
        assert!(run_mod("(module (memory 65535) (func (export \"init\")))").is_err());
        // Block 250 does not exist, so it is not written; block 1 does.
        let wat = r#"(module
          (import "game" "block" (func $block (param i32 i32 i32 i32 i32 i32) (result i32)))
          (import "game" "set_block" (func $set (param i32 i32 i32 i32)))
          (memory (export "memory") 1)
          (data (i32.const 0) "ruby")
          (func (export "init") (drop (call $block (i32.const 0) (i32.const 4) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 0))))
          (func (export "generate_chunk") (param i32 i32)
            (call $set (i32.const 3) (i32.const 1) (i32.const 4) (i32.const 250))
            (call $set (i32.const 5) (i32.const 1) (i32.const 4) (i32.const 1))))"#;
        let reg = run_mod(wat).unwrap();
        let mut chunk = Chunk::empty();
        reg.generate(1, IVec2::ZERO, &mut chunk);
        assert_eq!(chunk.get(3, 1, 4), 0, "unknown block id must be ignored");
        assert_eq!(chunk.get(5, 1, 4), 1);
    }

    #[test]
    fn too_many_blocks_stay_inside_the_texture_layer_limit() {
        let wat = r#"(module
          (import "game" "block" (func $block (param i32 i32 i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (data (i32.const 0) "ruby")
          (func (export "init") (local $i i32)
            (loop
              (drop (call $block (i32.const 0) (i32.const 4) (i32.const 1) (i32.const 1) (i32.const 1) (i32.const 5)))
              (local.set $i (i32.add (local.get $i) (i32.const 1)))
              (br_if 0 (i32.lt_u (local.get $i) (i32.const 200))))))"#;
        let mut registry = Registry::default();
        registry.load("base", BASE).unwrap();
        registry.load("many", wat.as_bytes()).unwrap();
        let layers = crate::render::Layout::new(&registry.blocks).total;
        assert!(registry.blocks.len() < 100, "{} blocks", registry.blocks.len());
        assert!(layers <= 256, "{layers} layers");
    }
}
