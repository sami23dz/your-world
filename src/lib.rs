pub mod clock;
pub mod generate;
pub mod mods;
pub mod noise;
pub mod save;
pub mod water;
pub mod world;

mod controls;
#[allow(dead_code)]
mod horizon;
mod lighting;
mod particles;
mod material;
mod player;
mod render;
mod sky;
mod stream;

#[cfg(target_os = "android")]
use bevy::window::WindowMode;
use bevy::{diagnostic::FrameTimeDiagnosticsPlugin, prelude::*, winit::WinitSettings};

use mods::{BlockType, Registry};

#[derive(Resource)]
pub struct Blocks(pub Vec<BlockType>);

/// The loaded mods, asked about player actions and given time to run their logic.
#[derive(Resource)]
pub struct Rules(pub std::sync::Arc<Registry>);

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
        .add_plugins((FrameTimeDiagnosticsPlugin::default(), material::BlockMaterialPlugin, sky::SkyPlugin, particles::ParticlePlugin))
        .insert_resource(WinitSettings::game())
        .insert_resource(ClearColor(Color::srgb(0.55, 0.77, 0.97)))
        .init_resource::<lighting::Quality>()
        .insert_resource(bevy::light::DirectionalLightShadowMap { size: 1024 })
        .init_resource::<controls::Intent>()
        .init_resource::<controls::Fingers>()
        .add_systems(Startup, (player::setup, sky::spawn, lighting::spawn, particles::spawn).chain())
        .add_systems(
            Update,
            (
                controls::build_hud,
                controls::read_input,
                clock::tick_clock,
                player::move_player,
                sky::update,
                lighting::update,
                particles::update,
                player::edit_blocks,
                player::run_mods,
                stream::flow_water,
                stream::stream_chunks,
                stream::hide_caves,
                stream::auto_quality,
                player::show_status,
                controls::update_hud,
                save::autosave,
            )
                .chain(),
        )
        .run();
}
