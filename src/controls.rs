//! Touch controls (plus keyboard and mouse on desktop) and the on-screen UI.

use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};

use crate::settings::{HudLayout, PIECE_NAMES, Settings};

const LOOK_SPEED: f32 = 0.006;
/// Radius of the stick's knob at normal size.
const KNOB_RADIUS: f32 = 26.0;

#[derive(Clone, Copy, PartialEq, Debug, Component)]
pub enum Action {
    Break,
    Place,
    Jump,
    Crouch,
    /// Flips between first and third person.
    View,
}

/// What the player wants to do this frame.
#[derive(Resource, Default)]
pub struct Intent {
    /// x = right, y = forward.
    pub movement: Vec2,
    pub look: Vec2,
    pub held: [bool; 5],
    pub pressed: [bool; 5],
    pub selected: usize,
    /// The bag button was tapped this frame.
    pub bag: bool,
}

#[derive(Clone, Copy)]
enum Role {
    Stick,
    Look,
    Button(Action),
    Slot,
    Bag,
}

#[derive(Resource, Default)]
pub struct Fingers(Vec<(u64, Role)>);

#[derive(Component)]
pub struct Knob;
#[derive(Component)]
pub struct StickBase;
#[derive(Component)]
pub struct Slot(usize);

use crate::inventory::{HOTBAR, Inventory};

/// The layout piece of an action button (piece 0 is the stick).
fn piece_of(action: Action) -> usize {
    action as usize + 1
}

/// Which control piece the editor has selected.
#[derive(Resource, Default, PartialEq, Clone, Copy)]
pub struct Editing(pub Option<usize>);

const ACTIONS: [Action; 5] = [Action::Break, Action::Place, Action::Jump, Action::Crouch, Action::View];
const SLOT: f32 = 44.0;

fn slot_at(point: Vec2, screen: Vec2, count: usize) -> Option<usize> {
    let left = (screen.x - count as f32 * SLOT) * 0.5;
    let inside = point.y > screen.y - SLOT - 12.0 && point.x >= left;
    let index = ((point.x - left) / SLOT) as usize;
    (inside && index < count).then_some(index)
}

/// The bag button sits just right of the hotbar.
fn bag_at(point: Vec2, screen: Vec2, count: usize) -> bool {
    let left = (screen.x - count as f32 * SLOT) * 0.5 + count as f32 * SLOT + 4.0;
    point.y > screen.y - SLOT - 12.0 && point.x >= left && point.x < left + SLOT
}

fn role_for(point: Vec2, screen: Vec2, slots: usize, layout: &HudLayout) -> Option<Role> {
    if bag_at(point, screen, slots) {
        return Some(Role::Bag);
    }
    if slot_at(point, screen, slots).is_some() {
        return Some(Role::Slot);
    }
    match layout.hit(point, screen) {
        Some(0) => return Some(Role::Stick),
        Some(piece) => return Some(Role::Button(ACTIONS[piece - 1])),
        None => {}
    }
    // The stick can be grabbed a little outside its ring.
    if point.distance(layout.center(0, screen)) < layout.radius(0) * 2.2 {
        return Some(Role::Stick);
    }
    Some(Role::Look)
}

/// While play is paused (console, menus, HUD editor) nothing may stay held: the stick, the
/// buttons and a half-made crack would otherwise wait there and carry on when play resumes.
pub fn release_input(mut intent: ResMut<Intent>, mut fingers: ResMut<Fingers>, mut cracking: ResMut<crate::breaking::Cracking>) {
    intent.movement = Vec2::ZERO;
    intent.look = Vec2::ZERO;
    intent.held = [false; 5];
    intent.pressed = [false; 5];
    intent.bag = false;
    fingers.0.clear();
    cracking.reset();
}

