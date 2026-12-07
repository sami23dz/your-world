//! The Worlds screens: the list (Play opens it), the New world form and the Edit world form.
//! Both forms have tabs (World, Mods, Game), so a new group of options is one more tab.

use bevy::{
    input_focus::{InputFocus, tab_navigation::TabIndex},
    prelude::*,
    text::EditableText,
    ui_widgets::{Activate, TextInput},
};

use crate::menu::{Active, Choice, Screen, Theme, button, label, panel, root};
use crate::package::{self, Manifest};
use crate::player::PendingWorld;
use crate::save;
use crate::worlds::{self, MAX_NAME, Mode, WorldInfo};

const PER_PAGE: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FormTab {
    #[default]
    World,
    Mods,
    Game,
}

pub const FORM_TABS: [(FormTab, &str); 3] = [(FormTab::World, "World"), (FormTab::Mods, "Mods"), (FormTab::Game, "Game")];

/// Everything the Worlds screens remember. `rev` changes whenever a screen must be rebuilt.
#[derive(Resource, Default)]
pub struct WorldsUi {
    pub rev: u32,
    list: Vec<WorldInfo>,
    page: usize,
    selected: Option<String>,
    tab: FormTab,
    mods: Vec<Manifest>,
    mod_page: usize,
    /// The world being edited; `None` while making a new one.
    editing: Option<String>,
    name: String,
    seed: String,
    mode: Mode,
    off: Vec<String>,
    confirm_delete: bool,
    note: String,
}

impl WorldsUi {
    /// Reads the worlds from disk and keeps the selection valid.
    pub fn open_list(&mut self, select: Option<String>) {
        self.list = worlds::list(&save::folder());
        let wanted = select.or_else(|| self.selected.clone());
        let at = wanted.as_ref().and_then(|id| self.list.iter().position(|w| &w.id == id)).unwrap_or(0);
        self.selected = self.list.get(at).map(|w| w.id.clone());
        self.page = at / PER_PAGE;
        self.confirm_delete = false;
        self.note.clear();
        self.rev += 1;
    }

    pub fn open_form(&mut self, editing: Option<WorldInfo>) {
        self.mods = package::available(&save::folder().join("mods"));
        self.mod_page = 0;
        self.tab = FormTab::World;
        self.confirm_delete = false;
        self.note.clear();
        match editing {
            Some(info) => {
                self.editing = Some(info.id);
                self.name = info.name;
                self.seed = info.seed.to_string();
                self.mode = info.mode;
                self.off = info.off;
            }
            None => {
                self.editing = None;
                self.name = worlds::DEFAULT_NAME.into();
                self.seed.clear();
                self.mode = Mode::default();
                self.off.clear();
            }
        }
        self.rev += 1;
    }

    fn pages(&self, count: usize) -> usize {
        count.div_ceil(PER_PAGE).max(1)
    }
}

