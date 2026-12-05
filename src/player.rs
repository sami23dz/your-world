//! The first-person player.

use std::time::{SystemTime, UNIX_EPOCH};

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

use crate::controls::{Action, Intent};
use crate::stream::{Terrain, VIEW};
use crate::world::{CHUNK, CROUCH_HEIGHT, STAND_HEIGHT, World, chunk_of};
use crate::{Blocks, generate::Generator, mods, render};

const REACH: f32 = 6.0;
const REPEAT: f32 = 0.25;
const SKY: Color = Color::srgb(0.55, 0.77, 0.97);

#[derive(Resource)]
pub struct Atlas(pub Handle<Image>);

#[derive(Component)]
pub struct Status;

#[derive(Component, Default)]
pub struct Player {
    feet: Vec3,
    yaw: f32,
    pitch: f32,
    fall: f32,
    height: f32,
    flying: bool,
    grounded: bool,
    since_jump_tap: f32,
    cooldown: [f32; 2],
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let registry = mods::base_mod().unwrap_or_else(|error| {
        error!("Base mod failed: {error:?}");
        commands.spawn(Text::new(format!("Base mod FAILED: {error:?}")));
        mods::Registry::default()
    });
    // A new world every launch. YW_SEED repeats one on desktop.
    let seed = std::env::var("YW_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 % 1_000_000_000)
        });
    info!("World seed {seed}");
    let generator = Generator::new(seed, &registry);
    let spawn = generator.spawn();

    let atlas = images.add(render::atlas(&registry.blocks));
    commands.insert_resource(Atlas(atlas.clone()));
    // Face shading is baked into vertex colors (unlit): cheap on phones.
    let solid = materials.add(StandardMaterial {
        base_color_texture: Some(atlas.clone()),
        // Holes in leaves are cut out, which is much cheaper than blending.
        alpha_mode: AlphaMode::Mask(0.5),
        unlit: true,
        ..default()
    });
    let water = materials.add(StandardMaterial {
        base_color_texture: Some(atlas),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(Terrain::new(generator, registry.id("water"), [solid, water]));
    commands.insert_resource(Blocks(registry.blocks));

    let player = Player {
        feet: spawn.as_vec3() + Vec3::new(0.5, 0.0, 0.5),
        pitch: -0.1,
        height: STAND_HEIGHT,
        since_jump_tap: 1.0,
        ..default()
    };
    let far = (VIEW * CHUNK) as f32;
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 70f32.to_radians(), ..default() }),
        DistanceFog {
            color: SKY,
            falloff: FogFalloff::Linear { start: far * 0.55, end: far * 0.98 },
            ..default()
        },
        Transform::from_translation(player.feet + Vec3::Y * 1.6),
        // MSAA crashes some Android GPUs.
        #[cfg(target_os = "android")]
        Msaa::Off,
        player,
    ));
    commands.spawn((
        Status,
        Text::default(),
        TextFont { font_size: FontSize::Px(13.0), ..default() },
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, top: px(10), left: px(40), ..default() },
    ));
}

pub fn show_status(
    time: Res<Time>,
    mut wait: Local<f32>,
    diagnostics: Res<DiagnosticsStore>,
    terrain: Res<Terrain>,
    player: Single<&Player>,
    mut text: Single<&mut Text, With<Status>>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.5;
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let p = player.feet.floor().as_ivec3();
    let column = terrain.generator.column(p.x, p.z);
    text.0 = format!(
        "Seed {}   FPS {fps:.0}\n{} {} {}   {:?}",
        terrain.generator.seed, p.x, p.y, p.z, column.biome
    );
}