pub fn read_input(
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    window: Single<&Window>,
    mut fingers: ResMut<Fingers>,
    mut intent: ResMut<Intent>,
    settings: Res<Settings>,
) {
    let screen = Vec2::new(window.width(), window.height());
    let layout = &settings.layout;
    // Look speed from the settings; inverting flips only the vertical direction.
    let look = Vec2::new(1.0, if settings.invert_y { -1.0 } else { 1.0 }) * LOOK_SPEED * settings.sensitivity;
    let slots = HOTBAR;
    let was_held = intent.held;
    intent.movement = Vec2::ZERO;
    intent.look = Vec2::ZERO;
    intent.held = [false; 5];
    let mut tapped = [false; 5];

    for touch in touches.iter_just_pressed() {
        fingers.0.retain(|(id, _)| *id != touch.id());
        if let Some(role) = role_for(touch.position(), screen, slots, layout) {
            // Only one finger drives the stick.
            if matches!(role, Role::Stick) && fingers.0.iter().any(|(_, r)| matches!(r, Role::Stick)) {
                continue;
            }
            fingers.0.push((touch.id(), role));
            match role {
                Role::Button(action) => tapped[action as usize] = true,
                Role::Slot => intent.selected = slot_at(touch.position(), screen, slots).unwrap_or(0),
                Role::Bag => intent.bag = true,
                _ => {}
            }
        }
    }
    fingers.0.retain(|(id, _)| touches.get_pressed(*id).is_some());
    for &(id, role) in &fingers.0 {
        let Some(touch) = touches.get_pressed(id) else { continue };
        match role {
            Role::Stick => {
                let offset = (touch.position() - layout.center(0, screen)) / layout.radius(0);
                intent.movement = Vec2::new(offset.x, -offset.y).clamp_length_max(1.0);
            }
            Role::Look => intent.look += touch.delta() * look,
            // Dragging that starts on a button also turns the camera.
            Role::Button(action) => {
                intent.held[action as usize] = true;
                intent.look += touch.delta() * look;
            }
            Role::Slot | Role::Bag => {}
        }
    }

    // Desktop: WASD, right-drag to look, F/G or Q/E to break and place, Space, Shift.
    let axis = |plus, minus| keys.pressed(plus) as i32 as f32 - keys.pressed(minus) as i32 as f32;
    let keyboard = Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS));
    if keyboard != Vec2::ZERO {
        intent.movement = keyboard.normalize();
    }
    if mouse.pressed(MouseButton::Right) {
        intent.look += motion.delta * look * 0.5;
    }
    for (action, key) in ACTIONS.into_iter().zip([KeyCode::KeyQ, KeyCode::KeyE, KeyCode::Space, KeyCode::ShiftLeft, KeyCode::KeyV]) {
        intent.held[action as usize] |= keys.pressed(key);
        tapped[action as usize] |= keys.just_pressed(key);
    }
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    for (index, key) in digits.into_iter().enumerate().take(slots) {
        if keys.just_pressed(key) {
            intent.selected = index;
        }
    }
    for i in 0..5 {
        // A very quick tap still counts, even if released within one frame.
        intent.pressed[i] = tapped[i] || (intent.held[i] && !was_held[i]);
    }
}

fn circle(center: Vec2, radius: f32, fill: Color, edge: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: px(center.x - radius),
            top: px(center.y - radius),
            width: px(radius * 2.0),
            height: px(radius * 2.0),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::MAX,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(fill),
        BorderColor::all(edge),
    )
}

pub(crate) const PARCHMENT: Color = Color::srgba(1.0, 0.94, 0.78, 0.85);
pub(crate) const INK: Color = Color::srgba(0.12, 0.09, 0.16, 0.38);
pub(crate) const GOLD: Color = Color::srgb(1.0, 0.8, 0.3);

#[derive(Component)]
pub struct Hud;

/// Rebuilt whenever the screen size, the layout or the selected piece changes.
pub fn build_hud(
    mut commands: Commands,
    window: Single<&Window>,
    old: Query<Entity, With<Hud>>,
    atlas: Res<crate::player::Atlas>,
    settings: Res<Settings>,
    editing: Res<Editing>,
    inventory: Res<Inventory>,
    mut last: Local<Option<(Vec2, HudLayout, Editing, [Option<crate::inventory::Stack>; HOTBAR])>>,
) {
    let screen = Vec2::new(window.width(), window.height());
    let layout = &settings.layout;
    let key = (screen, layout.clone(), *editing, inventory.hotbar());
    if last.as_ref() == Some(&key) {
        return;
    }
    *last = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let root = commands
        .spawn((Hud, Pickable::IGNORE, Node { width: percent(100), height: percent(100), ..default() }))
        .id();
    let edge = |piece: usize| if editing.0 == Some(piece) { GOLD } else { PARCHMENT };
    commands.entity(root).with_children(|hud| {
        hud.spawn((StickBase, circle(layout.center(0, screen), layout.radius(0), INK, edge(0))));
        hud.spawn((Knob, circle(layout.center(0, screen), KNOB_RADIUS * layout.items[0].scale, PARCHMENT, GOLD)));
        for action in ACTIONS {
            let piece = piece_of(action);
            hud.spawn((action, circle(layout.center(piece, screen), layout.radius(piece), INK, edge(piece)))).with_child((
                Text::new(PIECE_NAMES[piece]),
                TextFont { font_size: FontSize::Px(14.0 * layout.items[piece].scale.max(0.8)), ..default() },
                TextColor(PARCHMENT),
            ));
        }
        let left = (screen.x - HOTBAR as f32 * SLOT) * 0.5;
        for index in 0..HOTBAR {
            hud.spawn((
                Slot(index),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left + index as f32 * SLOT + 2.0),
                    top: px(screen.y - SLOT - 8.0),
                    width: px(SLOT - 4.0),
                    height: px(SLOT - 4.0),
                    border: UiRect::all(px(3)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BorderColor::all(INK),
            ))
            .with_children(|slot| {
                if let Some(stack) = inventory.slots[index] {
                    slot.spawn((
                        ImageNode::new(atlas.0.clone()).with_rect(crate::render::tile_rect(stack.id as usize - 1, 1)),
                        Node { width: percent(100), height: percent(100), ..default() },
                        Pickable::IGNORE,
                    ));
                    if stack.count > 1 {
                        slot.spawn((
                            Text::new(stack.count.to_string()),
                            TextFont { font_size: FontSize::Px(13.0), ..default() },
                            TextColor(PARCHMENT),
                            TextShadow::default(),
                            Node { position_type: PositionType::Absolute, right: px(1), bottom: px(-1), ..default() },
                            Pickable::IGNORE,
                        ));
                    }
                }
            });
        }
        // The bag button opens the inventory.
        hud.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(left + HOTBAR as f32 * SLOT + 6.0),
                top: px(screen.y - SLOT - 8.0),
                width: px(SLOT - 4.0),
                height: px(SLOT - 4.0),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(8)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(PARCHMENT),
        ))
        .with_child((Text::new("Bag"), TextFont { font_size: FontSize::Px(13.0), ..default() }, TextColor(PARCHMENT)));
        // Crosshair.
        hud.spawn(circle(screen * 0.5, 3.0, Color::WHITE, INK));
    });
}

