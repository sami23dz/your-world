use std::collections::HashMap;
use wasmtime::{Caller, Config, Engine, Error, Linker, Module, Store};

#[derive(Debug, Clone, PartialEq)]
pub struct BlockType {
    pub name: String,
    pub top: u32,
    pub side: u32,
    pub bottom: u32,
    pub pattern: u32,
}

pub const LEAVES: u32 = 5;
pub const WATER: u32 = 6;

/// Everything mods registered. Block id 0 is air, id N is `blocks[N - 1]`.
#[derive(Default, Debug)]
pub struct Registry {
    pub blocks: Vec<BlockType>,
    pub settings: HashMap<String, f32>,
}

impl Registry {
    /// Id of the newest block with this name, so later mods can replace one.
    pub fn id(&self, name: &str) -> u8 {
        self.blocks.iter().rposition(|b| b.name == name).map_or(0, |i| i as u8 + 1)
    }

    pub fn setting(&self, name: &str, default: f32) -> f32 {
        self.settings.get(name).copied().filter(|v| v.is_finite()).unwrap_or(default)
    }
}

fn read_text(caller: &mut Caller<'_, Registry>, ptr: u32, len: u32) -> Option<String> {
    let memory = caller.get_export("memory")?.into_memory()?;
    let end = (ptr as usize).checked_add(len as usize)?;
    let bytes = memory.data(&caller).get(ptr as usize..end)?;
    (bytes.len() <= 64).then(|| String::from_utf8_lossy(bytes).into_owned())
}

pub fn run_mod(source: &str) -> Result<Registry, Error> {
    let mut config = Config::new();
    // Android uses its own crash signals and limits address space.
    config.signals_based_traps(false);
    config.memory_reservation(1 << 24);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, source)?;
    let mut linker: Linker<Registry> = Linker::new(&engine);

    linker.func_wrap(
        "game",
        "block",
        |mut caller: Caller<'_, Registry>, ptr: u32, len: u32, top: u32, side: u32, bottom: u32, pattern: u32| -> u32 {
            let name = read_text(&mut caller, ptr, len);
            let blocks = &mut caller.data_mut().blocks;
            match name {
                Some(name) if blocks.len() < 255 => {
                    blocks.push(BlockType { name, top, side, bottom, pattern });
                    blocks.len() as u32
                }
                _ => 0,
            }
        },
    )?;
    linker.func_wrap("game", "setting", |mut caller: Caller<'_, Registry>, ptr: u32, len: u32, value: f32| {
        if let Some(name) = read_text(&mut caller, ptr, len)
            && caller.data().settings.len() < 256
        {
            caller.data_mut().settings.insert(name, value);
        }
    })?;

    let mut store = Store::new(&engine, Registry::default());
    let instance = linker.instantiate(&mut store, &module)?;
    instance.get_typed_func::<(), ()>(&mut store, "init")?.call(&mut store, ())?;
    Ok(store.into_data())
}

pub fn base_mod() -> Result<Registry, Error> {
    run_mod(include_str!("../mods/base.wat"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_mod_registers_blocks_and_settings() {
        let r = base_mod().unwrap();
        let names: Vec<_> = r.blocks.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["grass", "dirt", "stone", "wood", "leaves", "sand", "water", "snow"]);
        assert_eq!(r.setting("sea_level", 0.0), 64.0);
        assert_eq!(r.setting("cave_size", 0.0), 1.0);
        assert_eq!(r.id("water"), 7);
    }

    #[test]
    fn broken_mod_is_an_error_not_a_crash() {
        assert!(run_mod("(module (func (export \"init\") unreachable))").is_err());
        assert!(run_mod("not a mod").is_err());
    }
}
