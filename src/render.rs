//! 32x32 placeholder textures and chunk meshes.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::mods::BlockType;
use crate::world::{CHUNK, HEIGHT, World};

const TILE: u32 = 32;

fn noise(x: u32, y: u32, seed: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 255) as f32 / 255.0
}

/// One row per block, three columns: top, side, bottom.
pub fn atlas(blocks: &[BlockType]) -> Image {
    let (width, height) = (TILE * 3, TILE * blocks.len().max(1) as u32);
    let mut data = vec![255u8; (width * height * 4) as usize];
    for (row, block) in blocks.iter().enumerate() {
        for (column, color) in [block.top, block.side, block.bottom].into_iter().enumerate() {
            let seed = (row * 3 + column) as u32;
            for y in 0..TILE {
                for x in 0..TILE {
                    // A grass-like side: the top color hangs over the edge.
                    let overhang = column == 1 && block.top != block.side && block.top != block.bottom
                        && y < 5 + (noise(x / 2, 0, seed) * 5.0) as u32;
                    let color = if overhang { block.top } else { color };
                    // Soft 2x2 speckle plus a little fine grain.
                    let shade = 0.86 + noise(x / 4, y / 4, seed) * 0.18 + noise(x / 2, y / 2, seed + 99) * 0.1;
                    let at = (((row as u32 * TILE + y) * width + column as u32 * TILE + x) * 4) as usize;
                    for channel in 0..3 {
                        let value = (color >> (16 - channel * 8)) & 255;
                        data[at + channel as usize] = (value as f32 * shade).min(255.0) as u8;
                    }
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width, height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Normal, atlas column, brightness, corners (bottom-left, bottom-right, top-right, top-left).
const FACES: [([i32; 3], u32, f32, [[f32; 3]; 4]); 6] = [
    ([0, 1, 0], 0, 1.0, [[0., 1., 1.], [1., 1., 1.], [1., 1., 0.], [0., 1., 0.]]),
    ([0, -1, 0], 2, 0.5, [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]]),
    ([1, 0, 0], 1, 0.7, [[1., 0., 1.], [1., 0., 0.], [1., 1., 0.], [1., 1., 1.]]),
    ([-1, 0, 0], 1, 0.7, [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]]),
    ([0, 0, 1], 1, 0.85, [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]]),
    ([0, 0, -1], 1, 0.85, [[1., 0., 0.], [0., 0., 0.], [0., 1., 0.], [1., 1., 0.]]),
];

/// Only faces that touch air are drawn. Returns None for an empty chunk.
pub fn chunk_mesh(world: &World, cx: i32, cz: i32, block_count: usize) -> Option<Mesh> {
    let (mut positions, mut normals, mut uvs, mut colors, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let rows = block_count.max(1) as f32;
    for y in 0..HEIGHT {
        for z in cz * CHUNK..(cz + 1) * CHUNK {
            for x in cx * CHUNK..(cx + 1) * CHUNK {
                let cell = IVec3::new(x, y, z);
                let id = world.get(cell);
                if id == 0 {
                    continue;
                }
                for (normal, column, light, corners) in FACES {
                    let n = IVec3::from_array(normal);
                    // The underside of the world is never seen.
                    if world.get(cell + n) != 0 || (y == 0 && n.y < 0) {
                        continue;
                    }
                    let start = positions.len() as u32;
                    // Inset so neighbouring tiles never bleed in.
                    let (u0, u1) = ((column as f32 + 0.002) / 3.0, (column as f32 + 0.998) / 3.0);
                    let (v0, v1) = (((id - 1) as f32 + 0.002) / rows, ((id - 1) as f32 + 0.998) / rows);
                    for (corner, uv) in corners.iter().zip([[u0, v1], [u1, v1], [u1, v0], [u0, v0]]) {
                        positions.push((cell.as_vec3() + Vec3::from_array(*corner)).to_array());
                        normals.push(n.as_vec3().to_array());
                        uvs.push(uv);
                        let linear = Color::srgb(light, light, light).to_linear();
                        colors.push([linear.red, linear.green, linear.blue, 1.0]);
                    }
                    indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
                }
            }
        }
    }
    if positions.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices)),
    )
}
