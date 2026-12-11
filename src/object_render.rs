//! Draws the objects of `objects.rs`: one mesh per object, lit like any 3D thing, redrawn when the
//! set of objects changes. Separate from the chunk meshes on purpose (no shared code with
//! `render.rs`). Next steps: group by chunk, draw only what is near, wind on leaves.

use bevy::prelude::*;

use crate::clock::Clock;
use crate::objects::{Objects, builtin};
use crate::stream::Terrain;
use crate::world::{HEIGHT, chunk_of};

pub struct ObjectPlugin;

impl Plugin for ObjectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Objects>().add_systems(Update, (screenshot_objects, sync, daylight).chain());
    }
}

#[derive(Component)]
struct Drawn;

/// The material, kept to dim it at night.
#[derive(Resource)]
struct Look(Handle<StandardMaterial>);

fn sync(
    objects: Res<Objects>,
    mut seen: Local<Option<u64>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    look: Option<Res<Look>>,
    old: Query<Entity, With<Drawn>>,
) {
    if *seen == Some(objects.version()) {
        return;
    }
    *seen = Some(objects.version());
    for e in &old {
        commands.entity(e).despawn();
    }
    let material = match look {
        Some(look) => look.0.clone(),
        None => {
            let handle = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
            commands.insert_resource(Look(handle.clone()));
            handle
        }
    };
    let defs = builtin();
    for o in objects.iter() {
        let Some(def) = defs.iter().find(|d| d.id == o.def) else { continue };
        let mut shape = (def.build)(o.seed);
        shape.place(o.turn as f32 * std::f32::consts::FRAC_PI_2, Vec3::ZERO);
        shape.bake_light(Vec3::new(0.45, 0.8, 0.35));
        commands.spawn((
            Drawn,
            Mesh3d(meshes.add(shape.mesh())),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(o.origin.as_vec3() + Vec3::new(0.5, 0.0, 0.5)),
        ));
    }
}

/// Objects are drawn without a light of their own (their light is baked into the colours); this
/// dims and cools them as the day ends, like the blocks.
fn daylight(clock: Option<Res<Clock>>, look: Option<Res<Look>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let (Some(clock), Some(look)) = (clock, look) else { return };
    let d = clock.daylight();
    if let Some(mut m) = materials.get_mut(&look.0) {
        m.base_color = Color::srgb(0.16 + 0.84 * d, 0.2 + 0.8 * d, 0.34 + 0.66 * d);
    }
}

/// For screenshots: `YW_OBJECTS=tree@-640,880,3;tree@-652,878` stands objects on the ground at those
/// x,z spots (optional seed after a third comma) once their chunk has loaded.
fn screenshot_objects(terrain: Option<Res<Terrain>>, mut objects: ResMut<Objects>, mut wanted: Local<Option<Vec<(String, IVec2, u32)>>>) {
    let Some(terrain) = terrain else { return };
    let list = wanted.get_or_insert_with(|| {
        let text = std::env::var("YW_OBJECTS").unwrap_or_default();
        text.split(';')
            .filter_map(|item| {
                let (name, at) = item.split_once('@')?;
                let n: Vec<i32> = at.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                Some((name.to_string(), IVec2::new(*n.first()?, *n.get(1)?), n.get(2).copied().unwrap_or(1) as u32))
            })
            .collect()
    });
    let defs = builtin();
    list.retain(|(name, at, seed)| {
        if !terrain.world.loaded(chunk_of(IVec3::new(at.x, 0, at.y))) {
            return true;
        }
        let top = (0..HEIGHT).rev().find(|y| terrain.world.solid(IVec3::new(at.x, *y, at.y))).unwrap_or(0);
        let _ = objects.place(&defs, name, IVec3::new(at.x, top + 1, at.y), 0, *seed, |_| false);
        false
    });
}
