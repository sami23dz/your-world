# Start here (every AI worker)

Your World is an Android-first, mod-first voxel sandbox (Rust, Bevy, Wasmtime). Sami owns every design and priority decision.

1. Read [CLAUDE.md](CLAUDE.md): the rules for every worker.
2. Read [tasks/README.md](tasks/README.md) and every file in `tasks/active/` before editing anything, so you do not overlap with another worker.
3. Read only the docs your task needs:

| Task | Read |
|---|---|
| Game design, scope | `docs/game-design.md`, `docs/roadmap.md` |
| Code layout, shaders, traps | `docs/architecture.md`, `docs/systems/` |
| Look of the game | the matching `docs/systems/` page and the style line in `docs/game-design.md` |
| Mods | `docs/mods.md` |
| Saves and time | `docs/systems/saving-and-time.md` |

Do not read `docs/history/` unless your task needs it.

Claim your task first, work on a branch from `main`, open a PR into `main`, and keep reports short: what changed, what you ran, what you could not test.