#[derive(Component, Clone, PartialEq, Debug)]
pub enum Act {
    Play,
    New,
    Edit,
    Page(i32),
    Select(String),
    Tab(FormTab),
    ModToggle(String),
    ModPage(i32),
    Mode(i32),
    Create,
    Save,
    Duplicate,
    Delete,
    Cancel,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Field {
    Name,
    Seed,
}

/// "5 min ago", for the list.
fn ago(then: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let s = now.saturating_sub(then);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}

fn small(theme: &Theme, text: impl Into<String>) -> impl Bundle {
    (
        Text::new(text),
        TextFont { font_size: FontSize::Px(13.0), ..default() },
        TextColor(theme.text.with_alpha(0.65)),
    )
}

fn field(theme: &Theme, kind: Field, text: &str, width: f32) -> impl Bundle {
    let mut input = EditableText::new(text);
    input.max_characters = Some(if kind == Field::Name { MAX_NAME } else { 18 });
    (
        Node {
            width: px(width),
            height: px(40),
            padding: UiRect::axes(px(10), px(6)),
            border: UiRect::all(px(2)),
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(theme.button),
        BorderColor::all(theme.edge),
        TextInput,
        TabIndex(0),
        input,
        TextFont { font_size: FontSize::Px(18.0), ..default() },
        TextColor(theme.text),
        kind,
    )
}

fn pager(parent: &mut ChildSpawnerCommands, theme: &Theme, page: usize, pages: usize, make: impl Fn(i32) -> Act) {
    if pages < 2 {
        return;
    }
    parent.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|row| {
        row.spawn((button(theme, 36.0, 36.0), make(-1))).with_child(label(theme, "<", 18.0));
        row.spawn(label(theme, format!("Page {} of {pages}", page + 1), 15.0));
        row.spawn((button(theme, 36.0, 36.0), make(1))).with_child(label(theme, ">", 18.0));
    });
}

pub fn spawn_list(commands: &mut Commands, theme: &Theme, ui: &WorldsUi) {
    commands.spawn(root((JustifyContent::Center, AlignItems::Center), UiRect::all(px(24)))).with_children(|root| {
        root.spawn(panel(theme, 8.0, UiRect::axes(px(20), px(16)))).with_children(|panel| {
            panel.spawn(Node { width: px(540), align_items: AlignItems::Center, ..default() }).with_children(|bar| {
                bar.spawn(label(theme, "Worlds", 30.0));
                bar.spawn(Node { flex_grow: 1.0, ..default() });
                bar.spawn((button(theme, 90.0, 38.0), Choice::Back)).with_child(label(theme, "Back", 18.0));
            });
            if ui.list.is_empty() {
                panel.spawn(label(theme, "No worlds yet. Make one with New world.", 17.0));
            }
            for world in ui.list.iter().skip(ui.page * PER_PAGE).take(PER_PAGE) {
                let mut row = panel.spawn((button(theme, 540.0, 58.0), Act::Select(world.id.clone())));
                if ui.selected.as_ref() == Some(&world.id) {
                    row.insert(Active);
                }
                row.with_children(|b| {
                    b.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        width: percent(100),
                        padding: UiRect::horizontal(px(14)),
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(label(theme, world.name.clone(), 20.0));
                        c.spawn(small(theme, format!("Seed {}  -  {}  -  played {}", world.seed, world.mode.name(), ago(world.played))));
                    });
                });
            }
            pager(panel, theme, ui.page, ui.pages(ui.list.len()), Act::Page);
            panel.spawn(Node { column_gap: px(8), margin: UiRect::top(px(6)), ..default() }).with_children(|row| {
                row.spawn((button(theme, 170.0, 44.0), Act::Play)).with_child(label(theme, "Play", 20.0));
                row.spawn((button(theme, 170.0, 44.0), Act::Edit)).with_child(label(theme, "Edit", 20.0));
                row.spawn((button(theme, 190.0, 44.0), Act::New)).with_child(label(theme, "New world", 20.0));
            });
        });
    });
}

