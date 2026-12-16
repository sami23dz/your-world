//! The chat. The "Chat" button (or the T key, or the / key) opens a panel with the message log
//! and a line to type in. Plain text is a chat message; text that starts with "/" is a command.
//! Recent messages also show over the game for a few seconds and then fade out.
//!
//! Typing: on a phone the game draws its own keyboard (`keyboard.rs`), because the phone's
//! keyboard does not reliably send letters to the game. The "Keys" button switches between that
//! and the phone's keyboard. On a computer the physical keyboard types into the line.

use bevy::{
    input_focus::InputFocus,
    prelude::*,
    text::{EditableText, TextEdit},
    ui_widgets::{Activate, TextInput},
};

use crate::Blocks;
use crate::clock::Clock;
use crate::commands::{CommandRegistry, Env, MAX_SUGGESTIONS, Suggestion, execute, suggest};
use crate::keyboard::{self, Key, KeyLabel};
use crate::menu::{Screen, Theme, button, label};
use crate::player::Player;
use crate::stream::Terrain;

/// Lines kept in the log.
const LOG_LINES: usize = 60;
/// Lines the panel shows: fewer while the on-screen keyboard takes up room.
const PANEL_LINES: usize = 7;
const PANEL_LINES_WITH_KEYBOARD: usize = 3;
/// Lines shown over the game, how long they stay, and how long they take to fade.
const RECENT_LINES: usize = 6;
const RECENT_SECS: f64 = 8.0;
const FADE_SECS: f64 = 2.5;
const HISTORY: usize = 30;

/// Sent when the player posts a chat message. Nothing reads it yet; mods will.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct ChatMessage {
    pub text: String,
}

/// What a line in the log is, which sets its colour.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Command,
    Reply,
    Error,
    Chat,
}

struct Line {
    kind: Kind,
    text: String,
    /// Game seconds when it was written.
    at: f64,
}

#[derive(Resource, Default)]
pub struct ConsoleLog {
    lines: Vec<Line>,
    history: Vec<String>,
    /// Which history entry Up/Down is on.
    recall: Option<usize>,
    run_asked: bool,
    /// Frames to wait before running a line typed with Enter: the box applies keystrokes after the keys are read.
    run_wait: u8,
    changed: bool,
    /// What the buttons under the line offer, and the text they were made for.
    suggestions: Vec<Suggestion>,
    suggested_for: Option<String>,
    /// The game's own keyboard is on (otherwise the phone's, or a computer's).
    osk: bool,
    /// The next letter is a capital.
    shift: bool,
    /// Frames left in which a "/" typed to open the chat is kept as the first character.
    slash_frames: u8,
    started: bool,
}

#[derive(Component)]
struct OpenButton;
#[derive(Component)]
struct Panel;
/// One line of the panel's log.
#[derive(Component)]
struct LogLine(usize);
/// The lines over the game, and one of them.
#[derive(Component)]
struct Recent;
#[derive(Component)]
struct RecentLine(usize);
#[derive(Component)]
struct CommandBox;
#[derive(Component)]
struct Osk;
/// The row of suggestion buttons: it keeps one row's height so the keys below never jump.
#[derive(Component)]
struct ChipRow;
/// One of the suggestion buttons under the line, and the text inside it.
#[derive(Component)]
struct Chip(usize);
#[derive(Component)]
struct ChipLabel(usize);
#[derive(Component, Clone, Copy, PartialEq)]
enum Control {
    Open,
    Send,
    Keys,
    Close,
}

pub struct ConsolePlugin;

impl Plugin for ConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ConsoleLog>()
            .add_message::<ChatMessage>()
            .insert_resource(CommandRegistry::builtin())
            .add_systems(Startup, spawn)
            .add_observer(pressed)
            .add_systems(Update, (shortcuts, run.run_if(asked), suggestions, sync, key_labels).chain())
            .add_systems(Update, crate::controls::release_input.run_if(not(crate::menu::playing)));
    }
}

