# Your World (temporary name)

Moddable voxel world game. Rust, Bevy 0.20.1, Wasmtime 51.0.1 for mods.

**Stage 3:** infinite seeded world (plains, big-tree forests, mountains, oceans, lakes, caves). Blocks and world settings come from `mods/base.wat`. Water does not flow and nothing is saved yet.

`android/test.keystore` is a public **test-only** signing key. Never use it for a real release.
Desktop keys: WASD, right-drag to look, Q break, E place, Space, Shift, 1-7. `YW_SEED=123 cargo run` repeats a world.

- Test: `cargo test`
- Run on desktop: `cargo run`
- Android: every push to `main` builds an APK (see Releases).