/// The New world and Edit world form.
pub fn spawn_form(commands: &mut Commands, theme: &Theme, ui: &WorldsUi) {
    let editing = ui.editing.is_some();
    commands.spawn(root((JustifyContent::Center, AlignItems::Center), UiRect::all(px(24)))).with_children(|root| {
        root.spawn(panel(theme, 10.0, UiRect::axes(px(20), px(16)))).with_children(|panel| {
            panel.spawn(Node { width: px(560), align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|bar| {
                for (tab, name) in FORM_TABS {
                    let mut b = bar.spawn((button(theme, 100.0, 38.0), Act::Tab(tab)));
                    if tab == ui.tab {
                        b.insert(Active);
                    }
                    b.with_child(label(theme, name, 18.0));
                }
                bar.spawn(Node { flex_grow: 1.0, ..default() });
                bar.spawn((button(theme, 90.0, 38.0), Act::Cancel)).with_child(label(theme, "Back", 18.0));
            });
            panel.spawn((label(theme, if editing { "Edit world" } else { "New world" }, 24.0), Node { margin: UiRect::top(px(6)), ..default() }));
            match ui.tab {
                FormTab::World => {
                    panel.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|row| {
                        row.spawn((label(theme, "Name", 18.0), Node { width: px(80), ..default() }));
                        row.spawn(field(theme, Field::Name, &ui.name, 340.0));
                    });
                    panel.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|row| {
                        row.spawn((label(theme, "Seed", 18.0), Node { width: px(80), ..default() }));
                        if editing {
                            row.spawn(label(theme, ui.seed.clone(), 18.0));
                        } else {
                            row.spawn(field(theme, Field::Seed, &ui.seed, 340.0));
                        }
                    });
                    panel.spawn(small(
                        theme,
                        if editing { "The seed of a world cannot change." } else { "Leave the seed empty for a random world. A word works too." },
                    ));
                }
                FormTab::Mods => {
                    panel.spawn(label(theme, "Base game  -  always on", 17.0));
                    if ui.mods.is_empty() {
                        panel.spawn(small(theme, "No mods installed. Mod folders go in the mods folder next to your saves."));
                    }
                    for m in ui.mods.iter().skip(ui.mod_page * PER_PAGE).take(PER_PAGE) {
                        let on = !ui.off.contains(&m.id);
                        let mut row = panel.spawn((button(theme, 520.0, 46.0), Act::ModToggle(m.id.clone())));
                        if on {
                            row.insert(Active);
                        }
                        row.with_child(label(theme, format!("{}  {}  {}", if on { "ON " } else { "OFF" }, m.name, m.version), 17.0));
                    }
                    pager(panel, theme, ui.mod_page, ui.pages(ui.mods.len()), Act::ModPage);
                }
                FormTab::Game => {
                    panel.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|row| {
                        row.spawn((label(theme, "Game mode", 18.0), Node { width: px(130), ..default() }));
                        row.spawn((button(theme, 36.0, 36.0), Act::Mode(-1))).with_child(label(theme, "<", 18.0));
                        row.spawn(Node { width: px(120), justify_content: JustifyContent::Center, ..default() })
                            .with_child(label(theme, ui.mode.name(), 18.0));
                        row.spawn((button(theme, 36.0, 36.0), Act::Mode(1))).with_child(label(theme, ">", 18.0));
                    });
                    panel.spawn(small(theme, "Survival and hardcore are not in the game yet. This only remembers your choice."));
                }
            }
            if !ui.note.is_empty() {
                panel.spawn(small(theme, ui.note.clone()));
            }
            panel.spawn(Node { column_gap: px(8), margin: UiRect::top(px(6)), ..default() }).with_children(|row| {
                if editing {
                    row.spawn((button(theme, 130.0, 44.0), Act::Save)).with_child(label(theme, "Save", 20.0));
                    row.spawn((button(theme, 150.0, 44.0), Act::Duplicate)).with_child(label(theme, "Duplicate", 20.0));
                    let text = if ui.confirm_delete { "Tap again to delete" } else { "Delete" };
                    let width = if ui.confirm_delete { 250.0 } else { 150.0 };
                    row.spawn((button(theme, width, 44.0), Act::Delete)).with_child(label(theme, text, 20.0));
                } else {
                    row.spawn((button(theme, 220.0, 44.0), Act::Create)).with_child(label(theme, "Create world", 20.0));
                }
            });
        });
    });
}

/// Copies what was typed into the form, so a tab change or a rebuild never loses it.
pub fn sync_drafts(mut ui: ResMut<WorldsUi>, fields: Query<(&Field, &EditableText)>) {
    for (field, text) in &fields {
        let value = text.value().to_string();
        let slot = match field {
            Field::Name => &mut ui.name,
            Field::Seed => &mut ui.seed,
        };
        if *slot != value {
            *slot = value;
        }
    }
}

