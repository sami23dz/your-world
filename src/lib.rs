pub mod mods;

#[cfg(target_os = "android")]
use bevy::window::WindowMode;
use bevy::{prelude::*, winit::WinitSettings};

#[derive(Component)]
struct Spin;

#[bevy_main]
pub fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Your World".into(),
                #[cfg(target_os = "android")]
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(WinitSettings::game())
        .insert_resource(ClearColor(Color::srgb(0.45, 0.7, 0.95)))
        .add_systems(Startup, setup)
        .add_systems(Update, spin)
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (status, color) = match mods::run_mod(include_str!("../mods/hello.wat")) {
        Ok(out) => (
            format!("Mod OK: {}", out.messages.join(", ")),
            out.cube_color.unwrap_or([0.5, 0.5, 0.5]),
        ),
        Err(e) => (format!("Mod FAILED: {e:?}"), [1.0, 0.0, 0.0]),
    };
    info!("{status}");

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::default())),
        MeshMaterial3d(materials.add(Color::srgb(color[0], color[1], color[2]))),
        Spin,
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 6.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 1.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
        // MSAA crashes some Android GPUs.
        #[cfg(target_os = "android")]
        Msaa::Off,
    ));
    commands.spawn((
        Text::new(status),
        TextFont {
            font_size: FontSize::Px(22.0),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            top: px(32),
            left: px(32),
            right: px(32),
            ..default()
        },
    ));
}

fn spin(time: Res<Time>, mut cubes: Query<&mut Transform, With<Spin>>) {
    for mut transform in &mut cubes {
        transform.rotate_y(time.delta_secs());
    }
}
