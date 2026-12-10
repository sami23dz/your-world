//! Breaking blocks takes time: hold Break and cracks grow over the block, from the middle
//! out to the corners, and the block goes when they get there.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::image::{ImageSampler, ImageSamplerDescriptor};

use crate::worlds::Mode;

pub const STAGES: usize = 10;
const SIZE: usize = 16;

/// Which rules the world plays by.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct GameMode(pub Mode);

impl Default for GameMode {
    fn default() -> Self {
        GameMode(Mode::Creative)
    }
}

impl GameMode {
    /// Creative breaks at once; the others take the block's time.
    pub fn instant(self) -> bool {
        self.0 == Mode::Creative
    }
}

/// Seconds to break a block by hand. Blocks without an entry take a second.
pub fn seconds(name: &str) -> f32 {
    match name {
        name if name.ends_with("leaves") => 0.25,
        "snow" => 0.3,
        "sand" => 0.45,
        "dirt" => 0.55,
        "grass" => 0.65,
        "wood" | "birch_log" | "spruce_log" | "acacia_log" | "jungle_log" => 1.2,
        "stone" => 2.0,
        "water" => 0.0,
        _ => 1.0,
    }
}

/// What the player is breaking right now.
#[derive(Resource, Default)]
pub struct Cracking {
    pub cell: Option<IVec3>,
    pub time: f32,
}

impl Cracking {
    pub fn reset(&mut self) {
        self.cell = None;
        self.time = 0.0;
    }

    /// Crack stage for `time` out of `total` seconds, or none before anything shows.
    pub fn stage(time: f32, total: f32) -> Option<usize> {
        (time > 0.0 && total > 0.0).then(|| ((time / total * STAGES as f32) as usize).min(STAGES - 1))
    }
}

/// Cracks as pixels (16x16 RGBA), grown to `stage` of the ten. Every crack starts at the
/// middle, wanders to a corner or an edge, and sprouts a few short twigs on the way, so the
/// last stage reaches all four corners.
pub fn crack_pixels(stage: usize) -> Vec<u8> {
    let shown = (stage + 1) as f32 / STAGES as f32;
    let mut data = vec![0u8; SIZE * SIZE * 4];
    let mut seed = 0x9e3779b9u32;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let middle = Vec2::splat(7.5);
    let far = (SIZE - 1) as f32;
    let ends = [
        Vec2::new(0.0, 0.0),
        Vec2::new(far, 0.0),
        Vec2::new(0.0, far),
        Vec2::new(far, far),
        Vec2::new(7.0, 0.0),
        Vec2::new(8.0, far),
    ];
    let mut put = |at: Vec2, age: f32| {
        if age > shown {
            return;
        }
        let (x, y) = (at.x.round() as i32, at.y.round() as i32);
        if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
            let i = (y as usize * SIZE + x as usize) * 4;
            data[i..i + 4].copy_from_slice(&[22, 16, 28, 215]);
        }
    };
    for (n, end) in ends.into_iter().enumerate() {
        let along = end - middle;
        let across = along.perp().normalize();
        let (sway, twigs) = (0.5 + 0.7 * random(), usize::from(n < 4));
        let wobble = (random() * 6.0, 0.7 + random());
        let at = |p: f32| middle + along * p + across * ((p * 7.0 + wobble.0).sin() * sway * wobble.1 * 4.0 * p * (1.0 - p));
        let steps = 40;
        for s in 0..=steps {
            let p = s as f32 / steps as f32;
            put(at(p), p);
        }
        for _ in 0..twigs {
            let from = 0.35 + 0.35 * random();
            let side = if random() < 0.5 { -1.0 } else { 1.0 };
            let direction = (along.normalize() + across * side * (0.8 + random() * 0.6)).normalize();
            for s in 0..=8 {
                let q = s as f32 / 8.0;
                put(at(from) + direction * q * (2.0 + 2.0 * random()), from + 0.3 * q);
            }
        }
    }
    data
}

#[derive(Resource)]
struct CrackLook(Vec<Handle<StandardMaterial>>);

