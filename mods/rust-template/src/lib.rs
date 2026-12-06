//! A small mod written in Rust: it adds a ruby block and hides ruby ore inside stone.
//!
//! Build:  rustup target add wasm32-unknown-unknown
//!         cargo build --release --target wasm32-unknown-unknown
//! Install: copy target/wasm32-unknown-unknown/release/ruby_ore.wasm into the
//!          `mods` folder inside the game's save folder (`saves/mods` on desktop).
//!
//! The game calls these exported functions (all optional except `init`):
//!   init()                         once at startup: register blocks and settings
//!   generate_chunk(cx, cz)         for every new chunk; you see only that chunk
//!   on_break(x, y, z, id) -> i32   return 1 to stop the player breaking a block
//!   on_place(x, y, z, id) -> i32   return 1 to stop the player placing a block
//!   on_tick(ms)                    about ten times a second
//! Each call has a limited amount of work it may do; endless loops are stopped.

#[link(wasm_import_module = "game")]
unsafe extern "C" {
    #[link_name = "block"]
    fn host_block(name: *const u8, len: u32, top: u32, side: u32, bottom: u32, pattern: u32) -> u32;
    #[link_name = "block_id"]
    fn host_block_id(name: *const u8, len: u32) -> u32;
    #[link_name = "get_block"]
    fn host_get_block(x: i32, y: i32, z: i32) -> u32;
    #[link_name = "set_block"]
    fn host_set_block(x: i32, y: i32, z: i32, id: u32);
    #[link_name = "random"]
    fn host_random(x: i32, y: i32, z: i32, salt: i32) -> f32;
    #[link_name = "log"]
    fn host_log(text: *const u8, len: u32);
}

/// Adds a block. Colors are 0xRRGGBB. Pattern: 0 speckle, 1 grass, 2 dirt, 3 stone,
/// 4 wood, 5 leaves, 6 water, 7 snow. Returns the new block's id (0 if refused).
fn add_block(name: &str, top: u32, side: u32, bottom: u32, pattern: u32) -> u32 {
    unsafe { host_block(name.as_ptr(), name.len() as u32, top, side, bottom, pattern) }
}

/// The id of a block by name (from this mod or any other), 0 if there is none.
fn block_id(name: &str) -> u32 {
    unsafe { host_block_id(name.as_ptr(), name.len() as u32) }
}

/// Inside `generate_chunk`, x and z are 0..16 within the chunk.
fn get_block(x: i32, y: i32, z: i32) -> u32 {
    unsafe { host_get_block(x, y, z) }
}

fn set_block(x: i32, y: i32, z: i32, id: u32) {
    unsafe { host_set_block(x, y, z, id) }
}

/// The same number for the same world and arguments, 0 up to 1.
fn random(x: i32, y: i32, z: i32, salt: i32) -> f32 {
    unsafe { host_random(x, y, z, salt) }
}

fn log(text: &str) {
    unsafe { host_log(text.as_ptr(), text.len() as u32) }
}

#[unsafe(no_mangle)]
pub extern "C" fn init() {
    add_block("ruby", 0xc2203a, 0xc2203a, 0xc2203a, 3);
    log("ruby ore is ready");
}

#[unsafe(no_mangle)]
pub extern "C" fn generate_chunk(cx: i32, cz: i32) {
    let (ruby, stone) = (block_id("ruby"), block_id("stone"));
    if ruby == 0 || stone == 0 {
        return;
    }
    // A few small veins per chunk, always the same for the same world.
    for vein in 0..3 {
        let salt = vein * 7;
        let x = (random(cx, 1, cz, salt) * 16.0) as i32;
        let z = (random(cx, 2, cz, salt) * 16.0) as i32;
        let y = 5 + (random(cx, 3, cz, salt) * 50.0) as i32;
        for step in 0..4 {
            let (dx, dy, dz) = (step % 2, step / 2, 0);
            let (x, y, z) = (x + dx, y + dy, z + dz);
            if (0..16).contains(&x) && (0..16).contains(&z) && get_block(x, y, z) == stone {
                set_block(x, y, z, ruby);
            }
        }
    }
}
