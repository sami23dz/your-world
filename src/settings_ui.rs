//! The settings screen (one tab per group of settings) and the editor for the
//! on-screen controls. Rows are built from `settings::DEFS`, so a new setting
//! needs one entry there and nothing here.

use bevy::{
    prelude::*,
    ui_widgets::Activate,
};

use crate::controls::Editing;
use crate::menu::{Active, Choice, Screen, Theme, button, label, panel, root};
use crate::settings::{DEFS, HudLayout, PIECE_NAMES, Settings, TABS, Tab};

/// The tab the settings screen is showing.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct OpenTab(pub Tab);

impl Default for OpenTab {
    fn default() -> Self {
        OpenTab(Tab::Video)
    }
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Tab(Tab),
    /// Row number in `DEFS` and the direction to step in.
    Step(usize, i32),
    EditLayout,
    ResetLayout,
    Smaller,
    Larger,
    Done,
}

/// The text showing the current value of a row in `DEFS`.
#[derive(Component)]
pub struct Value(usize);

/// The editor's hint line.
#[derive(Component)]
pub struct Hint;

pub fn spawn_settings(commands: &mut Commands, theme: &Theme, tab: Tab, settings: &Settings) {
    commands
        .spawn(root((JustifyContent::FlexStart, AlignItems::FlexEnd), UiRect::all(px(24))))
        .with_children(|root| {
            root.spawn(panel(theme, 8.0, UiRect::axes(px(20), px(16)))).with_children(|panel| {
                // Tabs on the left, the way back on the right.
                panel
                    .spawn(Node { width: percent(100), column_gap: px(8), ..default() })
                    .with_children(|bar| {
                        for (this, name) in TABS {
                            let mut tab_button = bar.spawn((button(theme, 110.0, 38.0), Press::Tab(this)));
                            if this == tab {
                                tab_button.insert(Active);
                            }
                            tab_button.with_child(label(theme, name, 18.0));
                        }
                        bar.spawn(Node { flex_grow: 1.0, ..default() });
                        bar.spawn((button(theme, 90.0, 38.0), Choice::Back)).with_child(label(theme, "Back", 18.0));
                    });
                for (index, def) in DEFS.iter().enumerate().filter(|(_, def)| def.tab == tab) {
                    panel
                        .spawn(Node {
                            width: percent(100),
                            align_items: AlignItems::Center,
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((label(theme, def.label, 17.0), Node { width: px(190), ..default() }));
                            row.spawn((button(theme, 36.0, 36.0), Press::Step(index, -1))).with_child(label(theme, "<", 18.0));
                            row.spawn(Node { width: px(110), justify_content: JustifyContent::Center, ..default() })
                                .with_child((label(theme, (def.text)((def.get)(settings)), 17.0), Value(index)));
                            row.spawn((button(theme, 36.0, 36.0), Press::Step(index, 1))).with_child(label(theme, ">", 18.0));
                        });
                }
                if tab == Tab::Controls {
                    panel.spawn(Node { column_gap: px(8), ..default() }).with_children(|row| {
                        row.spawn((button(theme, 230.0, 38.0), Press::EditLayout))
                            .with_child(label(theme, "Move and resize buttons", 16.0));
                        row.spawn((button(theme, 130.0, 38.0), Press::ResetLayout)).with_child(label(theme, "Reset layout", 16.0));
                    });
                }
            });
        });
}

/// A small bar at the top: the buttons it edits sit below it, never under it.
pub fn spawn_editor(commands: &mut Commands, theme: &Theme) {
    commands
        .spawn(root((JustifyContent::Center, AlignItems::FlexStart), UiRect::top(px(10))))
        .with_children(|root| {
            root.spawn(panel(theme, 0.0, UiRect::axes(px(12), px(8)))).with_children(|panel| {
                panel.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|row| {
                    row.spawn((label(theme, "Drag a control to move it", 15.0), Hint, Node { width: px(250), ..default() }));
                    row.spawn((button(theme, 36.0, 36.0), Press::Smaller)).with_child(label(theme, "-", 20.0));
                    row.spawn((button(theme, 36.0, 36.0), Press::Larger)).with_child(label(theme, "+", 20.0));
                    row.spawn((button(theme, 80.0, 36.0), Press::ResetLayout)).with_child(label(theme, "Reset", 16.0));
                    row.spawn((button(theme, 80.0, 36.0), Press::Done)).with_child(label(theme, "Done", 16.0));
                });
            });
        });
}

