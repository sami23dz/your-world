pub mod mods;
pub mod world;

mod controls;
mod player;
mod render;

#[cfg(target_os = "android")]
use bevy::window::WindowMode;
use bevy::{prelude::*, winit::WinitSettings};

use mods::BlockType;

#[derive(Resource)]
pub struct Blocks(pub Vec<BlockType>);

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
        .insert_resource(ClearColor(Color::srgb(0.55, 0.77, 0.97)))
        .init_resource::<controls::Intent>()
        .init_resource::<controls::Fingers>()
        .add_systems(Startup, player::setup)
        .add_systems(
            Update,
            (
                controls::build_hud,
                controls::read_input,
                player::move_player,
                player::edit_blocks,
                player::rebuild_chunks,
                controls::update_hud,
            )
                .chain(),
        )
        .run();
}
