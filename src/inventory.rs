//! What the player carries: 9 hotbar slots plus 27 backpack slots of stacked blocks.
//! Survival fills it by breaking blocks and empties it by placing. Creative has everything:
//! the Blocks tab puts any block into a slot and nothing is used up. Saved per world in
//! `inventory.txt` next to the world file.

use std::path::PathBuf;

use bevy::{prelude::*, ui_widgets::Activate, window::AppLifecycle};

use crate::breaking::GameMode;
use crate::controls::{Intent, PARCHMENT};
use crate::menu::{Active, Screen, Theme, button, label, panel};
use crate::player::Atlas;
use crate::{Blocks, render, save};

pub const HOTBAR: usize = 9;
pub const SLOTS: usize = 36;
pub const MAX_STACK: u8 = 64;
const FILE: &str = "inventory.txt";
const SAVE_DELAY: f32 = 1.5;
/// The Blocks tab shows this many blocks at most until it can scroll.
const PALETTE_MAX: usize = 45;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: u8,
    pub count: u8,
}

#[derive(Resource, Clone, PartialEq, Eq, Debug)]
pub struct Inventory {
    pub slots: [Option<Stack>; SLOTS],
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory { slots: [None; SLOTS] }
    }
}

impl Inventory {
    pub fn hotbar(&self) -> [Option<Stack>; HOTBAR] {
        std::array::from_fn(|i| self.slots[i])
    }

    /// Puts `count` of block `id` away, hotbar first. Returns how many did not fit.
    pub fn add(&mut self, id: u8, mut count: u8) -> u8 {
        for slot in self.slots.iter_mut().flatten() {
            if slot.id == id && slot.count < MAX_STACK {
                let moved = (MAX_STACK - slot.count).min(count);
                slot.count += moved;
                count -= moved;
            }
        }
        for slot in self.slots.iter_mut().filter(|s| s.is_none()) {
            if count == 0 {
                break;
            }
            let moved = count.min(MAX_STACK);
            *slot = Some(Stack { id, count: moved });
            count -= moved;
        }
        count
    }

    /// Takes one block out of a slot and says which it was.
    pub fn use_one(&mut self, slot: usize) -> Option<u8> {
        let stack = self.slots.get_mut(slot)?.as_mut()?;
        let id = stack.id;
        stack.count -= 1;
        if stack.count == 0 {
            self.slots[slot] = None;
        }
        Some(id)
    }

    /// Moves a stack onto another slot: same blocks join (up to a full stack), others swap.
    pub fn move_between(&mut self, from: usize, to: usize) {
        if from == to || from >= SLOTS || to >= SLOTS {
            return;
        }
        match (self.slots[from], self.slots[to]) {
            (Some(a), Some(b)) if a.id == b.id => {
                let moved = (MAX_STACK - b.count).min(a.count);
                self.slots[to] = Some(Stack { id: b.id, count: b.count + moved });
                self.slots[from] = (a.count > moved).then_some(Stack { id: a.id, count: a.count - moved });
            }
            _ => self.slots.swap(from, to),
        }
    }

    /// One line per used slot: slot, block name, count. Names, not numbers, so mods can reorder blocks.
    pub fn to_text(&self, names: &[String]) -> String {
        let mut out = String::new();
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(stack) = slot
                && let Some(name) = (stack.id as usize).checked_sub(1).and_then(|n| names.get(n))
            {
                out.push_str(&format!("{i} {name} {}\n", stack.count));
            }
        }
        out
    }

    /// Reads `to_text` back. Lines that make no sense, or blocks that no longer exist, are skipped.
    pub fn from_text(text: &str, names: &[String]) -> Inventory {
        let mut inventory = Inventory::default();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(slot), Some(name), Some(count)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let (Ok(slot), Ok(count)) = (slot.parse::<usize>(), count.parse::<u8>()) else { continue };
            let Some(index) = names.iter().rposition(|n| n == name) else { continue };
            if slot < SLOTS && (1..=MAX_STACK).contains(&count) {
                inventory.slots[slot] = Some(Stack { id: index as u8 + 1, count });
            }
        }
        inventory
    }

    /// What a new Creative world starts with: the first blocks, a full stack each.
    pub fn creative_start(names: &[String]) -> Inventory {
        let mut inventory = Inventory::default();
        let ids = (1..=names.len()).filter(|&id| names[id - 1] != "water").take(HOTBAR);
        for (slot, id) in ids.enumerate() {
            inventory.slots[slot] = Some(Stack { id: id as u8, count: MAX_STACK });
        }
        inventory
    }
}

