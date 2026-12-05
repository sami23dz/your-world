//! Far terrain as a coarse colored height map, so mountains stay visible.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

use crate::generate::{Biome, Generator};
use crate::material::BlockMaterial;
use crate::player::Player;

/// How far the horizon reaches, in blocks.
pub const REACH: f32 = 520.0;
const TILE: i32 = 128;
const CELL: i32 = 8;

#[derive(Resource)]
pub struct Horizon {
    pub material: Handle<BlockMaterial>,
    /// Colors for grass, stone, sand, water and leaves.
    pub colors: [u32; 5],
    tiles: HashMap<IVec2, (Option<Entity>, Option<Task<Mesh>>)>,
}

impl Horizon {
    pub fn new(material: Handle<BlockMaterial>, colors: [u32; 5]) -> Self {
        Horizon { material, colors, tiles: HashMap::new() }
    }
}

fn tile_mesh(g: &Generator, tile: IVec2, colors: [u32; 5]) -> Mesh {
    let [grass, stone, sand, water, leaves] = colors.map(|c| {
        let [_, r, g, b] = c.to_be_bytes();
        Color::srgb_u8(r, g, b).to_linear()
    });
    let side = TILE / CELL + 1;
    let origin = tile * TILE;
    let point = |i: i32, j: i32| {
        let (x, z) = (origin.x + i * CELL, origin.y + j * CELL);
        let c = g.column(x, z);
        let (height, color) = if c.height < g.sea {
            (g.sea, water)
        } else if c.biome == Biome::Mountains && c.height > g.sea + 40 {
            (c.height, stone)
        } else if c.height <= g.sea + 1 {
            (c.height, sand)
        } else if c.biome == Biome::Forest {
            // Treetops raise and darken the forest.
            (c.height + 7 + (crate::noise::unit(g.seed, x, 0, z) * 6.0) as i32, leaves)
        } else {
            (c.height, grass)
        };
        (height as f32, color)
    };
    // One extra ring of samples so slopes are lit the same across tiles.
    let samples: Vec<_> = (-1..=side).flat_map(|j| (-1..=side).map(move |i| (i, j))).map(|(i, j)| point(i, j)).collect();
    let at = |i: i32, j: i32| samples[((j + 1) * (side + 2) + i + 1) as usize];
    let (mut positions, mut colored, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..side {
        for i in 0..side {
            let (height, color) = at(i, j);
            // Slightly low, so real chunks always sit on top.
            positions.push([(i * CELL) as f32, height - 1.5, (j * CELL) as f32]);
            let slope = (at(i - 1, j).0 - at(i + 1, j).0) + (at(i, j - 1).0 - at(i, j + 1).0) * 0.5;
            let light = (0.72 + slope / (CELL as f32 * 5.0)).clamp(0.4, 0.95);
            colored.push([color.red * light, color.green * light, color.blue * light, 1.0]);
        }
    }
    for j in 0..side - 1 {
        for i in 0..side - 1 {
            let a = (j * side + i) as u32;
            let (b, c, d) = (a + 1, a + side as u32, a + side as u32 + 1);
            indices.extend([a, c, b, b, c, d]);
        }
    }
    let flat = vec![[0.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, flat.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, flat)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colored)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn stream_horizon(
    mut commands: Commands,
    mut horizon: ResMut<Horizon>,
    mut meshes: ResMut<Assets<Mesh>>,
    terrain: Res<crate::stream::Terrain>,
    player: Single<&Player>,
) {
    let eye = player.feet().xz();
    let near = |tile: IVec2| ((tile * TILE).as_vec2() + TILE as f32 * 0.5).distance(eye) < REACH;
    horizon.tiles.retain(|&tile, (entity, _)| {
        let keep = near(tile);
        if let Some(entity) = entity.filter(|_| !keep) {
            commands.entity(entity).despawn();
        }
        keep
    });

    let (material, colors) = (horizon.material.clone(), horizon.colors);
    let mut busy = 0;
    for (&tile, (entity, task)) in horizon.tiles.iter_mut() {
        let Some(running) = task else { continue };
        if let Some(mesh) = block_on(future::poll_once(running)) {
            *task = None;
            let at = (tile * TILE).as_vec2();
            *entity = Some(
                commands
                    .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), Transform::from_xyz(at.x, 0.0, at.y)))
                    .id(),
            );
        } else {
            busy += 1;
        }
    }

    // A couple at a time, nearest first, so chunks keep priority.
    let center = (eye / TILE as f32).floor().as_ivec2();
    let radius = (REACH / TILE as f32).ceil() as i32;
    let mut wanted: Vec<IVec2> = (-radius..=radius)
        .flat_map(|z| (-radius..=radius).map(move |x| center + IVec2::new(x, z)))
        .filter(|&t| near(t) && !horizon.tiles.contains_key(&t))
        .collect();
    wanted.sort_by_key(|&t| (t - center).length_squared());
    for tile in wanted.into_iter().take(2usize.saturating_sub(busy)) {
        let generator = terrain.generator.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move { tile_mesh(&generator, tile, colors) });
        horizon.tiles.insert(tile, (None, Some(task)));
    }
}