#[derive(Component)]
struct CrackMark;

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>, mut meshes: ResMut<Assets<Mesh>>) {
    let looks = (0..STAGES)
        .map(|stage| {
            let mut image = Image::new(
                Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
                TextureDimension::D2,
                crack_pixels(stage),
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::nearest());
            materials.add(StandardMaterial {
                base_color_texture: Some(images.add(image)),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            })
        })
        .collect::<Vec<_>>();
    commands.spawn((
        CrackMark,
        Mesh3d(meshes.add(Cuboid::from_length(1.004))),
        MeshMaterial3d(looks[0].clone()),
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.insert_resource(CrackLook(looks));
}

/// Puts the cracks on the block being broken.
fn show(
    cracking: Res<Cracking>,
    look: Res<CrackLook>,
    rules: Res<crate::Rules>,
    terrain: Res<crate::stream::Terrain>,
    mark: Single<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<CrackMark>>,
) {
    let (mut transform, mut visibility, mut material) = mark.into_inner();
    let stage = cracking.cell.and_then(|cell| {
        let id = terrain.world.get(cell) as usize;
        let name = id.checked_sub(1).and_then(|i| rules.0.blocks.get(i)).map_or("", |b| b.name.as_str());
        Cracking::stage(cracking.time, seconds(name))
    });
    match (cracking.cell, stage) {
        (Some(cell), Some(stage)) => {
            transform.translation = cell.as_vec3() + 0.5;
            material.0 = look.0[stage].clone();
            *visibility = Visibility::Inherited;
        }
        _ => *visibility = Visibility::Hidden,
    }
}

pub struct BreakingPlugin;

impl Plugin for BreakingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cracking>().init_resource::<GameMode>().add_systems(Startup, setup).add_systems(Update, show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(stage: usize) -> usize {
        crack_pixels(stage).chunks(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn cracks_only_grow_and_end_in_the_corners() {
        let counts: Vec<usize> = (0..STAGES).map(count).collect();
        assert!(counts.windows(2).all(|w| w[0] <= w[1]), "{counts:?}");
        assert!(counts[0] > 0 && counts[0] < counts[STAGES - 1] / 2, "{counts:?}");
        let last = crack_pixels(STAGES - 1);
        let solid = |x: usize, y: usize| last[(y * SIZE + x) * 4 + 3] > 0;
        for (x, y) in [(0, 0), (15, 0), (0, 15), (15, 15)] {
            assert!(solid(x, y), "corner {x},{y}");
        }
        // An earlier stage never has anything the last one lacks.
        let early = crack_pixels(3);
        for i in 0..SIZE * SIZE {
            assert!(early[i * 4 + 3] == 0 || last[i * 4 + 3] > 0);
        }
    }

    /// `cargo test crack_strip -- --ignored`: writes the ten stages side by side to /tmp/claude-0/cracks.ppm.
    #[test]
    #[ignore]
    fn crack_strip() {
        let scale = 8;
        let (w, h) = (STAGES * SIZE * scale, SIZE * scale);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        let stages: Vec<Vec<u8>> = (0..STAGES).map(crack_pixels).collect();
        for y in 0..h {
            for x in 0..w {
                let (st, px, py) = (x / (SIZE * scale), x / scale % SIZE, y / scale);
                let p = &stages[st][(py * SIZE + px) * 4..][..4];
                let back = [150u8, 150, 150];
                out.extend((0..3).map(|c| (back[c] as f32 * (1.0 - p[3] as f32 / 255.0) + p[c] as f32 * p[3] as f32 / 255.0) as u8));
            }
        }
        std::fs::write("/tmp/claude-0/cracks.ppm", out).unwrap();
    }

    #[test]
    fn stage_follows_the_time() {
        assert_eq!(Cracking::stage(0.0, 2.0), None);
        assert_eq!(Cracking::stage(0.1, 2.0), Some(0));
        assert_eq!(Cracking::stage(1.0, 2.0), Some(5));
        assert_eq!(Cracking::stage(2.0, 2.0), Some(STAGES - 1));
        assert_eq!(Cracking::stage(5.0, 2.0), Some(STAGES - 1));
    }

    #[test]
    fn harder_blocks_take_longer() {
        assert!(seconds("stone") > seconds("dirt") && seconds("dirt") > seconds("leaves"));
        assert_eq!(seconds("something_from_a_mod"), 1.0);
    }
}