/// Survival keeps what was broken (water cannot be picked up). Creative has everything already.
pub fn collect(inventory: &mut Inventory, mode: &GameMode, names: &[String], id: u8) {
    let name = (id as usize).checked_sub(1).and_then(|n| names.get(n));
    if mode.instant() || name.is_none_or(|n| n == "water") {
        return;
    }
    inventory.add(id, 1);
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Tab {
    #[default]
    Backpack,
    Blocks,
}

/// The open inventory screen: which tab, which slot is picked up, and a counter that
/// makes the screen redraw after every change.
#[derive(Resource, Default)]
pub struct InventoryUi {
    tab: Tab,
    held: Option<usize>,
    rev: u32,
}

#[derive(Component, Clone, Copy)]
enum Tap {
    Slot(usize),
    Pick(u8),
    Tab(Tab),
    Close,
}

#[derive(Component)]
struct InventoryScreen;

/// Where the open world's inventory file is, and what it held when last written.
#[derive(Resource, Default)]
struct InventoryFile {
    path: Option<PathBuf>,
    saved: String,
    since: f32,
    dirty: bool,
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>()
            .init_resource::<InventoryUi>()
            .init_resource::<InventoryFile>()
            .add_observer(tap)
            .add_systems(
                Update,
                (
                    load.run_if(resource_exists::<save::Slot>).run_if(resource_exists::<Blocks>),
                    toggle,
                    show,
                    write.run_if(resource_exists::<Blocks>),
                )
                    .chain(),
            );
    }
}

/// Reads the inventory of the world that just opened, or starts a fresh one.
fn load(
    slot: Res<save::Slot>,
    blocks: Res<Blocks>,
    mode: Res<GameMode>,
    mut inventory: ResMut<Inventory>,
    mut file: ResMut<InventoryFile>,
    mut ui: ResMut<InventoryUi>,
) {
    let path = slot.path.with_file_name(FILE);
    if file.path.as_ref() == Some(&path) {
        return;
    }
    let names: Vec<String> = blocks.0.iter().map(|b| b.name.clone()).collect();
    let text = std::fs::read_to_string(&path).ok();
    *inventory = match &text {
        Some(text) => Inventory::from_text(text, &names),
        None if mode.instant() => Inventory::creative_start(&names),
        None => Inventory::default(),
    };
    file.saved = text.unwrap_or_default();
    file.path = Some(path);
    file.dirty = false;
    *ui = InventoryUi::default();
}