/// A Worlds button was pressed.
pub fn press(
    event: On<Activate>,
    acts: Query<&Act>,
    mut ui: ResMut<WorldsUi>,
    mut screen: ResMut<Screen>,
    mut pending: ResMut<PendingWorld>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok(act) = acts.get(event.entity) else { return };
    let base = save::folder();
    focus.clear();
    if *act != Act::Delete {
        ui.confirm_delete = false;
    }
    match act.clone() {
        Act::Select(id) => {
            ui.selected = Some(id);
            ui.rev += 1;
        }
        Act::Page(d) => {
            ui.page = (ui.page as i32 + d).clamp(0, ui.pages(ui.list.len()) as i32 - 1) as usize;
            ui.rev += 1;
        }
        Act::Play => {
            if let Some(id) = ui.selected.clone() {
                pending.0 = Some((id, true));
            }
        }
        Act::New => {
            ui.open_form(None);
            *screen = Screen::NewWorld;
        }
        Act::Edit => {
            if let Some(info) = ui.selected.as_ref().and_then(|id| worlds::read(&base, id)) {
                ui.open_form(Some(info));
                *screen = Screen::EditWorld;
            }
        }
        Act::Tab(tab) => {
            ui.tab = tab;
            ui.rev += 1;
        }
        Act::ModToggle(id) => {
            if let Some(at) = ui.off.iter().position(|x| *x == id) {
                ui.off.remove(at);
            } else {
                ui.off.push(id);
            }
            ui.rev += 1;
        }
        Act::ModPage(d) => {
            ui.mod_page = (ui.mod_page as i32 + d).clamp(0, ui.pages(ui.mods.len()) as i32 - 1) as usize;
            ui.rev += 1;
        }
        Act::Mode(d) => {
            ui.mode = ui.mode.step(d);
            ui.rev += 1;
        }
        Act::Create => match worlds::create(&base, &ui.name, &ui.seed, ui.mode, &ui.off) {
            Ok(info) => pending.0 = Some((info.id, true)),
            Err(error) => {
                ui.note = format!("Could not create the world: {error}");
                ui.rev += 1;
            }
        },
        Act::Save => {
            let Some(id) = ui.editing.clone() else { return };
            match worlds::update(&base, &id, &ui.name, ui.mode, &ui.off) {
                Ok(()) => {
                    ui.open_list(Some(id));
                    *screen = Screen::Worlds;
                }
                Err(error) => {
                    ui.note = format!("Could not save: {error}");
                    ui.rev += 1;
                }
            }
        }
        Act::Duplicate => {
            let Some(id) = ui.editing.clone() else { return };
            match worlds::duplicate(&base, &id) {
                Ok(copy) => {
                    ui.open_list(Some(copy.id));
                    *screen = Screen::Worlds;
                }
                Err(error) => {
                    ui.note = format!("Could not duplicate: {error}");
                    ui.rev += 1;
                }
            }
        }
        Act::Delete => {
            let Some(id) = ui.editing.clone() else { return };
            if !ui.confirm_delete {
                ui.confirm_delete = true;
                ui.rev += 1;
                return;
            }
            match worlds::delete(&base, &id) {
                Ok(()) => {
                    ui.selected = None;
                    ui.open_list(None);
                    *screen = Screen::Worlds;
                }
                Err(error) => {
                    ui.note = format!("Could not delete: {error}");
                    ui.confirm_delete = false;
                    ui.rev += 1;
                }
            }
        }
        Act::Cancel => {
            let back = ui.editing.clone();
            ui.open_list(back);
            *screen = Screen::Worlds;
        }
    }
}

/// For looking at the screens without clicking: `YW_SCREEN=worlds|new|edit`.
pub fn dev_screen(mut ui: ResMut<WorldsUi>, mut screen: ResMut<Screen>) {
    let Ok(which) = std::env::var("YW_SCREEN") else { return };
    ui.open_list(None);
    match which.as_str() {
        "worlds" => *screen = Screen::Worlds,
        "new" => {
            ui.open_form(None);
            *screen = Screen::NewWorld;
        }
        "edit" => {
            let info = ui.list.first().cloned();
            ui.open_form(info);
            *screen = Screen::EditWorld;
        }
        _ => {}
    }
}
