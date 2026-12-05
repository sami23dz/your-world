//! 32x32 placeholder textures and chunk meshes.

use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::mods::{BlockType, LEAVES, WATER};
use crate::world::{CHUNK, Chunk};

const TILE: u32 = 32;
const CORNER_SHADE: [f32; 4] = [0.4, 0.54, 0.72, 1.0];

fn noise(x: u32, y: u32, seed: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 255) as f32 / 255.0
}

fn hex(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((color >> shift) & 255) as f32)
}

/// Distance to the nearest of one random point per grid square, wrapping at the
/// tile edge. Returns (nearest, second nearest, id of the nearest, offset to it).
fn cells(x: u32, y: u32, size: u32, seed: u32) -> (f32, f32, u32, Vec2) {
    let n = (TILE / size) as i32;
    let (mut first, mut second, mut id, mut offset) = (f32::MAX, f32::MAX, 0, Vec2::ZERO);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (gx, gy) = ((x / size) as i32 + dx, (y / size) as i32 + dy);
            let (wx, wy) = (gx.rem_euclid(n) as u32, gy.rem_euclid(n) as u32);
            let point = Vec2::new(
                (gx as f32 + noise(wx, wy, seed)) * size as f32,
                (gy as f32 + noise(wx, wy, seed + 1)) * size as f32,
            );
            let to = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - point;
            let d = to.length();
            if d < first {
                (second, first, id, offset) = (first, d, wy * n as u32 + wx, to);
            } else if d < second {
                second = d;
            }
        }
    }
    (first, second, id, offset)
}

/// Color and alpha of one texture pixel. `face`: 0 top, 1 side, 2 bottom.
fn pixel(block: &BlockType, face: usize, x: u32, y: u32, seed: u32) -> ([f32; 3], u8) {
    let base = hex([block.top, block.side, block.bottom][face]);
    let grain = 0.94 + noise(x, y, seed + 7) * 0.12;
    let patch = noise(x / 4, y / 4, seed);
    let mut alpha = 255;
    let (color, shade) = match block.pattern {
        // Grass: blades on top; dirt with a ragged green fringe on the sides.
        1 => {
            let blade = noise(x, (y + (noise(x, 0, seed) * 7.0) as u32) / 4, seed + 3);
            let fringe = 5 + (noise(x / 2, 0, 41) * 7.0) as u32;
            if face == 0 || (face == 1 && y < fringe) {
                let edge = if face == 1 && y + 2 >= fringe { 0.78 } else { 1.0 };
                (hex(block.top), (0.82 + blade * 0.32 + patch * 0.06) * edge)
            } else {
                (hex(block.bottom), if face == 1 && y < fringe + 2 { 0.65 } else { 0.84 + patch * 0.25 })
            }
        }
        // Dirt: soft clumps and a few round pebbles lit from above.
        2 => {
            let (d, _, id, to) = cells(x, y, 8, seed + 11);
            if noise(id, 0, seed + 13) > 0.6 && d < 2.8 {
                (base, if to.y < 0.0 { 1.4 } else { 1.05 })
            } else {
                (base, 0.78 + patch * 0.2 + noise(x / 2, y / 2, seed + 5) * 0.2)
            }
        }
        // Stone: irregular chunks, dark cracks, light upper edges.
        3 => {
            let (d, next, id, to) = cells(x, y, 8, seed + 17);
            let shade = if next - d < 1.1 {
                0.62
            } else {
                0.88 + noise(id, 1, seed) * 0.24 - (to.y / 8.0) * 0.18
            };
            (base, shade)
        }
        // Wood: bark ridges on the sides, growth rings on the ends.
        4 => {
            if face == 1 {
                let wobble = (noise(y / 6, 0, seed + 19) * 2.0) as u32;
                let ridge = (x + wobble) % 6;
                let groove = if ridge == 0 { 0.58 } else if ridge == 1 { 1.18 } else { 0.95 };
                let knot = if noise(x / 3, y / 5, seed + 23) > 0.9 { 0.7 } else { 1.0 };
                (base, groove * knot * (0.9 + noise(x, y / 5, seed) * 0.18))
            } else {
                let from_middle = Vec2::new(x as f32 - 15.5, y as f32 - 15.5);
                let d = from_middle.abs().max_element();
                if d > 12.5 {
                    (hex(block.side), 0.8 + patch * 0.2)
                } else {
                    let ring = (from_middle.length() * 0.35 + d * 0.65) as u32;
                    (base, if ring % 4 == 0 { 0.72 } else { 1.02 })
                }
            }
        }
        // Leaves: overlapping little leaves with see-through gaps.
        5 => {
            let (_, _, id, to) = cells(x, y, 8, seed + 29);
            let tilt = if noise(id, 2, seed) > 0.5 { 1.0 } else { -1.0 };
            let along = (to.x + to.y * tilt) * 0.707;
            let across = (to.x * tilt - to.y) * 0.707;
            let inside = (along / 6.2).powi(2) + (across / 3.8).powi(2);
            if inside < 1.0 {
                let vein = if across.abs() < 0.6 { 1.22 } else { 1.0 };
                let light = 0.85 + noise(id, 3, seed) * 0.4 - (to.y / 8.0) * 0.2;
                (base, light * vein)
            } else {
                // A darker layer of leaves behind, with holes through it.
                if noise(x / 3, y / 3, seed + 31) < 0.45 {
                    alpha = 0;
                }
                (base, 0.55)
            }
        }
        // Water: soft horizontal ripples, partly clear.
        6 => {
            alpha = 170;
            let wave = noise((x + y / 3 * 5) / 7 % 4, y / 3, seed);
            (base, if wave > 0.75 { 1.25 } else { 0.95 + patch * 0.08 })
        }
        _ => (base, 0.86 + patch * 0.18 + noise(x / 2, y / 2, seed + 99) * 0.1),
    };
    (color.map(|c| (c * shade * grain).min(255.0)), alpha)
}