/// Saves a moment after the last change, and when the app is put away or closed.
fn write(
    time: Res<Time>,
    inventory: Res<Inventory>,
    blocks: Res<Blocks>,
    mut file: ResMut<InventoryFile>,
    mut exits: MessageReader<AppExit>,
    mut lifecycle: MessageReader<AppLifecycle>,
) {
    let leaving = exits.read().count() > 0
        || lifecycle.read().any(|e| matches!(e, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    if inventory.is_changed() {
        file.dirty = true;
        file.since = 0.0;
    }
    file.since += time.delta_secs();
    if !file.dirty || !(leaving || file.since >= SAVE_DELAY) {
        return;
    }
    let Some(path) = file.path.clone() else { return };
    // A world deleted from the Worlds screen must not come back.
    if !path.parent().is_some_and(|p| p.exists()) {
        return;
    }
    let names: Vec<String> = blocks.0.iter().map(|b| b.name.clone()).collect();
    let text = inventory.to_text(&names);
    if text != file.saved {
        match save::write(&path, text.as_bytes()) {
            Ok(()) => file.saved = text,
            Err(error) => warn!("Could not save the inventory: {error}"),
        }
    }
    file.dirty = false;
}

/// The bag button, or I, opens the screen; I, Tab or Escape closes it.
fn toggle(keys: Res<ButtonInput<KeyCode>>, mut intent: ResMut<Intent>, mut screen: ResMut<Screen>, mut ui: ResMut<InventoryUi>) {
    let key = keys.just_pressed(KeyCode::KeyI);
    match *screen {
        Screen::Playing if intent.bag || key => {
            *screen = Screen::Inventory;
            ui.held = None;
            ui.rev += 1;
        }
        Screen::Inventory if key || keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::Escape) => {
            *screen = Screen::Playing;
        }
        _ => {}
    }
    intent.bag = false;
}

fn tap(
    event: On<Activate>,
    taps: Query<&Tap>,
    mut inventory: ResMut<Inventory>,
    mut ui: ResMut<InventoryUi>,
    mut screen: ResMut<Screen>,
    intent: Res<Intent>,
) {
    let Ok(tap) = taps.get(event.entity) else { return };
    match *tap {
        Tap::Slot(i) => match ui.held {
            None => {
                if inventory.slots[i].is_some() || ui.tab == Tab::Blocks {
                    ui.held = Some(i);
                }
            }
            Some(held) => {
                if ui.tab == Tab::Backpack && held != i {
                    inventory.move_between(held, i);
                    ui.held = None;
                } else if held == i {
                    ui.held = None;
                } else {
                    ui.held = Some(i);
                }
            }
        },
        Tap::Pick(id) => {
            let target = ui.held.unwrap_or(intent.selected);
            inventory.slots[target] = Some(Stack { id, count: MAX_STACK });
            ui.held = None;
        }
        Tap::Tab(tab) => {
            ui.tab = tab;
            ui.held = None;
        }
        Tap::Close => *screen = Screen::Playing,
    }
    ui.rev += 1;
}

fn icon(atlas: &Atlas, id: u8, size: f32) -> impl Bundle {
    (
        ImageNode::new(atlas.0.clone()).with_rect(render::tile_rect(id as usize - 1, 1)),
        Node { width: px(size), height: px(size), ..default() },
        Pickable::IGNORE,
    )
}

fn slot_button(
    row: &mut ChildSpawnerCommands,
    theme: &Theme,
    atlas: &Atlas,
    inventory: &Inventory,
    ui: &InventoryUi,
    index: usize,
) {
    let mut slot = row.spawn((button(theme, 40.0, 40.0), Tap::Slot(index)));
    if ui.held == Some(index) {
        slot.insert(Active);
    }
    slot.with_children(|slot| {
        if let Some(stack) = inventory.slots[index] {
            slot.spawn(icon(atlas, stack.id, 28.0));
            if stack.count > 1 {
                slot.spawn((
                    Text::new(stack.count.to_string()),
                    TextFont { font_size: FontSize::Px(12.0), ..default() },
                    TextColor(PARCHMENT),
                    TextShadow::default(),
                    Node { position_type: PositionType::Absolute, right: px(2), bottom: px(0), ..default() },
                    Pickable::IGNORE,
                ));
            }
        }
    });
}

/// Draws the inventory screen while it is open and again after every change.
fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    ui: Res<InventoryUi>,
    inventory: Res<Inventory>,
    mode: Res<GameMode>,
    theme: Res<Theme>,
    atlas: Option<Res<Atlas>>,
    blocks: Option<Res<Blocks>>,
    old: Query<Entity, With<InventoryScreen>>,
    mut shown: Local<Option<(bool, u32)>>,
) {
    let open = *screen == Screen::Inventory;
    if *shown == Some((open, ui.rev)) {
        return;
    }
    *shown = Some((open, ui.rev));
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (true, Some(atlas), Some(blocks)) = (open, atlas, blocks) else { return };
    let theme = &*theme;
    let creative = mode.instant();
    commands
        .spawn((
            InventoryScreen,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(panel(theme, 6.0, UiRect::axes(px(16), px(12)))).with_children(|panel| {
                panel.spawn(Node { width: percent(100), column_gap: px(8), align_items: AlignItems::Center, ..default() }).with_children(|bar| {
                    bar.spawn(label(theme, "Backpack", 18.0));
                    bar.spawn(Node { flex_grow: 1.0, ..default() });
                    if creative {
                        for (tab, name) in [(Tab::Backpack, "Items"), (Tab::Blocks, "Blocks")] {
                            let mut b = bar.spawn((button(theme, 80.0, 34.0), Tap::Tab(tab)));
                            if ui.tab == tab {
                                b.insert(Active);
                            }
                            b.with_child(label(theme, name, 16.0));
                        }
                    }
                    bar.spawn((button(theme, 80.0, 34.0), Tap::Close)).with_child(label(theme, "Close", 16.0));
                });
                let row_node = Node { column_gap: px(4), ..default() };
                if creative && ui.tab == Tab::Blocks {
                    let ids: Vec<u8> = (1..=blocks.0.len().min(PALETTE_MAX)).map(|i| i as u8).collect();
                    for chunk in ids.chunks(HOTBAR) {
                        panel.spawn(row_node.clone()).with_children(|row| {
                            for &id in chunk {
                                row.spawn((button(theme, 40.0, 40.0), Tap::Pick(id))).with_child(icon(&atlas, id, 28.0));
                            }
                        });
                    }
                } else {
                    for r in 1..SLOTS / HOTBAR {
                        panel.spawn(row_node.clone()).with_children(|row| {
                            for i in r * HOTBAR..(r + 1) * HOTBAR {
                                slot_button(row, theme, &atlas, &inventory, &ui, i);
                            }
                        });
                    }
                }
                panel.spawn(Node { height: px(6), ..default() });
                panel.spawn(row_node).with_children(|row| {
                    for i in 0..HOTBAR {
                        slot_button(row, theme, &atlas, &inventory, &ui, i);
                    }
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        ["grass", "dirt", "stone", "water"].map(String::from).to_vec()
    }

    #[test]
    fn blocks_stack_to_64_and_overflow_into_the_next_slot() {
        let mut inventory = Inventory::default();
        assert_eq!(inventory.add(1, 60), 0);
        assert_eq!(inventory.add(1, 10), 0);
        assert_eq!(inventory.slots[0], Some(Stack { id: 1, count: 64 }));
        assert_eq!(inventory.slots[1], Some(Stack { id: 1, count: 6 }));
    }

    #[test]
    fn a_full_inventory_hands_back_what_did_not_fit() {
        let mut inventory = Inventory::default();
        for slot in &mut inventory.slots {
            *slot = Some(Stack { id: 2, count: MAX_STACK });
        }
        assert_eq!(inventory.add(1, 5), 5);
        assert_eq!(inventory.add(2, 5), 5);
    }

    #[test]
    fn using_the_last_block_empties_the_slot() {
        let mut inventory = Inventory::default();
        inventory.add(3, 2);
        assert_eq!(inventory.use_one(0), Some(3));
        assert_eq!(inventory.use_one(0), Some(3));
        assert_eq!(inventory.use_one(0), None);
        assert_eq!(inventory.slots[0], None);
    }

    #[test]
    fn moving_joins_the_same_block_and_swaps_different_ones() {
        let mut inventory = Inventory::default();
        inventory.slots[0] = Some(Stack { id: 1, count: 40 });
        inventory.slots[1] = Some(Stack { id: 1, count: 40 });
        inventory.slots[2] = Some(Stack { id: 2, count: 3 });
        inventory.move_between(0, 1);
        assert_eq!(inventory.slots[1], Some(Stack { id: 1, count: 64 }));
        assert_eq!(inventory.slots[0], Some(Stack { id: 1, count: 16 }));
        inventory.move_between(0, 2);
        assert_eq!(inventory.slots[0], Some(Stack { id: 2, count: 3 }));
        assert_eq!(inventory.slots[2], Some(Stack { id: 1, count: 16 }));
        inventory.move_between(0, 30);
        assert_eq!(inventory.slots[30], Some(Stack { id: 2, count: 3 }));
        assert_eq!(inventory.slots[0], None);
    }

    #[test]
    fn the_text_form_round_trips_and_ignores_junk() {
        let mut inventory = Inventory::default();
        inventory.slots[0] = Some(Stack { id: 3, count: 12 });
        inventory.slots[35] = Some(Stack { id: 1, count: 64 });
        let text = inventory.to_text(&names());
        assert_eq!(Inventory::from_text(&text, &names()), inventory);
        let junk = "0 stone 5\nnonsense\n99 dirt 1\n1 gone 4\n2 dirt 0\n3 dirt 65\n4 dirt x\n";
        let read = Inventory::from_text(junk, &names());
        assert_eq!(read.slots.iter().flatten().count(), 1);
        assert_eq!(read.slots[0], Some(Stack { id: 3, count: 5 }));
    }

    #[test]
    fn creative_starts_with_blocks_but_never_water() {
        let start = Inventory::creative_start(&names());
        assert_eq!(start.slots[0], Some(Stack { id: 1, count: MAX_STACK }));
        assert_eq!(start.slots[2], Some(Stack { id: 3, count: MAX_STACK }));
        assert_eq!(start.slots[3], None);
    }

    #[test]
    fn only_survival_collects_and_water_is_left() {
        let mut inventory = Inventory::default();
        let creative = GameMode(crate::worlds::Mode::Creative);
        let survival = GameMode(crate::worlds::Mode::Survival);
        collect(&mut inventory, &creative, &names(), 3);
        assert_eq!(inventory, Inventory::default());
        collect(&mut inventory, &survival, &names(), 4);
        collect(&mut inventory, &survival, &names(), 0);
        assert_eq!(inventory, Inventory::default());
        collect(&mut inventory, &survival, &names(), 3);
        assert_eq!(inventory.slots[0], Some(Stack { id: 3, count: 1 }));
    }
}
