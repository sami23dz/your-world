# Your World (temporary name)

A **mod-first game platform**. The base game is an empty void; the cube world you walk in is the **default mod** that ships with it. Mods can change items, world generation, animations, effects, UI, rules and logic, and even the main menu is meant to become a mod. The default block world can be modified but never removed.

Rust, Bevy 0.20.1, Wasmtime 51.0.1 for mods (WebAssembly). Android first, PC later. The repo is **private**: do not change its visibility.

**Today:** infinite seeded world (plains, big-tree forests, mountains with cliffs, caves and snow, oceans, lakes), saving, day and night, flowing water, sky, haze and sun shadows, pollen and fireflies, leaf wind, a main menu with settings, a horizon out to 4 km, and a mod API for block/settings registration, chunk generation and gameplay hooks. Items, mod-defined UI, animation/effect hooks and 3D characters are not implemented yet.

## Run

- Test: `cargo test`. Run on desktop: `cargo run`.
- Desktop keys: WASD, right-drag to look, Q break, E place, Space, Shift, 1-9 (the hotbar is empty until inventory exists).
- Android: every push to `main` builds an APK (see Releases). `android/test.keystore` is a public **test-only** signing key: never use it for a real release.

## Where things are

| For | Read |
| --- | --- |
| Working on the repo (every Claude/C-agent session starts here) | [CLAUDE.md](CLAUDE.md) |
| Independent ChatGPT review role, process and findings | [docs/review-process.md](docs/review-process.md) |
| Parallel worker claims and coordination | [tasks/README.md](tasks/README.md) |
| Visual target | [docs/visual-direction.md](docs/visual-direction.md) |
| Feature completion criteria | [docs/quality-standards.md](docs/quality-standards.md) |
| Android performance measurement | [docs/performance-budget.md](docs/performance-budget.md) |
| Verification and regression tests | [docs/testing-strategy.md](docs/testing-strategy.md) |
| Accepted architectural decisions | [docs/decisions/](docs/decisions/) |
| What the game is and what was decided | [docs/game-design.md](docs/game-design.md) |
| What is done, what is next | [docs/roadmap.md](docs/roadmap.md) |
| How the code is laid out | [docs/architecture.md](docs/architecture.md) |
| Making a mod | [docs/mods.md](docs/mods.md) |
| One page per system | [docs/systems/](docs/systems/) |
| What changed in each version | [CHANGELOG.md](CHANGELOG.md) |
| Legal and release notes | [docs/legal-and-release.md](docs/legal-and-release.md) |