/// One row per block, three columns: top, side, bottom.
pub fn atlas(blocks: &[BlockType]) -> Image {
    let (width, height) = (TILE * 3, TILE * blocks.len().max(1) as u32);
    let mut data = vec![255u8; (width * height * 4) as usize];
    for (row, block) in blocks.iter().enumerate() {
        for face in 0..3 {
            for y in 0..TILE {
                for x in 0..TILE {
                    let (color, alpha) = pixel(block, face, x, y, (row * 3 + face) as u32);
                    let at = (((row as u32 * TILE + y) * width + face as u32 * TILE + x) * 4) as usize;
                    data[at..at + 4].copy_from_slice(&[color[0] as u8, color[1] as u8, color[2] as u8, alpha]);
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

/// Where a block's face sits in the atlas, in pixels.
pub fn tile_rect(row: usize, face: u32) -> Rect {
    let min = Vec2::new((face * TILE) as f32, (row as u32 * TILE) as f32);
    Rect::from_corners(min, min + Vec2::splat(TILE as f32))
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

/// A chunk and its eight neighbours, enough to mesh it without the world.
pub struct Area {
    /// Row by row, starting north-west; index 4 is the chunk being meshed.
    pub chunks: [Arc<Chunk>; 9],
}

impl Area {
    /// x and z are local to the middle chunk, from -16 to 31.
    fn get(&self, p: IVec3) -> u8 {
        let index = (p.z.div_euclid(CHUNK) + 1) * 3 + p.x.div_euclid(CHUNK) + 1;
        self.chunks[index as usize].get(p.x.rem_euclid(CHUNK), p.y, p.z.rem_euclid(CHUNK))
    }
}

/// How open a face corner is: 0 (tucked in) to 3 (fully open).
fn corner_openness(a: bool, b: bool, diagonal: bool) -> usize {
    if a && b { 0 } else { 3 - a as usize - b as usize - diagonal as usize }
}

#[derive(Default)]
struct Builder {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    fn mesh(self) -> Option<Mesh> {
        if self.positions.is_empty() {
            return None;
        }
        Some(
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
                .with_inserted_indices(Indices::U32(self.indices)),
        )
    }
}

/// Solid and water meshes, in chunk-local coordinates.
pub fn chunk_mesh(area: &Area, blocks: &[BlockType]) -> [Option<Mesh>; 2] {
    let rows = blocks.len().max(1) as f32;
    let pattern = |id: u8| (id as usize).checked_sub(1).and_then(|i| blocks.get(i)).map(|b| b.pattern);
    // Air, leaves and water do not hide what is behind them.
    let see_through = |id: u8| matches!(pattern(id), None | Some(LEAVES) | Some(WATER));
    // Ground that blocks daylight (trees do not).
    let ground = |id: u8| !see_through(id) && pattern(id) != Some(4);

    let chunk = &area.chunks[4];
    let mut sky = [[0; 16]; 16];
    for (z, row) in sky.iter_mut().enumerate() {
        for (x, top) in row.iter_mut().enumerate() {
            *top = (0..chunk.top).rev().find(|&y| ground(chunk.get(x as i32, y, z as i32))).unwrap_or(0);
        }
    }

    let mut parts = [Builder::default(), Builder::default()];
    let light_table: [f32; 256] = std::array::from_fn(|i| Color::srgb(i as f32 / 255.0, 0.0, 0.0).to_linear().red);
    for y in 0..chunk.top {
        for z in 0..CHUNK {
            for x in 0..CHUNK {
                let cell = IVec3::new(x, y, z);
                let id = area.get(cell);
                if id == 0 {
                    continue;
                }
                let water = pattern(id) == Some(WATER);
                for (normal, column, light, corners) in FACES {
                    let n = IVec3::from_array(normal);
                    let next = area.get(cell + n);
                    let hidden = if water { next == id || !see_through(next) } else { !see_through(next) };
                    // The underside of the world is never seen.
                    if hidden || (y == 0 && n.y < 0) {
                        continue;
                    }
                    let front = cell + n;
                    // Deeper under the ground is darker, but never black.
                    let (sx, sz) = (front.x.clamp(0, 15) as usize, front.z.clamp(0, 15) as usize);
                    let depth = (sky[sz][sx] - front.y).max(0) as f32;
                    let daylight = (1.0 - depth / 14.0).max(0.3);

                    let part = &mut parts[water as usize];
                    let start = part.positions.len() as u32;
                    // Inset so neighbouring tiles never bleed in.
                    let (u0, u1) = ((column as f32 + 0.002) / 3.0, (column as f32 + 0.998) / 3.0);
                    let (v0, v1) = (((id - 1) as f32 + 0.002) / rows, ((id - 1) as f32 + 0.998) / rows);
                    let mut open = [3; 4];
                    for (i, (corner, uv)) in corners.iter().zip([[u0, v1], [u1, v1], [u1, v0], [u0, v0]]).enumerate() {
                        // The two directions, along the face, that lead to this corner.
                        let toward = IVec3::from_array(corner.map(|c| if c > 0.5 { 1 } else { -1 }));
                        let mut sides = (0..3).filter(|&axis| n[axis] == 0).map(|axis| {
                            let mut side = IVec3::ZERO;
                            side[axis] = toward[axis];
                            side
                        });
                        let (a, b) = (sides.next().unwrap_or_default(), sides.next().unwrap_or_default());
                        if !water {
                            let full = |p| {
                                let id = area.get(p);
                                id != 0 && pattern(id) != Some(WATER)
                            };
                            open[i] = corner_openness(full(front + a), full(front + b), full(front + a + b));
                        }
                        let mut position = cell.as_vec3() + Vec3::from_array(*corner);
                        // The water surface sits a little below the block edge.
                        if water && corner[1] > 0.5 && area.get(cell + IVec3::Y) != id {
                            position.y -= 0.12;
                        }
                        part.positions.push(position.to_array());
                        part.uvs.push(uv);
                        let shade = light * CORNER_SHADE[open[i]] * daylight;
                        let linear = light_table[(shade * 255.0) as usize];
                        part.colors.push([linear, linear, linear, 1.0]);
                    }
                    // Split the quad along the diagonal that keeps shadows even.
                    let order = if open[0] + open[2] >= open[1] + open[3] {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [1, 2, 3, 1, 3, 0]
                    };
                    part.indices.extend(order.map(|i| start + i));
                }
            }
        }
    }
    parts.map(Builder::mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_darken_next_to_blocks() {
        assert_eq!(corner_openness(false, false, false), 3);
        assert_eq!(corner_openness(true, false, false), 2);
        assert_eq!(corner_openness(true, true, false), 0);
    }

    #[test]
    fn meshes_a_generated_chunk_with_water_separate() {
        let blocks = crate::mods::base_mod().unwrap().blocks;
        let mut chunk = Chunk::empty();
        chunk.set(4, 4, 4, 3);
        chunk.set(8, 4, 8, 7);
        let empty = Arc::new(Chunk::empty());
        let mut chunks: [Arc<Chunk>; 9] = std::array::from_fn(|_| empty.clone());
        chunks[4] = Arc::new(chunk);
        let [solid, water] = chunk_mesh(&Area { chunks }, &blocks);
        assert_eq!(solid.unwrap().count_vertices(), 24);
        assert_eq!(water.unwrap().count_vertices(), 24);
    }

    #[test]
    fn only_leaves_have_holes() {
        for block in crate::mods::base_mod().unwrap().blocks {
            let holes = (0..TILE * TILE)
                .filter(|i| pixel(&block, 1, i % TILE, i / TILE, 13).1 == 0)
                .count();
            let share = holes as f32 / (TILE * TILE) as f32;
            if block.pattern == LEAVES {
                assert!((0.05..0.45).contains(&share), "{share}");
            } else {
                assert_eq!(holes, 0, "{}", block.name);
            }
        }
    }
}