pub fn move_player(
    time: Res<Time>,
    intent: Res<Intent>,
    terrain: Res<Terrain>,
    player: Single<(&mut Player, &mut Transform)>,
) {
    let (mut player, mut transform) = player.into_inner();
    // Long frames (app resume) must not teleport the player.
    let dt = time.delta_secs().min(0.05);
    player.yaw -= intent.look.x;
    player.pitch = (player.pitch - intent.look.y).clamp(-1.54, 1.54);

    // Double-tap jump toggles flying.
    player.since_jump_tap += dt;
    if intent.pressed[Action::Jump as usize] {
        if player.since_jump_tap < 0.35 {
            player.flying = !player.flying;
            player.fall = 0.0;
            player.since_jump_tap = 1.0;
        } else {
            player.since_jump_tap = 0.0;
        }
    }
    // Hold still until the ground under the player has been generated.
    if !terrain.world.loaded(chunk_of(player.feet.floor().as_ivec3())) {
        transform.translation = player.feet + Vec3::Y * (player.height - 0.2);
        return;
    }
    let body = (player.feet + Vec3::Y * 0.6).floor().as_ivec3();
    let swimming = !player.flying && terrain.world.get(body) == terrain.world.water;
    let jump = intent.held[Action::Jump as usize];
    let crouch = intent.held[Action::Crouch as usize];

    let wanted = if crouch && !player.flying { CROUCH_HEIGHT } else { STAND_HEIGHT };
    // Stay crouched under a low ceiling.
    if wanted < player.height || !terrain.world.collides(player.feet, wanted) {
        player.height = wanted;
    }

    let speed = if player.flying { 14.0 } else if swimming { 2.8 } else if player.height < STAND_HEIGHT { 2.0 } else { 4.5 };
    let turn = Quat::from_rotation_y(player.yaw);
    let walk = turn * Vec3::new(intent.movement.x, 0.0, -intent.movement.y) * speed;

    if player.flying {
        player.fall = (jump as i32 - crouch as i32) as f32 * 10.0;
    } else if swimming {
        // Sink slowly; Jump rises and is strong enough to climb out.
        let target = if jump { 4.5 } else if crouch { -4.0 } else { -1.5 };
        player.fall += (target - player.fall) * (dt * 8.0).min(1.0);
    } else {
        if jump && player.grounded {
            player.fall = 8.2;
        }
        player.fall = (player.fall - 26.0 * dt).max(-40.0);
    }

    let mut feet = player.feet;
    let height = player.height;
    let blocked = terrain.world.slide(&mut feet, (walk + Vec3::Y * player.fall) * dt, height);
    player.feet = feet;
    player.grounded = blocked[1] && player.fall <= 0.0;
    // Landing ends flight.
    if player.flying && player.grounded && crouch {
        player.flying = false;
    }
    if blocked[1] {
        player.fall = 0.0;
    }

    transform.translation = player.feet + Vec3::Y * (player.height - 0.2);
    transform.rotation = turn * Quat::from_rotation_x(player.pitch);
}

pub fn edit_blocks(
    time: Res<Time>,
    intent: Res<Intent>,
    mut terrain: ResMut<Terrain>,
    player: Single<(&mut Player, &Transform)>,
    mut gizmos: Gizmos,
) {
    let (mut player, transform) = player.into_inner();
    let target = terrain.world.raycast(transform.translation, *transform.forward(), REACH);
    if let Some((hit, _)) = target {
        gizmos.cube(
            Transform::from_translation(hit.as_vec3() + 0.5).with_scale(Vec3::splat(1.01)),
            Color::srgb(0.1, 0.08, 0.14),
        );
    }
    for (slot, action) in [Action::Break, Action::Place].into_iter().enumerate() {
        player.cooldown[slot] -= time.delta_secs();
        let i = action as usize;
        let go = intent.pressed[i] || (intent.held[i] && player.cooldown[slot] <= 0.0);
        let Some((hit, front)) = target.filter(|_| go) else { continue };
        player.cooldown[slot] = REPEAT;
        let (cell, id) = match action {
            Action::Break => (hit, 0),
            _ => (front, intent.selected as u8 + 1),
        };
        if id != 0 && World::overlaps_player(cell, player.feet, player.height) {
            continue;
        }
        terrain.edit(cell, id);
        break;
    }
}

impl Player {
    pub fn feet(&self) -> Vec3 {
        self.feet
    }
}
