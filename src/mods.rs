use wasmtime::{Caller, Config, Engine, Error, Linker, Module, Store};

/// What a mod asked the game to do.
#[derive(Default, Debug)]
pub struct ModOutput {
    pub messages: Vec<String>,
    pub cube_color: Option<[f32; 3]>,
}

pub fn run_mod(source: &str) -> Result<ModOutput, Error> {
    let mut config = Config::new();
    // Android uses its own crash signals and limits address space.
    config.signals_based_traps(false);
    config.memory_reservation(1 << 24);
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, source)?;
    let mut linker: Linker<ModOutput> = Linker::new(&engine);

    linker.func_wrap("game", "log", |mut caller: Caller<'_, ModOutput>, ptr: u32, len: u32| {
        let memory = caller.get_export("memory").and_then(|e| e.into_memory());
        let text = memory.and_then(|m| {
            let end = (ptr as usize).checked_add(len as usize)?;
            let bytes = m.data(&caller).get(ptr as usize..end)?;
            Some(String::from_utf8_lossy(bytes).into_owned())
        });
        if let Some(text) = text {
            caller.data_mut().messages.push(text);
        }
    })?;
    linker.func_wrap("game", "set_cube_color", |mut caller: Caller<'_, ModOutput>, r: f32, g: f32, b: f32| {
        caller.data_mut().cube_color = Some([r, g, b]);
    })?;

    let mut store = Store::new(&engine, ModOutput::default());
    let instance = linker.instantiate(&mut store, &module)?;
    instance.get_typed_func::<(), ()>(&mut store, "init")?.call(&mut store, ())?;
    Ok(store.into_data())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_mod_runs() {
        let out = run_mod(include_str!("../mods/hello.wat")).unwrap();
        assert_eq!(out.messages, ["Hello from a mod!"]);
        assert_eq!(out.cube_color, Some([1.0, 0.55, 0.1]));
    }

    #[test]
    fn broken_mod_is_an_error_not_a_crash() {
        assert!(run_mod("(module (func (export \"init\") unreachable))").is_err());
        assert!(run_mod("not a mod").is_err());
    }
}