pub fn update_hud(
    intent: Res<Intent>,
    settings: Res<Settings>,
    window: Single<&Window>,
    mut knob: Query<&mut Node, With<Knob>>,
    mut buttons: Query<(&Action, &mut BackgroundColor)>,
    mut slots: Query<(&Slot, &mut BorderColor)>,
) {
    let layout = &settings.layout;
    let center = layout.center(0, Vec2::new(window.width(), window.height()));
    let at = center + Vec2::new(intent.movement.x, -intent.movement.y) * layout.radius(0);
    let knob_radius = KNOB_RADIUS * layout.items[0].scale;
    for mut node in &mut knob {
        node.left = px(at.x - knob_radius);
        node.top = px(at.y - knob_radius);
    }
    for (action, mut color) in &mut buttons {
        color.0 = if intent.held[*action as usize] { GOLD.with_alpha(0.7) } else { INK };
    }
    for (slot, mut border) in &mut slots {
        *border = BorderColor::all(if slot.0 == intent.selected { GOLD } else { INK });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_do_not_overlap_on_a_phone() {
        let screen = Vec2::new(873.0, 393.0);
        let layout = HudLayout::default();
        for a in ACTIONS {
            let (ca, ra) = (layout.center(piece_of(a), screen), layout.radius(piece_of(a)));
            assert!(matches!(role_for(ca, screen, 5, &layout), Some(Role::Button(found)) if found == a));
            for b in ACTIONS.into_iter().filter(|b| *b != a) {
                let (cb, rb) = (layout.center(piece_of(b), screen), layout.radius(piece_of(b)));
                assert!(ca.distance(cb) > ra + rb, "{a:?} overlaps {b:?}");
            }
            assert!(slot_at(ca, screen, 7).is_none());
        }
        assert!(matches!(role_for(layout.center(0, screen), screen, 5, &layout), Some(Role::Stick)));
        assert!(matches!(role_for(Vec2::new(500.0, 150.0), screen, 5, &layout), Some(Role::Look)));
    }

    #[test]
    fn moved_controls_take_their_touches_with_them() {
        let screen = Vec2::new(873.0, 393.0);
        let mut layout = HudLayout::default();
        // Swap sides: stick on the right, jump on the left.
        layout.move_to(0, Vec2::new(760.0, 280.0), screen);
        layout.move_to(piece_of(Action::Jump), Vec2::new(100.0, 280.0), screen);
        assert!(matches!(role_for(Vec2::new(760.0, 280.0), screen, 5, &layout), Some(Role::Stick)));
        assert!(matches!(role_for(Vec2::new(100.0, 280.0), screen, 5, &layout), Some(Role::Button(Action::Jump))));
        // Where the stick used to be is now just looking around.
        assert!(matches!(role_for(Vec2::new(200.0, 281.0), screen, 5, &layout), Some(Role::Look)));
    }

    #[test]
    fn pausing_lets_go_of_everything() {
        let mut app = App::new();
        app.init_resource::<Intent>().init_resource::<Fingers>().init_resource::<crate::breaking::Cracking>();
        app.add_systems(Update, release_input);
        {
            let mut intent = app.world_mut().resource_mut::<Intent>();
            intent.movement = Vec2::new(0.5, 1.0);
            intent.held = [true; 5];
            app.world_mut().resource_mut::<Fingers>().0.push((1, Role::Stick));
            app.world_mut().resource_mut::<crate::breaking::Cracking>().time = 1.0;
        }
        app.update();
        let intent = app.world().resource::<Intent>();
        assert_eq!((intent.movement, intent.held), (Vec2::ZERO, [false; 5]));
        assert!(app.world().resource::<Fingers>().0.is_empty());
        assert_eq!(app.world().resource::<crate::breaking::Cracking>().time, 0.0);
    }
}
