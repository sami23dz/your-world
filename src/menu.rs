//! The main menu: three buttons over a slow flight around the world, which keeps
//! running (clouds, sun, wind in the leaves) behind it. The settings screens and the
//! control editor use the same panel style and the same flight.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, ActivateOnPress, Button},
};

use crate::controls::Editing;
use crate::player::Player;
use crate::save::PlayerState;
use crate::settings::{Settings, Tab};
use crate::settings_ui;
use crate::stream::Terrain;
use crate::worlds_ui::{self, WorldsUi};
use crate::world::HEIGHT;

/// The time of day the menu starts at: a bright morning, whatever time the world was left at.
pub const MENU_TIME: f32 = 0.36;
const RADIUS: f32 = 34.0;
/// Radians per second: one lap takes about three minutes.
const SPEED: f32 = 0.035;
/// How far above the highest ground ahead the camera stays.
const CLEARANCE: f32 = 10.0;

/// How the menus look. Everything about their appearance is here and nothing about what
/// they do, so a theme can restyle the menus without being able to change a setting.
#[derive(Resource, Clone, Debug)]
pub struct Theme {
    pub panel: Color,
    pub button: Color,
    pub edge: Color,
    pub text: Color,
    pub glow: Color,
    /// Button fill while lit; kept dark so the text stays readable.
    pub lit_fill: Color,
    pub glow_halo: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            panel: Color::srgba(0.0, 0.0, 0.0, 0.55),
            button: Color::srgba(0.0, 0.0, 0.0, 0.35),
            edge: Color::srgba(1.0, 1.0, 1.0, 0.35),
            text: Color::srgb(0.96, 0.96, 0.96),
            glow: Color::srgba(1.0, 1.0, 1.0, 0.9),
            lit_fill: Color::srgba(0.0, 0.0, 0.0, 0.85),
            glow_halo: Color::srgba(1.0, 1.0, 1.0, 0.6),
        }
    }
}

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    Menu,
    Settings,
    /// The list of worlds, opened by Play.
    Worlds,
    NewWorld,
    EditWorld,
    /// Moving and resizing the touch controls, over the live flyover.
    EditHud,
    Playing,
    /// The command line is open over the live game: the world keeps running, the player stands still.
    Console,
    /// The backpack is open over the live game: the world keeps running, the player stands still.
    Inventory,
}

pub fn playing(screen: Res<Screen>) -> bool {
    *screen == Screen::Playing
}

pub fn in_menu(screen: Res<Screen>) -> bool {
    !matches!(*screen, Screen::Playing | Screen::Console | Screen::Inventory)
}

/// The on-screen controls are shown while playing and while being edited.
pub fn hud_visible(screen: Res<Screen>) -> bool {
    matches!(*screen, Screen::Playing | Screen::EditHud | Screen::Console)
}

/// Where the menu's flight circles: where the player was left.
#[derive(Resource, Clone, Copy)]
pub struct Home {
    pub player: PlayerState,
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

/// A button that glows white under the pointer or finger.
#[derive(Component)]
pub struct Glow;

/// Marks a button that stays lit, such as the open tab.
#[derive(Component)]
pub struct Active;

/// The full-screen layer every menu page is built on.
pub fn root(position: (JustifyContent, AlignItems), padding: UiRect) -> impl Bundle {
    (
        MenuUi,
        Node {
            width: percent(100),
            height: percent(100),
            justify_content: position.0,
            align_items: position.1,
            padding,
            ..default()
        },
    )
}

/// The black panel menus sit on.
pub fn panel(theme: &Theme, gap: f32, padding: UiRect) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: px(gap),
            padding,
            border: UiRect::all(px(2)),
            ..default()
        },
        BackgroundColor(theme.panel),
        BorderColor::all(theme.edge),
    )
}

/// A sharp-cornered button. Add a component to say what it does.
pub fn button(theme: &Theme, width: f32, height: f32) -> impl Bundle {
    (
        Button,
        ActivateOnPress,
        Hovered::default(),
        Glow,
        Node {
            width: px(width),
            height: px(height),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            ..default()
        },
        BackgroundColor(theme.button),
        BorderColor::all(theme.edge),
        BoxShadow::new(Color::NONE, px(0), px(0), px(1), px(10)),
    )
}

pub fn label(theme: &Theme, text: impl Into<String>, size: f32) -> impl Bundle {
    (Text::new(text), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(theme.text))
}

