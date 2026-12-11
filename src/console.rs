//! The command line: a "/" button (or the / key) opens a box at the top of the screen where a
//! command can be typed; Enter or Go runs it. The text box is Bevy's own, so the phone keyboard
//! comes up with it. Answers and mistakes show in the log, and the latest answer also shows for a
//! few seconds after the box closes.

use bevy::{
    input_focus::InputFocus,
    prelude::*,
    text::{EditableText, TextEdit},
    ui_widgets::{Activate, TextInput},
};

use crate::Blocks;
use crate::clock::Clock;
use crate::commands::{CommandRegistry, Env, MAX_SUGGESTIONS, Suggestion, execute, suggest};
use crate::menu::{Screen, Theme, button, label};
use crate::player::Player;
use crate::stream::Terrain;

/// Lines kept in the log, and shown at once.
const LOG_LINES: usize = 40;
const SHOWN_LINES: usize = 8;
const HISTORY: usize = 30;

#[derive(Resource, Default)]
pub struct ConsoleLog {
    lines: Vec<String>,
    history: Vec<String>,
    /// Which history entry Up/Down is on.
    recall: Option<usize>,
    /// The latest answer shows on the HUD until this many seconds of game time.
    toast_until: f64,
    run_asked: bool,
    /// Frames to wait before running a line typed with Enter: the box applies keystrokes after the keys are read.
    run_wait: u8,
    changed: bool,
    /// What the buttons under the box offer, and the text they were made for.
    suggestions: Vec<Suggestion>,
    suggested_for: Option<String>,
}

#[derive(Component)]
struct OpenButton;
#[derive(Component)]
struct Panel;
#[derive(Component)]
struct LogText;
#[derive(Component)]
struct Toast;
#[derive(Component)]
struct CommandBox;
/// One of the suggestion buttons under the box, and the text inside it.
#[derive(Component)]
struct Chip(usize);
#[derive(Component)]
struct ChipLabel(usize);
#[derive(Component, Clone, Copy, PartialEq)]
enum Control {
    Go,
    Close,
}

pub struct ConsolePlugin;

impl Plugin for ConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ConsoleLog>()
            .insert_resource(CommandRegistry::builtin())
            .add_systems(Startup, spawn)
            .add_observer(pressed)
            .add_systems(Update, (keys, run.run_if(asked), suggestions, sync).chain())
            .add_systems(Update, crate::controls::release_input.run_if(not(crate::menu::playing)));
    }
}

fn spawn(mut commands: Commands, theme: Res<Theme>) {
    commands.spawn((
        OpenButton,
        Visibility::Hidden,
        Node { position_type: PositionType::Absolute, right: px(12), top: px(12), ..default() },
        children![(button(&theme, 44.0, 44.0), Control::Go, OpenTag, children![label(&theme, "/", 22.0)])],
    ));
    commands.spawn((
        Toast,
        Visibility::Hidden,
        Text::default(),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        TextColor(theme.text),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, top: px(60), left: px(12), max_width: percent(70), ..default() },
    ));
    commands
        .spawn((
            Panel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                left: px(8),
                right: px(8),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::all(px(8)),
                border: UiRect::all(px(2)),
                ..default()
            },
            BackgroundColor(theme.panel),
            BorderColor::all(theme.edge),
        ))
        .with_children(|panel| {
            panel.spawn((
                LogText,
                Text::default(),
                TextFont { font_size: FontSize::Px(15.0), ..default() },
                TextColor(theme.text),
            ));
            panel.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.spawn((
                    CommandBox,
                    TextInput,
                    TextFont { font_size: FontSize::Px(18.0), ..default() },
                    TextColor(theme.text),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                    BorderColor::all(theme.edge),
                    Node { flex_grow: 1.0, height: px(38), padding: UiRect::axes(px(8), px(6)), border: UiRect::all(px(2)), ..default() },
                ));
                row.spawn((button(&theme, 60.0, 38.0), Control::Go)).with_child(label(&theme, "Go", 17.0));
                row.spawn((button(&theme, 44.0, 38.0), Control::Close)).with_child(label(&theme, "X", 17.0));
            });
            panel.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), ..default() }).with_children(|chips| {
                for i in 0..MAX_SUGGESTIONS {
                    chips
                        .spawn((button(&theme, 10.0, 34.0), Chip(i)))
                        .insert(Node {
                            display: Display::None,
                            min_width: px(44),
                            height: px(34),
                            padding: UiRect::horizontal(px(10)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(2)),
                            ..default()
                        })
                        .with_child((ChipLabel(i), label(&theme, "", 16.0)));
                }
            });
        });
}

