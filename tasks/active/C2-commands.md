# C2-commands

- **Owner:** C2 (session started 2026-12-08)
- **Goal:** a Minecraft-style command system: type `/tp`, `/time`, `/kill`, `/setblock`, `/fill`, `/clone` and more in a command line (button on the HUD + phone keyboard; `/` key on desktop). Asked by Sami.
- **Sami decided:** chat button + phone keyboard; first version = basics + world control; later mods can add commands and command files can run (phase 2); commands always on, no permission levels.
- **Areas / files I will touch:** new `src/commands.rs` (parser, registry, built-in commands), new `src/console.rs` (command line UI and history), one `add_plugins` line in `src/lib.rs`, the chat button and key in `src/controls.rs` (HUD) and `src/menu.rs` (hud_visible only if needed), `src/player.rs` only for what a command must change (position, speed), `docs/systems/commands.md`, `docs/architecture.md` (one line), `CHANGELOG.md`.
- **Dependencies / overlap checked:** C1 foggy horizon (horizon, blocks.wesl, stream fog only), C3 rivers (generate*), C3 optimization (nothing). No overlap. `src/lib.rs` main Update group is full (20 systems): commands go in their own plugin.
- **Branch:** `claude/commands`

## Phases

1. (this claim) Core + command line + built-ins: `/help`, `/tp`, `/kill`, `/time`, `/setblock`, `/fill`, `/clone`, `/seed`, `/say`, `/speed`, `/fly`, `/locate`.
2. Mods add commands (mod API export) and command files (`/run name`).
3. Effects commands (`/particle`, `/fog`, `/sky`, `/fov`) after C1's sky and fog work lands. Weather does not exist in the game yet.

## Acceptance checks

- [ ] A command typed on desktop runs and shows its result or a clear error
- [ ] Tests for the parser and each command's effect pass (`cargo test`)
- [ ] Phone keyboard: cannot be tested in the cloud, will say so

## Status

- Done: claimed.
- In progress: looking at input and the player/world APIs.

## Next steps (so anyone can continue)

- Start from the phase 1 plan.