/// Small version number, bottom right.
fn version(theme: &Theme) -> impl Bundle {
    (
        Text::new(format!("v{}", env!("CARGO_PKG_VERSION"))),
        TextFont { font_size: FontSize::Px(12.0), ..default() },
        TextColor(theme.text.with_alpha(0.7)),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, right: px(12), bottom: px(8), ..default() },
    )
}

fn spawn_main(commands: &mut Commands, theme: &Theme) {
    commands
        .spawn(root((JustifyContent::FlexStart, AlignItems::FlexEnd), UiRect::all(px(24))))
        .with_children(|root| {
            root.spawn(version(theme));
            root.spawn(panel(theme, 10.0, UiRect::axes(px(34), px(24)))).with_children(|panel| {
                panel.spawn((
                    label(theme, "Your World", 44.0),
                    TextShadow::default(),
                    Node { margin: UiRect::bottom(px(10)), ..default() },
                ));
                for (name, choice) in [("Play", Choice::Play), ("Settings", Choice::Settings), ("Quit", Choice::Quit)] {
                    panel.spawn((button(theme, 230.0, 46.0), choice)).with_child(label(theme, name, 20.0));
                }
            });
        });
}

/// Builds the current page whenever the screen or the open settings tab changes.
pub fn show(
    mut commands: Commands,
    screen: Res<Screen>,
    tab: Res<settings_ui::OpenTab>,
    settings: Res<Settings>,
    theme: Res<Theme>,
    old: Query<Entity, With<MenuUi>>,
    worlds: Res<WorldsUi>,
    mut shown: Local<Option<(Screen, Tab, u32)>>,
) {
    if *shown == Some((*screen, tab.0, worlds.rev)) {
        return;
    }
    *shown = Some((*screen, tab.0, worlds.rev));
    for entity in &old {
        commands.entity(entity).despawn();
    }
    match *screen {
        Screen::Menu => spawn_main(&mut commands, &theme),
        Screen::Settings => settings_ui::spawn_settings(&mut commands, &theme, tab.0, &settings),
        Screen::EditHud => settings_ui::spawn_editor(&mut commands, &theme),
        Screen::Worlds => worlds_ui::spawn_list(&mut commands, &theme, &worlds),
        Screen::NewWorld | Screen::EditWorld => worlds_ui::spawn_form(&mut commands, &theme, &worlds),
        Screen::Playing | Screen::Console | Screen::Inventory => {}
    }
}

/// The HUD only shows while playing or being edited; the chat hides it so its keys are not covered.
pub fn sync_hud(screen: Res<Screen>, mut hud: Query<&mut Visibility, With<crate::controls::Hud>>) {
    let want = if matches!(*screen, Screen::Playing | Screen::EditHud) { Visibility::Inherited } else { Visibility::Hidden };
    for mut visibility in &mut hud {
        visibility.set_if_neq(want);
    }
}

/// A button under the pointer or finger glows white, and so does the open tab.
pub fn highlight(
    theme: Res<Theme>,
    mut buttons: Query<(&mut BackgroundColor, &mut BorderColor, &mut BoxShadow, &Hovered, Has<Pressed>, Has<Active>), With<Glow>>,
) {
    for (mut fill, mut edge, mut glow, hovered, pressed, active) in &mut buttons {
        let lit = pressed || hovered.get() || active;
        let (want_fill, want_edge, want_glow) = if lit {
            (theme.lit_fill, theme.glow, if active && !hovered.get() && !pressed { Color::NONE } else { theme.glow_halo })
        } else {
            (theme.button, theme.edge, Color::NONE)
        };
        if fill.0 != want_fill || edge.top != want_edge {
            fill.0 = want_fill;
            *edge = BorderColor::all(want_edge);
            *glow = BoxShadow::new(want_glow, px(0), px(0), px(1), px(10));
        }
    }
}

/// A menu button was pressed.
pub fn activate(
    event: On<Activate>,
    choices: Query<&Choice>,
    mut screen: ResMut<Screen>,
    mut exit: MessageWriter<AppExit>,
    mut worlds: ResMut<WorldsUi>,
    mut editing: ResMut<Editing>,
) {
    let Ok(choice) = choices.get(event.entity) else { return };
    match choice {
        Choice::Play => {
            worlds.open_list(None);
            *screen = Screen::Worlds;
        }
        Choice::Settings => *screen = Screen::Settings,
        Choice::Back => {
            *editing = Editing::default();
            *screen = Screen::Menu;
        }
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
    use crate::clock::Clock;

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
