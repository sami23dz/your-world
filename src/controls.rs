//! Touch controls (plus keyboard and mouse on desktop) and the on-screen UI.

use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};

const STICK_RADIUS: f32 = 62.0;
const LOOK_SPEED: f32 = 0.006;

#[derive(Clone, Copy, PartialEq, Debug, Component)]
pub enum Action {
    Break,
    Place,
    Jump,
    Crouch,
}

/// What the player wants to do this frame.
#[derive(Resource, Default)]
pub struct Intent {
    /// x = right, y = forward.
    pub movement: Vec2,
    pub look: Vec2,
    pub held: [bool; 4],
    pub pressed: [bool; 4],
    pub selected: usize,
}

#[derive(Clone, Copy)]
enum Role {
    Stick,
    Look,
    Button(Action),
    Slot,
}

#[derive(Resource, Default)]
pub struct Fingers(Vec<(u64, Role)>);

#[derive(Component)]
pub struct Knob;
#[derive(Component)]
pub struct StickBase;
#[derive(Component)]
pub struct Slot(usize);

/// What each hotbar slot places. Empty until there is an inventory to fill it.
pub const HOTBAR: [Option<u8>; 9] = [None; 9];

fn stick_center(screen: Vec2) -> Vec2 {
    Vec2::new(125.0, screen.y - 112.0)
}

/// Center and radius of each action button, bottom right.
fn button(action: Action, screen: Vec2) -> (Vec2, f32) {
    let (right, bottom, radius) = match action {
        Action::Jump => (78.0, 92.0, 36.0),
        Action::Crouch => (164.0, 56.0, 30.0),
        Action::Break => (166.0, 146.0, 34.0),
        Action::Place => (80.0, 184.0, 34.0),
    };
    (screen - Vec2::new(right, bottom), radius)
}

const ACTIONS: [Action; 4] = [Action::Break, Action::Place, Action::Jump, Action::Crouch];
const SLOT: f32 = 44.0;

fn slot_at(point: Vec2, screen: Vec2, count: usize) -> Option<usize> {
    let left = (screen.x - count as f32 * SLOT) * 0.5;
    let inside = point.y > screen.y - SLOT - 12.0 && point.x >= left;
    let index = ((point.x - left) / SLOT) as usize;
    (inside && index < count).then_some(index)
}

fn role_for(point: Vec2, screen: Vec2, slots: usize) -> Option<Role> {
    if slot_at(point, screen, slots).is_some() {
        return Some(Role::Slot);
    }
    for action in ACTIONS {
        let (center, radius) = button(action, screen);
        if point.distance(center) <= radius + 6.0 {
            return Some(Role::Button(action));
        }
    }
    if point.x < screen.x * 0.4 {
        (point.distance(stick_center(screen)) < STICK_RADIUS * 2.2).then_some(Role::Stick)
    } else {
        Some(Role::Look)
    }
}