pub fn editing(screen: Res<Screen>) -> bool {
    *screen == Screen::EditHud
}

/// A settings or editor button was pressed.
pub fn press(
    event: On<Activate>,
    presses: Query<&Press>,
    mut settings: ResMut<Settings>,
    mut tab: ResMut<OpenTab>,
    mut screen: ResMut<Screen>,
    mut editing: ResMut<Editing>,
    window: Single<&Window>,
) {
    let Ok(press) = presses.get(event.entity) else { return };
    let screen_size = Vec2::new(window.width(), window.height());
    match *press {
        Press::Tab(next) => tab.0 = next,
        Press::Step(index, direction) => {
            let def = &DEFS[index];
            let next = ((def.get)(&settings) as i32 + direction).rem_euclid(def.count as i32) as usize;
            (def.set)(&mut settings, next);
        }
        Press::EditLayout => {
            *editing = Editing(None);
            *screen = Screen::EditHud;
        }
        Press::ResetLayout => {
            settings.layout = HudLayout::default();
            *editing = Editing(None);
        }
        Press::Smaller | Press::Larger => {
            if let Editing(Some(piece)) = *editing {
                let mut layout = settings.layout.clone();
                layout.resize(piece, if *press == Press::Larger { 1.1 } else { 1.0 / 1.1 }, screen_size);
                if layout != settings.layout {
                    settings.layout = layout;
                }
            }
        }
        Press::Done => {
            *editing = Editing(None);
            *screen = Screen::Settings;
        }
    }
}

/// Keeps each row's value text up to date.
pub fn refresh_values(settings: Res<Settings>, mut values: Query<(&Value, &mut Text)>) {
    if !settings.is_changed() {
        return;
    }
    for (Value(index), mut text) in &mut values {
        let def = &DEFS[*index];
        let now = (def.text)((def.get)(&settings));
        if text.0 != now {
            text.0 = now;
        }
    }
}

pub fn update_hint(editing: Res<Editing>, mut hint: Query<&mut Text, With<Hint>>) {
    for mut text in &mut hint {
        let now = match editing.0 {
            Some(piece) => format!("{}: drag to move, - and + to resize", PIECE_NAMES[piece]),
            None => "Drag a control to move it".to_string(),
        };
        if text.0 != now {
            text.0 = now;
        }
    }
}

/// Dragging in the editor: press a control to pick it up, then move it with the mouse or finger.
pub fn drag_controls(
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    mut settings: ResMut<Settings>,
    mut editing: ResMut<Editing>,
    mut grab: Local<Option<(usize, Vec2, Option<u64>)>>,
) {
    let screen = Vec2::new(window.width(), window.height());
    let start = touches
        .iter_just_pressed()
        .next()
        .map(|t| (t.position(), Some(t.id())))
        .or_else(|| mouse.just_pressed(MouseButton::Left).then(|| window.cursor_position().map(|p| (p, None))).flatten());
    if let Some((point, id)) = start
        && let Some(piece) = settings.layout.hit(point, screen)
    {
        // Pressing empty space keeps the selection, so the - and + buttons still work.
        *editing = Editing(Some(piece));
        *grab = Some((piece, settings.layout.center(piece, screen) - point, id));
    }
    let Some((piece, offset, id)) = *grab else { return };
    let point = match id {
        Some(id) => touches.get_pressed(id).map(|t| t.position()),
        None => mouse.pressed(MouseButton::Left).then(|| window.cursor_position()).flatten(),
    };
    let Some(point) = point else {
        *grab = None;
        return;
    };
    let mut layout = settings.layout.clone();
    layout.move_to(piece, point + offset, screen);
    if layout != settings.layout {
        settings.layout = layout;
    }
}
