//! The main menu: three buttons over a slow flight around the world, which keeps
//! running (clouds, sun, wind in the leaves) behind it.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, ActivateOnPress, Button},
};

use crate::clock::Clock;
use crate::controls::{GOLD, INK, Intent, PARCHMENT};
use crate::player::{Player, Status};
use crate::save::PlayerState;
use crate::stream::Terrain;
use crate::world::HEIGHT;

/// The time of day the menu starts at: a bright morning, whatever time the world was left at.
pub const MENU_TIME: f32 = 0.36;
const RADIUS: f32 = 34.0;
/// Radians per second: one lap takes about three minutes.
const SPEED: f32 = 0.035;
/// How far above the highest ground ahead the camera stays.
const CLEARANCE: f32 = 10.0;

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Menu,
    Settings,
    Playing,
}

pub fn playing(screen: Res<Screen>) -> bool {
    *screen == Screen::Playing
}

pub fn in_menu(screen: Res<Screen>) -> bool {
    *screen != Screen::Playing
}

/// Where Play drops the player, and the time of day the world was left at.
#[derive(Resource, Clone, Copy)]
pub struct Home {
    pub player: PlayerState,
    pub time: f32,
}

#[derive(Component)]
pub struct MenuUi;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Play,
    Settings,
    Quit,
    Back,
}

fn spawn_panel(commands: &mut Commands, title: &str, choices: &[(&str, Choice)]) {
    commands
        .spawn((
            MenuUi,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(12),
                    padding: UiRect::axes(px(34), px(24)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(14)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.12, 0.09, 0.16, 0.42)),
                BorderColor::all(PARCHMENT),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(title),
                    TextFont { font_size: FontSize::Px(44.0), ..default() },
                    TextColor(PARCHMENT),
                    TextShadow::default(),
                    Node { margin: UiRect::bottom(px(10)), ..default() },
                ));
                for &(label, choice) in choices {
                    panel
                        .spawn((
                            Button,
                            ActivateOnPress,
                            Hovered::default(),
                            choice,
                            Node {
                                width: px(230),
                                height: px(46),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(10)),
                                ..default()
                            },
                            BackgroundColor(INK),
                            BorderColor::all(PARCHMENT),
                        ))
                        .with_child((
                            Text::new(label),
                            TextFont { font_size: FontSize::Px(20.0), ..default() },
                            TextColor(PARCHMENT),
                        ));
                }
            });
        });
}

/// Builds the menu whenever the screen changes.
pub fn show(mut commands: Commands, screen: Res<Screen>, old: Query<Entity, With<MenuUi>>, mut shown: Local<Option<Screen>>) {
    if *shown == Some(*screen) {
        return;
    }
    *shown = Some(*screen);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    match *screen {
        Screen::Menu => spawn_panel(
            &mut commands,
            "Your World",
            &[("Play", Choice::Play), ("Settings", Choice::Settings), ("Quit", Choice::Quit)],
        ),
        // Empty for now: it only has a way back.
        Screen::Settings => spawn_panel(&mut commands, "Settings", &[("Back", Choice::Back)]),
        Screen::Playing => {}
    }
}

/// Lights up the button under the pointer or finger.
pub fn highlight(mut buttons: Query<(&mut BackgroundColor, &Hovered, Has<Pressed>), With<Choice>>) {
    for (mut color, hovered, pressed) in &mut buttons {
        let want = if pressed || hovered.get() { GOLD.with_alpha(0.55) } else { INK };
        if color.0 != want {
            color.0 = want;
        }
    }
}

/// A menu button was pressed.
pub fn activate(
    event: On<Activate>,
    choices: Query<&Choice>,
    mut screen: ResMut<Screen>,
    mut exit: MessageWriter<AppExit>,
    home: Res<Home>,
    mut clock: ResMut<Clock>,
    mut intent: ResMut<Intent>,
    mut player: Single<&mut Player>,
    mut status: Single<&mut Visibility, With<Status>>,
) {
    let Ok(choice) = choices.get(event.entity) else { return };
    match choice {
        Choice::Play => {
            // The game goes on where it was left, at the time it was left.
            player.restore(home.player);
            *clock = Clock::new(home.time, clock.day_length);
            *intent = Intent::default();
            **status = Visibility::Inherited;
            *screen = Screen::Playing;
        }
        Choice::Settings => *screen = Screen::Settings,
        Choice::Back => *screen = Screen::Menu,
        Choice::Quit => {
            exit.write(AppExit::Success);
        }
    }
}

/// A point on the circle around `center`.
pub fn orbit(center: Vec3, angle: f32) -> Vec2 {
    Vec2::new(center.x + angle.cos() * RADIUS, center.z + angle.sin() * RADIUS)
}

/// Flies the camera in a slow circle around the player's home, always above the ground,
/// so the world around it streams in exactly as it does in the game.
pub fn drift(
    time: Res<Time>,
    home: Res<Home>,
    terrain: Res<Terrain>,
    mut angle: Local<f32>,
    mut height: Local<f32>,
    player: Single<(&mut Player, &mut Transform)>,
) {
    let (mut player, mut transform) = player.into_inner();
    let dt = time.delta_secs().min(0.1);
    *angle += dt * SPEED;
    let center = home.player.feet;
    // The top of whatever stands here: ground, water or the crown of a tower-sized tree.
    let ground = |p: Vec2| {
        let (x, z) = (p.x.floor() as i32, p.y.floor() as i32);
        let column = terrain.generator.column(x, z);
        let base = column.height.max(column.water);
        let top = (base..(base + 64).min(HEIGHT - 1)).rev().find(|&y| terrain.world.get(IVec3::new(x, y, z)) != 0);
        top.map_or(base, |y| y + 1) as f32
    };
    // Look ahead along the path, so the camera rises before it reaches a cliff.
    let ahead = (0..4).map(|i| ground(orbit(center, *angle + i as f32 * 0.12))).fold(f32::MIN, f32::max);
    let want = ahead + CLEARANCE;
    *height = if *height == 0.0 { want } else { *height + (want - *height) * (1.0 - (-dt * 1.5).exp()) };
    let at = orbit(center, *angle);
    let position = Vec3::new(at.x, *height, at.y);
    let target = Vec3::new(center.x, ground(Vec2::new(center.x, center.z)) + 8.0, center.z);
    *transform = Transform::from_translation(position).looking_at(target, Vec3::Y);
    player.hover(position - Vec3::Y * 1.4);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_circles_its_home() {
        let center = Vec3::new(100.0, 70.0, -40.0);
        for step in 0..20 {
            let p = orbit(center, step as f32 * 0.3);
            assert!((p.distance(Vec2::new(center.x, center.z)) - RADIUS).abs() < 0.01);
        }
        // One lap takes a few minutes, not seconds.
        assert!((std::f32::consts::TAU / SPEED) > 120.0);
    }

    #[test]
    fn the_menu_starts_in_daylight() {
        assert!(Clock::new(MENU_TIME, 600.0).daylight() > 0.9);
    }
}
