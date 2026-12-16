//! An on-screen keyboard for the chat, drawn by the game itself. The phone's own keyboard does
//! not reliably send letters to the game, so this one always works: it edits the chat line
//! directly. Keys are plain buttons; `console.rs` handles the presses.

use bevy::prelude::*;

use crate::menu::{Theme, button, label};

#[derive(Component, Clone, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Shift,
    Back,
    Space,
    Send,
}

/// The text of a letter key, so Shift can turn it into a capital.
#[derive(Component)]
pub struct KeyLabel(pub char);

const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
const SYMBOLS: [char; 6] = ['/', '-', '_', '.', ',', '#'];
const KEY_HEIGHT: f32 = 34.0;

/// The line after a key is pressed. Shift makes the next letter a capital.
pub fn press(line: &str, key: &Key, shift: bool) -> String {
    let mut line = line.to_string();
    match key {
        Key::Char(c) if shift => line.extend(c.to_uppercase()),
        Key::Char(c) => line.push(*c),
        Key::Space => line.push(' '),
        Key::Back => {
            line.pop();
        }
        Key::Shift | Key::Send => {}
    }
    line
}

/// Whether pressing the key uses up Shift (only letters do).
pub fn uses_shift(key: &Key) -> bool {
    matches!(key, Key::Char(c) if c.is_alphabetic())
}

fn key_node(grow: f32) -> Node {
    Node {
        flex_grow: grow,
        flex_basis: px(0),
        min_width: px(0),
        height: px(KEY_HEIGHT),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect::all(px(2)),
        ..default()
    }
}

/// Fills a node with the keys: digits, three letter rows with Shift and Backspace, then symbols,
/// Space and Send.
pub fn fill(keyboard: &mut ChildSpawnerCommands, theme: &Theme) {
    let row = || Node { column_gap: px(4), width: percent(100), ..default() };
    let word = |r: &mut ChildSpawnerCommands, kind: Key, text: &str, grow: f32| {
        r.spawn((button(theme, 10.0, KEY_HEIGHT), kind)).insert(key_node(grow)).with_child(label(theme, text, 16.0));
    };
    let character = |r: &mut ChildSpawnerCommands, c: char| {
        r.spawn((button(theme, 10.0, KEY_HEIGHT), Key::Char(c))).insert(key_node(1.0)).with_child((label(theme, c.to_string(), 17.0), KeyLabel(c)));
    };
    for (i, letters) in ROWS.iter().enumerate() {
        keyboard.spawn(row()).with_children(|r| {
            if i == 3 {
                word(r, Key::Shift, "Shift", 1.6);
            }
            for c in letters.chars() {
                character(r, c);
            }
            if i == 3 {
                word(r, Key::Back, "Del", 1.6);
            }
        });
    }
    keyboard.spawn(row()).with_children(|r| {
        for c in SYMBOLS {
            character(r, c);
        }
        word(r, Key::Space, "space", 4.0);
        word(r, Key::Send, "Send", 2.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_edit_the_line() {
        assert_eq!(press("/tp", &Key::Space, false), "/tp ");
        assert_eq!(press("/tp ", &Key::Char('1'), false), "/tp 1");
        assert_eq!(press("/tp 1", &Key::Back, false), "/tp ");
        assert_eq!(press("", &Key::Back, false), "");
        assert_eq!(press("hi ", &Key::Char('w'), true), "hi W");
        assert_eq!(press("a", &Key::Send, false), "a");
    }

    #[test]
    fn only_letters_use_up_shift() {
        assert!(uses_shift(&Key::Char('a')));
        assert!(!uses_shift(&Key::Char('7')));
        assert!(!uses_shift(&Key::Space));
        assert!(!uses_shift(&Key::Back));
    }

    #[test]
    fn every_command_character_is_on_the_keyboard() {
        let mut on: Vec<char> = ROWS.iter().flat_map(|r| r.chars()).chain(SYMBOLS).collect();
        on.push(' ');
        for c in "/tp 0 -12.5 spawn fill #ff8800 replace _x,".chars() {
            assert!(on.contains(&c), "missing {c:?}");
        }
    }
}
