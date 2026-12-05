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

/// Everything mods registered. Block id 0 is air, id N is `blocks[N - 1]`.
#[derive(Default, Debug)]
pub struct Registry {
    pub blocks: Vec<BlockType>,
    /// (block id, thickness), bottom first.
    pub layers: Vec<(u8, u32)>,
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
            let memory = caller.get_export("memory").and_then(|e| e.into_memory());
            let name = memory.and_then(|m| {
                let end = (ptr as usize).checked_add(len as usize)?;
                let bytes = m.data(&caller).get(ptr as usize..end)?;
                Some(String::from_utf8_lossy(bytes).into_owned())
            });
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
    linker.func_wrap("game", "layer", |mut caller: Caller<'_, Registry>, id: u32, thickness: u32| {
        let registry = caller.data_mut();
        if id as usize <= registry.blocks.len() && registry.layers.len() < 64 {
            registry.layers.push((id as u8, thickness.min(64)));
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
    fn base_mod_registers_blocks_and_layers() {
        let r = base_mod().unwrap();
        let names: Vec<_> = r.blocks.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["grass", "dirt", "stone", "wood", "leaves"]);
        assert_eq!(r.layers, [(3, 8), (2, 3), (1, 1)]);
    }

    #[test]
    fn broken_mod_is_an_error_not_a_crash() {
        assert!(run_mod("(module (func (export \"init\") unreachable))").is_err());
        assert!(run_mod("not a mod").is_err());
    }
}
