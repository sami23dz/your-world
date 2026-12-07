# Menu and settings

Code: `src/menu.rs` (menu, `Theme`, flyover), `src/settings.rs` (what the settings are, saved to `settings.txt`), `src/settings_ui.rs` (the settings screens and the button editor).

The game opens on a main menu (Play, Settings, Quit, a sharp-cornered black panel at the bottom left; buttons glow white on hover; version at the bottom right) over a slow flight around the world, with moving clouds and wind in the leaves. Play drops you where you left off, at the time you left. Settings has two tabs. **Video**: view distance, shadows (off, medium, high; the game lowers them by itself on a slow phone), field of view. **Controls**: look sensitivity, invert vertical, and "Move and resize buttons", an editor where you drag the touch buttons anywhere and resize them with - and +. Changes apply live and are saved to `settings.txt` next to the world save (bad values are clamped, never fatal). How the menus look lives in `menu::Theme` (looks only, no settings logic), ready to be opened to mods later.

Wind is a flutter in the leaf texture (leaves only; grass blocks stay still).