/// Marks the "/" button that opens the box; the Go button inside the box has no tag.
#[derive(Component)]
struct OpenTag;

/// Opens, closes and runs, from the buttons.
fn pressed(
    event: On<Activate>,
    controls: Query<(&Control, Has<OpenTag>)>,
    chips: Query<&Chip>,
    mut input: Query<&mut EditableText, With<CommandBox>>,
    mut screen: ResMut<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut focus: ResMut<InputFocus>,
) {
    if let Ok(Chip(i)) = chips.get(event.entity) {
        if let (Some(suggestion), Ok(mut text)) = (log.suggestions.get(*i), input.single_mut()) {
            set_text(&mut text, &suggestion.line);
        }
        return;
    }
    let Ok((control, opens)) = controls.get(event.entity) else { return };
    match (control, opens) {
        (Control::Go, true) => {
            if *screen == Screen::Playing {
                *screen = Screen::Console;
            }
        }
        (Control::Go, false) => log.run_asked = true,
        (Control::Close, _) => {
            if *screen == Screen::Console {
                *screen = Screen::Playing;
                focus.clear();
            }
        }
    }
}

fn asked(log: Res<ConsoleLog>) -> bool {
    log.run_asked
}

/// The / key opens the box, Escape closes it, Enter runs, Up and Down recall earlier lines.
fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut focus: ResMut<InputFocus>,
    mut input: Query<(Entity, &mut EditableText), With<CommandBox>>,
) {
    let Ok((entity, mut text)) = input.single_mut() else { return };
    match *screen {
        Screen::Playing if keys.just_pressed(KeyCode::Slash) => {
            *screen = Screen::Console;
            text.clear();
            focus.set(entity, bevy::input_focus::FocusCause::Navigated);
            log.recall = None;
        }
        Screen::Console => {
            // The first frame after opening, make sure the box has the keyboard.
            if focus.get() != Some(entity) {
                focus.set(entity, bevy::input_focus::FocusCause::Navigated);
            }
            if keys.just_pressed(KeyCode::Escape) {
                *screen = Screen::Playing;
                focus.clear();
            } else if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
                log.run_wait = 2;
            } else if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowDown) {
                let up = keys.just_pressed(KeyCode::ArrowUp);
                let count = log.history.len();
                let next = match (log.recall, up) {
                    (None, true) if count > 0 => Some(count - 1),
                    (Some(i), true) => Some(i.saturating_sub(1)),
                    (Some(i), false) if i + 1 < count => Some(i + 1),
                    _ => None,
                };
                log.recall = next;
                let line = next.map(|i| log.history[i].clone()).unwrap_or_default();
                set_text(&mut text, &line);
            }
        }
        _ => {}
    }
}

