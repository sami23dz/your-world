# Menu and settings

Code: `src/menu.rs` (menu, `Theme`, flyover), `src/settings.rs` (what the settings are, saved to `settings.txt`), `src/settings_ui.rs` (the settings screens and the button editor), `src/worlds_ui.rs` (the Worlds screens), `src/worlds.rs` (the worlds on disk).

The game opens on a main menu (Play, Settings, Quit, a sharp-cornered black panel at the bottom left; buttons glow white on hover; version at the bottom right) over a slow flight around the world, with moving clouds and wind in the leaves. **Play opens the Worlds list** (below). Settings has two tabs. **Video**: view distance, shadows (off, medium, high; the game lowers them by itself on a slow phone), field of view, **leaves** (See-through or Solid). **Controls**: look sensitivity, invert vertical, and "Move and resize buttons", an editor where you drag the touch buttons anywhere and resize them with - and +. Changes apply live and are saved to `settings.txt` next to the world save (bad values are clamped, never fatal; a change made just before the app is closed or put away is still written). A layout made on a bigger screen is pulled back inside the window when drawn (the saved numbers are not changed). While the console, a menu or the editor is open, held buttons and the stick are let go. How the menus look lives in `menu::Theme` (looks only, no settings logic), ready to be opened to mods later.

Wind is a flutter in the leaf texture (leaves only; grass blocks stay still).

## Worlds screens

Play opens a list of worlds (name, seed, game mode, when it was played; the world played last is first, 4 per page). **Play** loads the selected world and drops you where you left off, at the time you left. **Edit** and **New world** open a form with three tabs, built so a new group of options is one more entry in `FORM_TABS`:

- **World:** name (24 characters at most) and seed. The seed box takes a number, any word (a word always gives the same world) or nothing (random). A world's seed cannot change after it is made.
- **Mods:** the mods found in the mods folder, each with an ON/OFF switch for this world only. The base game is always on.
- **Game:** game mode (Creative, Survival, Hardcore). Only recorded for now: those modes do not exist yet.

Edit has **Save** (rename, mods, mode), **Duplicate** (copies the whole save as "<name> copy") and **Delete** (asks "Tap again to delete"). Create makes the world and starts playing it.

Typing: the name and seed boxes are Bevy `TextInput` widgets and need `TabIndex(0)` to take focus when tapped. Typing was checked on desktop only; **the Android soft keyboard has not been tried**. The default name and an empty seed mean a world can still be made if the keyboard does not appear.

The menu flight shows the world played last. Playing another world swaps everything (`player::load_world`, see `architecture.md`), including that world's own mod list.

Not there yet: a way back to the menu from inside a world (there is no pause menu), so changing world means restarting the app.

**Leaves setting (`solid_leaves`, default See-through).** Solid makes every leaf block a solid block for the mesher (`Area.solid_leaves`, set from `Terrain`): it is drawn with the hole-free picture in the opaque part (no alpha cut-out), and it hides faces behind it, so there are no faces between two leaf blocks or between a leaf and another block. Switching it redraws the loaded chunks a few per frame (`Terrain::set_solid_leaves` queues them like flowing water). Measured with `vertex_count` (`YW_SOLID=1`, `YW_AT=chunk_x,chunk_z`): around the spawn forest 5,701 against 4,216 vertices per chunk (26% fewer); in treeless land almost no change. Not measured: frame rate on a phone. The far land already draws leaves without holes. Screenshots: `docs/screenshots/c1-solid-leaves/`.

**Info screen (`src/info.rs`, setting `info`: Basic / Full / Off, default Basic).** Basic is the old two lines at the top left. Full is a Minecraft-style F3 panel with a dark backing: left column = game version, FPS and frame ms, exact XYZ, block, chunk and position in the chunk, facing (North is -Z, East is +X) with heading degrees and pitch, biome, 24-hour time of day, movement state (flying / walking / crouching / in the air), and the block looked at within reach; right column (top right, under the buttons) = seed, view distance, shadows, Leaves, chunks loaded and drawn, chunks being made and drawn up, object count and the GPU name and backend (`RenderAdapterInfo`). Off hides both. Change it with the "i" button next to "/" (cycles), the F3 key, or the Video row "Info screen"; all three write `Settings.info`, which is saved as `info=`. The text is rebuilt twice a second (at once on a change); the wording is built by `Facts::left/right`, which has unit tests. Not checked on a real phone: how the Full panel fits a small screen with the touch controls.
