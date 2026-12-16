pub mod breaking;
pub mod avatar;
pub mod character;
pub mod outfit;
pub mod object_render;
pub mod objects;
pub mod shapes;
pub mod cave_light;
pub mod clock;
pub mod commands;
pub mod generate;
pub mod mods;
pub mod package;
pub mod worlds;
pub mod worlds_ui;
pub mod noise;
pub mod save;
pub mod water;
pub mod world;

mod console;
mod keyboard;
mod controls;
mod horizon;
mod lighting;
mod particles;
mod inventory;
pub mod material;
mod menu;
mod player;
pub mod settings;
mod settings_ui;
mod render;
mod scale;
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
        .add_plugins(
            DefaultPlugins
                .set(TaskPoolPlugin { task_pool_options: stream::thread_pools() })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Your World".into(),
                        #[cfg(target_os = "android")]
                        mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((FrameTimeDiagnosticsPlugin::default(), material::BlockMaterialPlugin, sky::SkyPlugin, particles::ParticlePlugin, console::ConsolePlugin, breaking::BreakingPlugin, character::CharacterPlugin, outfit::OutfitPlugin, object_render::ObjectPlugin, inventory::InventoryPlugin))
        .insert_resource(WinitSettings::game())
        .insert_resource(ClearColor(Color::srgb(0.55, 0.77, 0.97)))
        .init_resource::<lighting::Quality>()
        .insert_resource(bevy::light::DirectionalLightShadowMap { size: 1024 })
        .insert_resource(settings::Settings::load())
        .init_resource::<menu::Theme>()
        .init_resource::<settings_ui::OpenTab>()
        .init_resource::<worlds_ui::WorldsUi>()
        .init_resource::<player::PendingWorld>()
        .init_resource::<menu::Screen>()
        .init_resource::<controls::Editing>()
        .init_resource::<controls::Intent>()
        .init_resource::<controls::Fingers>()
        .add_systems(PreStartup, render::detect_layer_limit)
        .add_systems(Startup, (player::setup, player::load_world, sky::spawn, lighting::spawn, particles::spawn, worlds_ui::dev_screen).chain())
        .add_observer(menu::activate)
        .add_observer(settings_ui::press)
        .add_observer(worlds_ui::press)
        .add_systems(
            Update,
            (
                player::load_world.run_if(player::pending),
                worlds_ui::sync_drafts,
                menu::show,
                menu::highlight,
                menu::sync_hud,
                settings_ui::refresh_values,
                settings_ui::update_hint,
                settings_ui::drag_controls.run_if(settings_ui::editing),
                settings::save_settings,
                settings::apply_fov,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                controls::build_hud.run_if(menu::hud_visible),
                controls::read_input.run_if(menu::playing),
                clock::tick_clock,
                menu::drift.run_if(menu::in_menu),
                player::move_player.run_if(menu::playing),
                sky::update,
                scale::apply_scale,
                lighting::update,
                lighting::apply_ssao,
                particles::update,
                player::edit_blocks.run_if(menu::playing),
                player::run_mods.run_if(menu::playing),
                stream::flow_water,
                stream::stream_chunks,
                stream::hide_caves,
                stream::auto_quality,
                player::show_status.run_if(menu::playing),
                controls::update_hud.run_if(menu::hud_visible),
                save::autosave.run_if(menu::playing),
            )
                .chain(),
        )
        .add_systems(Update, (horizon::stream_horizon, horizon::fit_camera, cave_light::update_glow))
        .run();
}