fn spawn(mut commands: Commands, theme: Res<Theme>, mut log: ResMut<ConsoleLog>) {
    // The game's own keyboard is the default on a phone; YW_OSK shows it on a computer too.
    log.osk = cfg!(target_os = "android") || std::env::var("YW_OSK").is_ok();
    commands.spawn((
        OpenButton,
        Visibility::Hidden,
        Node { position_type: PositionType::Absolute, right: px(12), top: px(12), ..default() },
        children![(button(&theme, 64.0, 44.0), Control::Open, children![label(&theme, "Chat", 18.0)])],
    ));
    commands
        .spawn((
            Recent,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                left: percent(32),
                right: percent(32),
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|recent| {
            for i in 0..RECENT_LINES {
                recent.spawn((
                    RecentLine(i),
                    Text::default(),
                    TextFont { font_size: FontSize::Px(16.0), ..default() },
                    TextColor(theme.text),
                    TextShadow::default(),
                ));
            }
        });
    commands
        .spawn((
            Panel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                top: px(6),
                left: px(6),
                right: px(6),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::all(px(6)),
                border: UiRect::all(px(2)),
                ..default()
            },
            BackgroundColor(theme.panel.with_alpha(0.85)),
            BorderColor::all(theme.edge),
        ))
        .with_children(|panel| {
            panel.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|log| {
                for i in 0..PANEL_LINES {
                    log.spawn((
                        LogLine(i),
                        Text::default(),
                        TextFont { font_size: FontSize::Px(15.0), ..default() },
                        TextColor(theme.text),
                    ));
                }
            });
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
                row.spawn((button(&theme, 64.0, 38.0), Control::Send)).with_child(label(&theme, "Send", 17.0));
                row.spawn((button(&theme, 64.0, 38.0), Control::Keys)).with_child(label(&theme, "Keys", 17.0));
                row.spawn((button(&theme, 44.0, 38.0), Control::Close)).with_child(label(&theme, "X", 17.0));
            });
            panel.spawn((ChipRow, Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(4), min_height: px(32), overflow: Overflow::clip(), ..default() })).with_children(|chips| {
                for i in 0..MAX_SUGGESTIONS {
                    chips
                        .spawn((button(&theme, 10.0, 32.0), Chip(i)))
                        .insert(Node {
                            display: Display::None,
                            min_width: px(44),
                            height: px(32),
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
    // The game's keyboard sits at the bottom of the screen on its own, so the keys never move
    // when the log or the suggestions change.
    commands
        .spawn((
            Osk,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(6),
                left: px(6),
                right: px(6),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::all(px(6)),
                border: UiRect::all(px(2)),
                ..default()
            },
            BackgroundColor(theme.panel.with_alpha(0.85)),
            BorderColor::all(theme.edge),
        ))
        .with_children(|keys| keyboard::fill(keys, &theme));
}

/// What a line typed in the chat means.
#[derive(Debug, PartialEq)]
enum Sent<'a> {
    Nothing,
    Command(&'a str),
    Chat(&'a str),
}

fn classify(line: &str) -> Sent<'_> {
    let line = line.trim();
    if line.is_empty() || line == "/" {
        Sent::Nothing
    } else if line.starts_with('/') {
        Sent::Command(line)
    } else {
        Sent::Chat(line)
    }
}

/// Buttons: open, close, send, switch keyboards, the keys, and the suggestions.
fn pressed(
    event: On<Activate>,
    controls: Query<&Control>,
    chips: Query<&Chip>,
    keys: Query<&Key>,
    mut input: Query<&mut EditableText, With<CommandBox>>,
    mut screen: ResMut<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut focus: ResMut<InputFocus>,
) {
    if let Ok(Chip(i)) = chips.get(event.entity) {
        if let (Some(suggestion), Ok(mut text)) = (log.suggestions.get(*i), input.single_mut()) {
            let line = if suggestion.line.starts_with('/') { suggestion.line.clone() } else { format!("/{}", suggestion.line) };
            set_text(&mut text, &line);
        }
        return;
    }
    if let Ok(key) = keys.get(event.entity) {
        if *screen != Screen::Console {
            return;
        }
        match key {
            Key::Send => log.run_asked = true,
            Key::Shift => log.shift = !log.shift,
            _ => {
                if let Ok(mut text) = input.single_mut() {
                    let now = keyboard::press(&text.value().to_string(), key, log.shift);
                    set_text(&mut text, &now);
                }
                if keyboard::uses_shift(key) {
                    log.shift = false;
                }
            }
        }
        return;
    }
    let Ok(control) = controls.get(event.entity) else { return };
    match control {
        Control::Open => {
            if *screen == Screen::Playing {
                *screen = Screen::Console;
            }
        }
        Control::Send => log.run_asked = true,
        Control::Keys => log.osk = !log.osk,
        Control::Close => {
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

/// Keys: T opens the chat and / opens it with a slash, Escape closes it, Enter sends, Up and Down
/// recall earlier lines. The box takes the phone's or computer's keyboard unless the game's own is on.
fn shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut focus: ResMut<InputFocus>,
    mut input: Query<(Entity, &mut EditableText), With<CommandBox>>,
) {
    let Ok((entity, mut text)) = input.single_mut() else { return };
    // For screenshots: YW_CHAT=text opens the chat with that text in the line.
    if !log.started {
        log.started = true;
        if let Ok(line) = std::env::var("YW_CHAT")
            && *screen == Screen::Playing
        {
            *screen = Screen::Console;
            set_text(&mut text, &line);
        }
    }
    match *screen {
        Screen::Playing if keys.just_pressed(KeyCode::Slash) || keys.just_pressed(KeyCode::KeyT) => {
            *screen = Screen::Console;
            text.clear();
            log.recall = None;
            if keys.just_pressed(KeyCode::Slash) {
                set_text(&mut text, "/");
                log.slash_frames = 3;
            }
        }
        Screen::Console => {
            if log.osk {
                if focus.get() == Some(entity) {
                    focus.clear();
                }
            } else if focus.get() != Some(entity) {
                focus.set(entity, bevy::input_focus::FocusCause::Navigated);
            }
            // The keystroke that opened the chat can land in the line too: keep a single slash.
            if log.slash_frames > 0 {
                log.slash_frames -= 1;
                match text.value().to_string().as_str() {
                    "" | "//" => set_text(&mut text, "/"),
                    _ => {}
                }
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

fn say(log: &mut ConsoleLog, kind: Kind, text: String, now: f64) {
    log.lines.push(Line { kind, text, at: now });
    let excess = log.lines.len().saturating_sub(LOG_LINES);
    log.lines.drain(..excess);
    log.changed = true;
}

/// Sends the line in the box: a command runs, anything else is a chat message.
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
    mut chat: MessageWriter<ChatMessage>,
    mut input: Query<&mut EditableText, With<CommandBox>>,
) {
    log.run_asked = false;
    if *screen != Screen::Console {
        return;
    }
    let Ok(mut text) = input.single_mut() else { return };
    let line = text.value().to_string().trim().to_string();
    let now = time.elapsed_secs_f64();
    let sent = classify(&line);
    if sent == Sent::Nothing {
        return;
    }
    log.recall = None;
    if log.history.last() != Some(&line) {
        log.history.push(line.clone());
        if log.history.len() > HISTORY {
            log.history.remove(0);
        }
    }
    match sent {
        Sent::Chat(message) => {
            say(&mut log, Kind::Chat, format!("You: {message}"), now);
            chat.write(ChatMessage { text: message.to_string() });
        }
        Sent::Command(command) => {
            let mut env = Env { terrain: &mut terrain, clock: &mut clock, player: &mut player, blocks: &blocks.0, outfit: &mut outfit, objects: &mut objects };
            let (reply, ok) = match execute(&registry, command, &mut env) {
                Ok(text) => (text, true),
                Err(text) => (text, false),
            };
            say(&mut log, Kind::Command, command.to_string(), now);
            for l in reply.lines() {
                say(&mut log, if ok { Kind::Reply } else { Kind::Error }, l.to_string(), now);
            }
            // A mistake keeps the chat open to fix it.
            if !ok {
                return;
            }
        }
        Sent::Nothing => return,
    }
    text.clear();
    *screen = Screen::Playing;
    focus.clear();
}

/// Puts a line in the box with the cursor at its end, keeping the box itself (replacing it left the text invisible).
fn set_text(text: &mut EditableText, line: &str) {
    text.editor_mut().set_text(line);
    text.queue_edit(TextEdit::TextEnd(false));
}

/// Keeps the suggestion buttons matched to what is in the box: command names and words, but only
/// for a command (a line that is empty or starts with "/"), not for a chat message.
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
    log.suggestions = if now.is_empty() || now.starts_with('/') { suggest(&registry, &blocks.0, &now) } else { Vec::new() };
    log.suggested_for = Some(now);
    for (Chip(i), mut node) in &mut chips {
        node.display = if *i < log.suggestions.len() { Display::Flex } else { Display::None };
    }
    for (ChipLabel(i), mut text) in &mut labels {
        text.0 = log.suggestions.get(*i).map(|s| s.label.clone()).unwrap_or_default();
    }
}

fn colour(theme: &Theme, kind: Kind) -> Color {
    match kind {
        Kind::Command => theme.text.with_alpha(0.6),
        Kind::Reply => theme.text,
        Kind::Error => Color::srgb(1.0, 0.55, 0.5),
        Kind::Chat => Color::srgb(1.0, 0.95, 0.7),
    }
}

/// How visible a message is `age` seconds after it was written: 1 at first, fading to 0.
fn visibility(age: f64) -> f32 {
    ((RECENT_SECS - age) / FADE_SECS).clamp(0.0, 1.0) as f32
}

/// Shows the right pieces for the screen and keeps the log text up to date.
fn sync(
    time: Res<Time>,
    theme: Res<Theme>,
    screen: Res<Screen>,
    mut log: ResMut<ConsoleLog>,
    mut open: Query<&mut Visibility, (With<OpenButton>, Without<Panel>, Without<Recent>, Without<Osk>)>,
    mut panel: Query<&mut Visibility, (With<Panel>, Without<OpenButton>, Without<Recent>, Without<Osk>)>,
    mut recent: Query<&mut Visibility, (With<Recent>, Without<OpenButton>, Without<Panel>, Without<Osk>)>,
    mut keyboard_node: Query<&mut Visibility, (With<Osk>, Without<OpenButton>, Without<Panel>, Without<Recent>)>,
    mut chip_row: Query<&mut Node, With<ChipRow>>,
    mut log_lines: Query<(&LogLine, &mut Text, &mut TextColor, &mut Node), Without<ChipRow>>,
    mut recent_lines: Query<(&RecentLine, &mut Text, &mut TextColor), Without<LogLine>>,
) {
    if log.run_wait > 0 {
        log.run_wait -= 1;
        log.run_asked = log.run_wait == 0;
    }
    let want = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    let now = time.elapsed_secs_f64();
    for mut v in &mut open {
        v.set_if_neq(want(*screen == Screen::Playing));
    }
    for mut v in &mut panel {
        v.set_if_neq(want(*screen == Screen::Console));
    }
    let any_recent = *screen == Screen::Playing && log.lines.iter().any(|l| now - l.at < RECENT_SECS);
    for mut v in &mut recent {
        v.set_if_neq(want(any_recent));
    }
    for mut v in &mut keyboard_node {
        v.set_if_neq(want(*screen == Screen::Console && log.osk));
    }
    // With the game's keyboard on, the suggestions stay on one row so the keys do not move.
    for mut node in &mut chip_row {
        let max = if log.osk { px(32) } else { Val::Auto };
        if node.max_height != max {
            node.max_height = max;
        }
    }
    if *screen == Screen::Console {
        let shown = if log.osk { PANEL_LINES_WITH_KEYBOARD } else { PANEL_LINES };
        let first = log.lines.len().saturating_sub(shown);
        for (LogLine(i), mut text, mut color, mut node) in &mut log_lines {
            let line = if *i < shown { log.lines.get(first + *i) } else { None };
            let (want_text, want_color) = line.map(|l| (l.text.as_str(), colour(&theme, l.kind))).unwrap_or(("", theme.text));
            if text.0 != want_text {
                text.0 = want_text.to_string();
            }
            color.set_if_neq(TextColor(want_color));
            let display = if line.is_some() { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
        }
    }
    if any_recent {
        let recent_now: Vec<&Line> = log.lines.iter().filter(|l| now - l.at < RECENT_SECS).collect();
        let first = recent_now.len().saturating_sub(RECENT_LINES);
        for (RecentLine(i), mut text, mut color) in &mut recent_lines {
            let line = recent_now.get(first + *i);
            let want_text = line.map(|l| l.text.as_str()).unwrap_or("");
            if text.0 != want_text {
                text.0 = want_text.to_string();
            }
            let alpha = line.map(|l| visibility(now - l.at)).unwrap_or(0.0);
            let base = line.map(|l| colour(&theme, l.kind)).unwrap_or(theme.text);
            color.set_if_neq(TextColor(base.with_alpha(base.alpha() * alpha)));
        }
    }
    log.changed = false;
}

/// Letter keys show capitals while Shift is on.
fn key_labels(log: Res<ConsoleLog>, mut labels: Query<(&KeyLabel, &mut Text)>) {
    if !log.is_changed() {
        return;
    }
    for (KeyLabel(c), mut text) in &mut labels {
        if c.is_alphabetic() {
            let want = if log.shift { c.to_uppercase().to_string() } else { c.to_string() };
            if text.0 != want {
                text.0 = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slash_makes_a_command_and_anything_else_is_chat() {
        assert_eq!(classify("hello there"), Sent::Chat("hello there"));
        assert_eq!(classify("  hi  "), Sent::Chat("hi"));
        assert_eq!(classify("/tp spawn"), Sent::Command("/tp spawn"));
        assert_eq!(classify("tp spawn"), Sent::Chat("tp spawn"));
        assert_eq!(classify(""), Sent::Nothing);
        assert_eq!(classify("   "), Sent::Nothing);
        assert_eq!(classify("/"), Sent::Nothing);
    }

    #[test]
    fn messages_fade_out_after_they_have_been_up_a_while() {
        assert_eq!(visibility(0.0), 1.0);
        assert_eq!(visibility(RECENT_SECS - FADE_SECS), 1.0);
        let halfway = visibility(RECENT_SECS - FADE_SECS / 2.0);
        assert!((halfway - 0.5).abs() < 1e-5);
        assert_eq!(visibility(RECENT_SECS), 0.0);
        assert_eq!(visibility(RECENT_SECS + 5.0), 0.0);
    }

    #[test]
    fn the_log_keeps_only_the_latest_lines() {
        let mut log = ConsoleLog::default();
        for i in 0..LOG_LINES + 10 {
            say(&mut log, Kind::Reply, format!("line {i}"), i as f64);
        }
        assert_eq!(log.lines.len(), LOG_LINES);
        assert_eq!(log.lines.last().unwrap().text, format!("line {}", LOG_LINES + 9));
        assert_eq!(log.lines.first().unwrap().text, "line 10");
    }
}