pub fn read_input(
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    window: Single<&Window>,
    mut fingers: ResMut<Fingers>,
    mut intent: ResMut<Intent>,
) {
    let screen = Vec2::new(window.width(), window.height());
    let slots = HOTBAR.len();
    let was_held = intent.held;
    intent.movement = Vec2::ZERO;
    intent.look = Vec2::ZERO;
    intent.held = [false; 4];
    let mut tapped = [false; 4];

    for touch in touches.iter_just_pressed() {
        fingers.0.retain(|(id, _)| *id != touch.id());
        if let Some(role) = role_for(touch.position(), screen, slots) {
            // Only one finger drives the stick.
            if matches!(role, Role::Stick) && fingers.0.iter().any(|(_, r)| matches!(r, Role::Stick)) {
                continue;
            }
            fingers.0.push((touch.id(), role));
            match role {
                Role::Button(action) => tapped[action as usize] = true,
                Role::Slot => intent.selected = slot_at(touch.position(), screen, slots).unwrap_or(0),
                _ => {}
            }
        }
    }
    fingers.0.retain(|(id, _)| touches.get_pressed(*id).is_some());
    for &(id, role) in &fingers.0 {
        let Some(touch) = touches.get_pressed(id) else { continue };
        match role {
            Role::Stick => {
                let offset = (touch.position() - stick_center(screen)) / STICK_RADIUS;
                intent.movement = Vec2::new(offset.x, -offset.y).clamp_length_max(1.0);
            }
            Role::Look => intent.look += touch.delta() * LOOK_SPEED,
            // Dragging that starts on a button also turns the camera.
            Role::Button(action) => {
                intent.held[action as usize] = true;
                intent.look += touch.delta() * LOOK_SPEED;
            }
            Role::Slot => {}
        }
    }

    // Desktop: WASD, right-drag to look, F/G or Q/E to break and place, Space, Shift.
    let axis = |plus, minus| keys.pressed(plus) as i32 as f32 - keys.pressed(minus) as i32 as f32;
    let keyboard = Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS));
    if keyboard != Vec2::ZERO {
        intent.movement = keyboard.normalize();
    }
    if mouse.pressed(MouseButton::Right) {
        intent.look += motion.delta * LOOK_SPEED * 0.5;
    }
    for (action, key) in ACTIONS.into_iter().zip([KeyCode::KeyQ, KeyCode::KeyE, KeyCode::Space, KeyCode::ShiftLeft]) {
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
    for i in 0..4 {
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

/// Rebuilt whenever the screen size changes.
pub fn build_hud(
    mut commands: Commands,
    window: Single<&Window>,
    old: Query<Entity, With<Hud>>,
    atlas: Res<crate::player::Atlas>,
    mut last: Local<Vec2>,
) {
    let screen = Vec2::new(window.width(), window.height());
    if screen == *last {
        return;
    }
    *last = screen;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let root = commands
        .spawn((Hud, Node { width: percent(100), height: percent(100), ..default() }))
        .id();
    commands.entity(root).with_children(|hud| {
        hud.spawn((StickBase, circle(stick_center(screen), STICK_RADIUS, INK, PARCHMENT)));
        hud.spawn((Knob, circle(stick_center(screen), 26.0, PARCHMENT, GOLD)));
        for action in ACTIONS {
            let (center, radius) = button(action, screen);
            let label = match action {
                Action::Break => "Break",
                Action::Place => "Place",
                Action::Jump => "Jump",
                Action::Crouch => "Crouch",
            };
            hud.spawn((action, circle(center, radius, INK, PARCHMENT))).with_child((
                Text::new(label),
                TextFont { font_size: FontSize::Px(14.0), ..default() },
                TextColor(PARCHMENT),
            ));
        }
        let left = (screen.x - HOTBAR.len() as f32 * SLOT) * 0.5;
        for index in 0..HOTBAR.len() {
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
                if let Some(id) = HOTBAR[index] {
                    slot.spawn((
                        ImageNode::new(atlas.0.clone()).with_rect(crate::render::tile_rect(id as usize - 1, 1)),
                        Node { width: percent(100), height: percent(100), ..default() },
                    ));
                }
            });
        }
        // Crosshair.
        hud.spawn(circle(screen * 0.5, 3.0, Color::WHITE, INK));
    });
}

pub fn update_hud(
    intent: Res<Intent>,
    window: Single<&Window>,
    mut knob: Query<&mut Node, With<Knob>>,
    mut buttons: Query<(&Action, &mut BackgroundColor)>,
    mut slots: Query<(&Slot, &mut BorderColor)>,
) {
    let center = stick_center(Vec2::new(window.width(), window.height()));
    let at = center + Vec2::new(intent.movement.x, -intent.movement.y) * STICK_RADIUS;
    for mut node in &mut knob {
        node.left = px(at.x - 26.0);
        node.top = px(at.y - 26.0);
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
        for a in ACTIONS {
            let (ca, ra) = button(a, screen);
            assert!(matches!(role_for(ca, screen, 5), Some(Role::Button(found)) if found == a));
            for b in ACTIONS.into_iter().filter(|b| *b != a) {
                let (cb, rb) = button(b, screen);
                assert!(ca.distance(cb) > ra + rb, "{a:?} overlaps {b:?}");
            }
            assert!(slot_at(ca, screen, 7).is_none());
        }
        assert!(matches!(role_for(stick_center(screen), screen, 5), Some(Role::Stick)));
        assert!(matches!(role_for(Vec2::new(500.0, 150.0), screen, 5), Some(Role::Look)));
    }
}
