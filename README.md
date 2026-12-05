# Your World (temporary name)

Moddable voxel world game. Rust, Bevy 0.20.1, Wasmtime 51.0.1 for mods.

**Stage 2:** flat block world. Walk, crouch, jump, double-tap jump to fly, break and place. Blocks come from `mods/base.wat`.

`android/test.keystore` is a public **test-only** signing key. Never use it for a real release.
Desktop keys: WASD, right-drag to look, Q break, E place, Space, Shift, 1-5.

- Test: `cargo test`
- Run on desktop: `cargo run`
- Android: every push to `main` builds an APK (see Releases).
