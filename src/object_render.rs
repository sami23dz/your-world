//! Draws the objects of `objects.rs`: one mesh per object, lit like any 3D thing, redrawn when the
//! set of objects changes. Separate from the chunk meshes on purpose (no shared code with
//! `render.rs`). Next steps: group by chunk, draw only what is near, wind on leaves.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::clock::Clock;
use crate::objects::{Objects, TILES, builtin};
use crate::shapes::hash;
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
    mut images: ResMut<Assets<Image>>,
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
            let mut image = Image::new(
                Extent3d { width: TILES * 16, height: 16, depth_or_array_layers: 1 },
                TextureDimension::D2,
                strip_pixels(),
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::nearest());
            let handle = materials.add(StandardMaterial { base_color: Color::WHITE, base_color_texture: Some(images.add(image)), unlit: true, ..default() });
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

/// The texture strip, `TILES` tiles of 16x16 pixels side by side: bark, the cut end of a log, leaves.
pub fn strip_pixels() -> Vec<u8> {
    let w = TILES as usize * 16;
    let mut px = vec![255u8; w * 16 * 4];
    let mut put = |tile: usize, x: usize, y: usize, c: [f32; 3]| {
        let i = (y * w + tile * 16 + x) * 4;
        for k in 0..3 {
            px[i + k] = c[k].clamp(0.0, 255.0) as u8;
        }
    };
    let mixc = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    for y in 0..16 {
        for x in 0..16 {
            // Bark: vertical grain, a few dark cracks and knots.
            let grain = 0.25 + 0.5 * hash(11, x as u32) + 0.12 * (hash(13, (x * 5 + y / 4) as u32) - 0.5);
            let mut t = grain + 0.1 * (hash(12, (x * 16 + y) as u32) - 0.5);
            if hash(14, (x * 16 + y) as u32) < 0.07 || (x % 5 == 2 && hash(15, (y / 3) as u32) < 0.35) {
                t -= 0.28;
            }
            put(0, x, y, mixc([52.0, 36.0, 24.0], [122.0, 88.0, 55.0], t.clamp(0.0, 1.0)));
            // Log end: square rings round a pale middle, bark at the edge.
            let ring = (x as i32 * 2 - 15).abs().max((y as i32 * 2 - 15).abs()) / 2;
            let c = if ring >= 7 {
                [84.0, 58.0, 36.0]
            } else if ring % 2 == 0 {
                [186.0, 148.0, 98.0]
            } else {
                [152.0, 114.0, 72.0]
            };
            let n = 8.0 * (hash(16, (x * 16 + y) as u32) - 0.5);
            put(1, x, y, [c[0] + n, c[1] + n, c[2] + n]);
            // Leaves: green with lighter and darker flecks in small clumps.
            let clump = hash(17, ((x / 2) * 8 + y / 2) as u32);
            let fleck = hash(18, (x * 16 + y) as u32);
            let t = if fleck < 0.14 { 0.0 } else if fleck > 0.9 { 1.0 } else { 0.35 + 0.4 * clump };
            put(2, x, y, mixc([46.0, 96.0, 38.0], [138.0, 190.0, 80.0], t));
        }
    }
    px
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_has_a_dark_bark_a_paler_log_end_and_green_leaves() {
        let px = strip_pixels();
        assert_eq!(px.len(), (TILES as usize * 16) * 16 * 4);
        let mean = |tile: usize| -> [f32; 3] {
            let mut sum = [0.0; 3];
            for y in 0..16 {
                for x in 0..16 {
                    let i = (y * TILES as usize * 16 + tile * 16 + x) * 4;
                    for k in 0..3 {
                        sum[k] += px[i + k] as f32 / 256.0;
                    }
                }
            }
            sum
        };
        let (bark, end, leaf) = (mean(0), mean(1), mean(2));
        assert!(bark[0] > bark[2] && end[0] + end[1] > bark[0] + bark[1]);
        assert!(leaf[1] > leaf[0] && leaf[1] > leaf[2]);
        assert!(px.chunks(4).all(|p| p[3] == 255));
    }
}