/// Runs the line in the box.
fn run(
    time: Res<Time>,
    registry: Res<CommandRegistry>,
    blocks: Res<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut clock: ResMut<Clock>,
    mut player: Single<&mut Player>,
    mut outfit: ResMut<crate::outfit::Outfit>,
    mut objects: ResMut<crate::objects::Objects>,
    mut screen: ResMut<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut focus: ResMut<InputFocus>,
    mut input: Query<&mut EditableText, With<CommandBox>>,
) {
    log.run_asked = false;
    if *screen != Screen::Console {
        return;
    }
    let Ok(mut text) = input.single_mut() else { return };
    let line = text.value().to_string();
    let line = line.trim().to_string();
    if line.is_empty() {
        return;
    }
    log.recall = None;
    if log.history.last() != Some(&line) {
        log.history.push(line.clone());
        if log.history.len() > HISTORY {
            log.history.remove(0);
        }
    }
    let mut env = Env { terrain: &mut terrain, clock: &mut clock, player: &mut player, blocks: &blocks.0, outfit: &mut outfit, objects: &mut objects };
    let (reply, ok) = match execute(&registry, &line, &mut env) {
        Ok(text) => (text, true),
        Err(text) => (text, false),
    };
    log.lines.push(format!("> {line}"));
    log.lines.extend(reply.lines().map(|l| if ok { l.to_string() } else { format!("! {l}") }));
    let excess = log.lines.len().saturating_sub(LOG_LINES);
    log.lines.drain(..excess);
    log.changed = true;
    // A good answer closes the box and stays on screen for a while; a mistake keeps it open to fix.
    if ok {
        text.clear();
        log.toast_until = time.elapsed_secs_f64() + 4.0 + reply.lines().count() as f64 * 1.5;
        *screen = Screen::Playing;
        focus.clear();
    }
}

/// Puts a line in the box with the cursor at its end, keeping the box itself (replacing it left the text invisible).
fn set_text(text: &mut EditableText, line: &str) {
    text.editor_mut().set_text(line);
    text.queue_edit(TextEdit::TextEnd(false));
}

/// Keeps the suggestion buttons matched to what is in the box.
fn suggestions(
    screen: Res<Screen>,
    registry: Res<CommandRegistry>,
    blocks: Res<Blocks>,
    mut log: ResMut<ConsoleLog>,
    input: Query<&EditableText, With<CommandBox>>,
    mut chips: Query<(&Chip, &mut Node)>,
    mut labels: Query<(&ChipLabel, &mut Text)>,
) {
    if *screen != Screen::Console {
        return;
    }
    let Ok(text) = input.single() else { return };
    let now = text.value().to_string();
    if log.suggested_for.as_deref() == Some(now.as_str()) {
        return;
    }
    log.suggestions = suggest(&registry, &blocks.0, &now);
    log.suggested_for = Some(now);
    for (Chip(i), mut node) in &mut chips {
        node.display = if *i < log.suggestions.len() { Display::Flex } else { Display::None };
    }
    for (ChipLabel(i), mut text) in &mut labels {
        text.0 = log.suggestions.get(*i).map(|s| s.label.clone()).unwrap_or_default();
    }
}

/// Shows the right pieces for the screen and keeps the log text up to date.
fn sync(
    time: Res<Time>,
    screen: Res<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut open: Query<&mut Visibility, (With<OpenButton>, Without<Panel>, Without<Toast>)>,
    mut panel: Query<&mut Visibility, (With<Panel>, Without<OpenButton>, Without<Toast>)>,
    mut toast: Query<(&mut Visibility, &mut Text), (With<Toast>, Without<OpenButton>, Without<Panel>, Without<LogText>)>,
    mut log_text: Query<&mut Text, (With<LogText>, Without<Toast>)>,
) {
    if log.run_wait > 0 {
        log.run_wait -= 1;
        log.run_asked = log.run_wait == 0;
    }
    let want = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut open {
        v.set_if_neq(want(*screen == Screen::Playing));
    }
    for mut v in &mut panel {
        v.set_if_neq(want(*screen == Screen::Console));
    }
    let recent = log.lines.iter().rev().take_while(|l| !l.starts_with("> ")).count();
    let answer: Vec<&str> = log.lines.iter().rev().take(recent).rev().map(|l| l.as_str()).collect();
    for (mut v, mut text) in &mut toast {
        v.set_if_neq(want(*screen == Screen::Playing && time.elapsed_secs_f64() < log.toast_until && !answer.is_empty()));
        let now = answer.join("\n");
        if text.0 != now {
            text.0 = now;
        }
    }
    if log.changed {
        log.changed = false;
        let start = log.lines.len().saturating_sub(SHOWN_LINES);
        let shown = log.lines[start..].join("\n");
        for mut text in &mut log_text {
            text.0 = shown.clone();
        }
    }
}
