//! The first-person player and the world's chunk entities.

use bevy::prelude::*;

use crate::controls::{Action, Intent};
use crate::world::{CHUNK, CHUNKS, CROUCH_HEIGHT, STAND_HEIGHT, WIDTH, World};
use crate::{Blocks, mods, render};

const REACH: f32 = 6.0;
const REPEAT: f32 = 0.25;

#[derive(Resource)]
pub struct Terrain {
    world: World,
    chunks: Vec<Entity>,
    dirty: Vec<bool>,
    material: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct Atlas(pub Handle<Image>);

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
    let world = World::flat(&registry.layers);
    let ground: u32 = registry.layers.iter().map(|l| l.1).sum();
    let atlas = images.add(render::atlas(&registry.blocks));
    commands.insert_resource(Atlas(atlas.clone()));
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(atlas),
        // Holes in leaves are cut out, which is much cheaper than blending.
        alpha_mode: AlphaMode::Mask(0.5),
        // Face shading is baked into vertex colors: cheap on phones.
        unlit: true,
        ..default()
    });
    let count = (CHUNKS * CHUNKS) as usize;
    let chunks = (0..count).map(|_| commands.spawn(Transform::default()).id()).collect();
    commands.insert_resource(Terrain { world, chunks, dirty: vec![true; count], material });
    commands.insert_resource(Blocks(registry.blocks));

    let player = Player {
        feet: Vec3::new(WIDTH as f32 / 2.0 + 0.5, ground as f32, WIDTH as f32 / 2.0 + 0.5),
        pitch: -0.35,
        height: STAND_HEIGHT,
        since_jump_tap: 1.0,
        ..default()
    };
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 70f32.to_radians(), ..default() }),
        DistanceFog {
            color: Color::srgb(0.55, 0.77, 0.97),
            falloff: FogFalloff::Linear { start: 40.0, end: 110.0 },
            ..default()
        },
        Transform::from_translation(player.feet + Vec3::Y * 1.6),
        // MSAA crashes some Android GPUs.
        #[cfg(target_os = "android")]
        Msaa::Off,
        player,
    ));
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
    let jump = intent.held[Action::Jump as usize];
    let crouch = intent.held[Action::Crouch as usize];

    let wanted = if crouch && !player.flying { CROUCH_HEIGHT } else { STAND_HEIGHT };
    // Stay crouched under a low ceiling.
    if wanted < player.height || !terrain.world.collides(player.feet, wanted) {
        player.height = wanted;
    }

    let speed = if player.flying { 9.0 } else if player.height < STAND_HEIGHT { 2.0 } else { 4.5 };
    let turn = Quat::from_rotation_y(player.yaw);
    let walk = turn * Vec3::new(intent.movement.x, 0.0, -intent.movement.y) * speed;

    if player.flying {
        player.fall = (jump as i32 - crouch as i32) as f32 * 7.0;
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
        if !World::inside(cell) || (id != 0 && World::overlaps_player(cell, player.feet, player.height)) {
            continue;
        }
        terrain.world.set(cell, id);
        // Redraw this chunk, and neighbours if the block sits on their border.
        // (Corner shadows reach diagonal neighbours too.)
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            let n = cell + IVec3::new(dx, 0, dz);
            if World::inside(n) {
                let index = (n.z / CHUNK * CHUNKS + n.x / CHUNK) as usize;
                terrain.dirty[index] = true;
            }
        }
        break;
    }
}

pub fn rebuild_chunks(
    mut commands: Commands,
    mut terrain: ResMut<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    blocks: Res<Blocks>,
) {
    for index in 0..terrain.chunks.len() {
        if !terrain.dirty[index] {
            continue;
        }
        terrain.dirty[index] = false;
        let (cx, cz) = (index as i32 % CHUNKS, index as i32 / CHUNKS);
        let mut entity = commands.entity(terrain.chunks[index]);
        // The old bounding box would be stale, so let Bevy compute a new one.
        entity.remove::<(Mesh3d, bevy::camera::primitives::Aabb)>();
        if let Some(mesh) = render::chunk_mesh(&terrain.world, cx, cz, &blocks.0) {
            entity.insert((Mesh3d(meshes.add(mesh)), MeshMaterial3d(terrain.material.clone())));
        }
    }
}
