# Commands

Code: `src/commands.rs` (parser, registry, built-in commands, tests), `src/console.rs` (the command line).

**Using it.** On a phone, tap the "/" button at the top right: a box opens at the top of the screen and the phone keyboard comes up (the text box is Bevy's own `TextInput`; it turns on the window's keyboard when focused). Type a command and tap Go or press Enter. On desktop press `/` to open, Enter to run, Escape or X to close, Up and Down to recall earlier lines. A good answer closes the box and stays on the HUD for a few seconds; a mistake stays in the box with the usage line so it can be fixed. While the box is open the player stands still (`Screen::Console`) and the world keeps running.

**Commands (phase 1).** `/help [command]`, `/pos`, `/tp x y z | x z | spawn`, `/kill` (back to spawn, flying and speed reset), `/time set|add|query|daylength`, `/setblock`, `/fill ... [replace block]`, `/clone`, `/seed`, `/say`, `/fly [on|off]`, `/speed <0.1-20|reset>`, `/locate <biome>`. Coordinates may be relative: `~` is "here", `~5` is five blocks away. `air` is a block name for removing. `/fill` and `/clone` stop at 32,768 blocks, and skip cells in chunks that are not loaded yet (they say how many).

**Suggestions.** Under the box, buttons offer what fits the text: command names (all of them when the box is empty), then the next word for `/time`, `/setblock`, `/fill`, `/locate`, `/tp`, `/fly`, `/speed`, `/help` (block names, times, biomes). Tapping one puts it in the box with a space after it. Coordinates are not suggested. Code: `suggest` in `commands.rs` (tested), the button row in `console.rs`.

**Adding a command (Rust).** `CommandRegistry::add(name, usage, help, |env, args| Ok(text))`. A command gets `Env` (terrain, clock, player, block list) and the words after its name, and returns `Ok(text)` or `Err(what to fix)`; the usage line is added to errors. A command with the same name replaces the older one, so a mod can override a built-in. Tests build a `Game` with `Terrain::new` and a few empty chunks (see `commands::tests`), so a new command is tested without running the game.

**Not done yet.**
- Mods adding commands from WebAssembly (a `command` export and a `game` import to register it), and command files (`/run name`: a text file of commands, one per line) so things can be built without mods.
- Effect commands: `/particle`, `/fog`, `/sky`, `/fov` (after the sky and fog work settles). No weather exists in the game yet, so there is no `/weather`.
- Suggestions for the words of mod-added commands (`choices` in `commands.rs` is a fixed table for the built-ins).
- Phone keyboard: not tested on a real phone (the cloud has none). If the keyboard does not appear on Android, the fallback is an on-screen command builder.

**Limits.** Commands are always on; there are no permission levels. Coordinates must be within 30,000,000 of the middle. Words like `Noon` or `Spawn` work in any case (`/say` keeps its text as typed). `/setblock`, `/fill` and `/clone` lift you to the first free spot if a block lands on you. A command that fails keeps its text in the box. `/locate` searches up to 3,000 blocks in coarse steps, so a small biome patch can be missed.
