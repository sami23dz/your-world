//! 32x32 placeholder textures and chunk meshes.

use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    image::{ImageAddressMode, ImageSamplerDescriptor},
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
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

/// Smooth noise, 0..1, that wraps at the tile edge. `w` and `h` are the size
/// of one bump in pixels and must divide 32.
fn soft(x: u32, y: u32, w: u32, h: u32, seed: u32) -> f32 {
    let (gx, gy) = (x / w, y / h);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let tx = ease((x % w) as f32 / w as f32);
    let ty = ease((y % h) as f32 / h as f32);
    let v = |dx, dy| noise((gx + dx) % (TILE / w), (gy + dy) % (TILE / h), seed);
    let top = v(0, 0) + (v(1, 0) - v(0, 0)) * tx;
    let bottom = v(0, 1) + (v(1, 1) - v(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// Snaps shading to a few flat tones, for a clean pixel-art look.
fn tones(shade: f32) -> f32 {
    (shade * 25.0).round() / 25.0
}

/// Color and alpha of one texture pixel. `face`: 0 top, 1 side, 2 bottom.
fn pixel(block: &BlockType, face: usize, x: u32, y: u32, seed: u32) -> ([f32; 3], u8) {
    let base = hex([block.top, block.side, block.bottom][face]);
    // Broad gentle patches plus a faint grain: shared by most blocks.
    let broad = soft(x, y, 8, 8, seed) - 0.5;
    let fine = soft(x, y, 2, 2, seed + 1) - 0.5;
    let calm = 1.0 + broad * 0.10 + fine * 0.07;
    let mut alpha = 255;
    let (color, shade) = match block.pattern {
        // Grass: an even lawn; the sides are dirt with a neat overhang.
        1 => {
            let blade = soft(x, y, 1, 4, seed + 3) - 0.5;
            let lawn = 1.0 + broad * 0.08 + blade * 0.11;
            let fringe = 6 + (soft(x, 0, 4, 32, 41) * 4.0) as u32;
            if face == 0 {
                (base, lawn)
            } else if face == 1 && y < fringe {
                (hex(block.top), if y + 1 == fringe { 0.84 } else { lawn })
            } else {
                // The same soil as dirt, shaded just under the grass.
                let under = if face == 1 && y < fringe + 2 { 0.82 } else { 1.0 };
                (hex(block.bottom), calm * under)
            }
        }
        // Dirt: soft soil with a few small stones.
        2 => {
            let speck = noise(x / 2, y / 2, seed + 11);
            let stone = if speck > 0.95 { 1.11 } else if speck < 0.04 { 0.89 } else { 1.0 };
            (base, calm * stone)
        }
        // Stone: smooth grey with faint flat streaks.
        3 => {
            let streak = soft(x, y, 8, 2, seed + 17) - 0.5;
            (base, 1.0 + broad * 0.09 + streak * 0.10 + fine * 0.03)
        }
        // Wood: even upright bark; rings on the cut ends.
        4 => {
            if face == 1 {
                let bend = (soft(0, y, 32, 8, seed + 19) * 2.0) as u32;
                let ridge = match (x + bend) % 8 {
                    0 => 0.78,
                    1 => 1.08,
                    7 => 0.90,
                    _ => 1.0,
                };
                (base, ridge * (1.0 + (soft(x, y, 2, 8, seed) - 0.5) * 0.12))
            } else {
                let middle = Vec2::new(x as f32 - 15.5, y as f32 - 15.5);
                let square = middle.abs().max_element();
                if square > 13.0 {
                    (hex(block.side), 0.95 + fine * 0.1)
                } else {
                    let ring = (middle.length() + square) * 0.5;
                    (base, if ring as u32 % 5 == 4 { 0.85 } else { 1.0 + fine * 0.05 })
                }
            }
        }
        // Leaves: small rounded clusters in three tones, with a few gaps.
        5 => {
            let clump = soft(x, y, 4, 4, seed + 29);
            let leaf = noise(x / 2, y / 2, seed + 31);
            let mix = clump * 0.6 + leaf * 0.4;
            if mix < 0.31 {
                alpha = 0;
            }
            let tone = if mix > 0.66 { 1.17 } else if mix > 0.45 { 1.0 } else { 0.82 };
            (base, tone)
        }
        // Water: calm, with soft long ripples.
        6 => {
            alpha = 170;
            (base, 1.0 + (soft(x, y, 16, 4, seed) - 0.5) * 0.16)
        }
        // Sand and anything else: very fine, quiet grain.
        _ => (base, 1.0 + broad * 0.05 + fine * 0.06),
    };
    (color.map(|c| (c * tones(shade)).min(255.0)), alpha)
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

/// The same textures as separate layers, so merged faces can repeat them.
/// Layer = block * 3 + face. A second set follows with the holes filled in.
pub fn layers(blocks: &[BlockType]) -> Image {
    let count = blocks.len().max(1) * 6;
    let mut data = Vec::with_capacity(count * (TILE * TILE * 4) as usize);
    for solid in [false, true] {
        for (row, block) in blocks.iter().enumerate() {
            for face in 0..3 {
                for y in 0..TILE {
                    for x in 0..TILE {
                        let (color, alpha) = pixel(block, face, x, y, (row * 3 + face) as u32);
                        // A hole becomes deep shade inside the leaves.
                        let dim = if solid && alpha == 0 { 0.55 } else { 1.0 };
                        let alpha = if solid && alpha == 0 { 255 } else { alpha };
                        let [r, g, b] = color.map(|c| (c * dim) as u8);
                        data.extend([r, g, b, alpha]);
                    }
                }
            }
        }
    }
    data.resize(count * (TILE * TILE * 4) as usize, 255);
    let mut image = Image::new(
        Extent3d { width: TILE, height: TILE, depth_or_array_layers: count as u32 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    let mut sampler = ImageSamplerDescriptor::nearest();
    sampler.set_address_mode(ImageAddressMode::Repeat);
    image.sampler = ImageSampler::Descriptor(sampler);
    image
}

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

/// Indices into the meshes of one chunk.
pub const OPAQUE: usize = 0;
pub const CUTOUT: usize = 1;
pub const WATERY: usize = 2;
/// Cave faces, which can be hidden while the player is above ground.
pub const DEEP: usize = 3;
pub type ChunkMeshes = [Option<Mesh>; 4];

const DEPTH_FADE: f32 = 14.0;
const DEEP_AFTER: i32 = 10;

#[derive(Default)]
struct Builder {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    layers: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    fn mesh(self) -> Option<Mesh> {
        if self.positions.is_empty() {
            return None;
        }
        Some(
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.layers)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
                .with_inserted_indices(Indices::U32(self.indices)),
        )
    }
}

/// One visible block face before merging. Equal faces can be joined.
#[derive(Clone, Copy, PartialEq)]
struct Face {
    part: usize,
    layer: u16,
    shade: [u8; 4],
    lowered: bool,
}

impl Face {
    /// Only evenly lit faces merge, so corner shadows stay exact.
    fn mergeable(&self) -> bool {
        self.shade.iter().all(|&s| s == self.shade[0])
    }
}

struct Mesher<'a> {
    area: &'a Area,
    blocks: &'a [BlockType],
    sky: [[i32; 16]; 16],
}

impl Mesher<'_> {
    fn pattern(&self, id: u8) -> Option<u32> {
        (id as usize).checked_sub(1).and_then(|i| self.blocks.get(i)).map(|b| b.pattern)
    }

    /// Full blocks that hide everything behind them.
    fn solid(&self, id: u8) -> bool {
        !matches!(self.pattern(id), None | Some(LEAVES) | Some(WATER))
    }

    /// A leaf with leaves or solid blocks on all six sides.
    fn buried(&self, p: IVec3) -> bool {
        self.pattern(self.area.get(p)) == Some(LEAVES)
            && FACES.iter().all(|f| {
                let id = self.area.get(p + IVec3::from_array(f.0));
                self.solid(id) || self.pattern(id) == Some(LEAVES)
            })
    }

    fn face(&self, cell: IVec3, direction: usize) -> Option<Face> {
        let id = self.area.get(cell);
        if id == 0 {
            return None;
        }
        let (normal, column, light, corners) = FACES[direction];
        let n = IVec3::from_array(normal);
        let front = cell + n;
        let next = self.area.get(front);
        // The underside of the world is never seen.
        if self.solid(next) || (cell.y == 0 && n.y < 0) {
            return None;
        }
        let pattern = self.pattern(id);
        let water = pattern == Some(WATER);
        let leaf = pattern == Some(LEAVES);
        if water && next == id {
            return None;
        }
        let mut buried = false;
        if self.pattern(next) == Some(LEAVES) {
            if self.buried(front) {
                return None;
            }
            // Between two outer leaves, one face is enough.
            if leaf && !self.buried(cell) && n.element_sum() < 0 {
                return None;
            }
        }
        if leaf {
            buried = self.buried(cell);
        }

        // Deeper under the ground is darker, but never black.
        let (sx, sz) = (front.x.clamp(0, 15) as usize, front.z.clamp(0, 15) as usize);
        let depth = self.sky[sz][sx] - front.y;
        let daylight = (1.0 - depth.max(0) as f32 / DEPTH_FADE).max(0.3);

        let shade = corners.map(|corner| {
            let mut open = 3;
            if !water {
                // The two directions, along the face, that lead to this corner.
                let toward = IVec3::from_array(corner.map(|c| if c > 0.5 { 1 } else { -1 }));
                let (a, b) = match (n.x != 0, n.y != 0) {
                    (true, _) => (IVec3::new(0, toward.y, 0), IVec3::new(0, 0, toward.z)),
                    (_, true) => (IVec3::new(toward.x, 0, 0), IVec3::new(0, 0, toward.z)),
                    _ => (IVec3::new(toward.x, 0, 0), IVec3::new(0, toward.y, 0)),
                };
                let full = |p| !matches!(self.pattern(self.area.get(p)), None | Some(WATER));
                open = corner_openness(full(front + a), full(front + b), full(front + a + b));
            }
            (light * CORNER_SHADE[open] * daylight * 255.0) as u8
        });

        let mut layer = (id as usize - 1) * 3 + column as usize;
        if buried {
            layer += self.blocks.len() * 3;
        }
        let part = if water {
            WATERY
        } else if leaf && !buried {
            CUTOUT
        } else if depth >= DEEP_AFTER {
            DEEP
        } else {
            OPAQUE
        };
        Some(Face {
            part,
            layer: layer as u16,
            shade,
            // The water surface sits a little below the block edge.
            lowered: water && self.area.get(cell + IVec3::Y) != id,
        })
    }
}

/// Meshes in chunk-local coordinates, with neighbouring equal faces merged.
pub fn chunk_mesh(area: &Area, blocks: &[BlockType]) -> ChunkMeshes {
    let mut mesher = Mesher { area, blocks, sky: [[0; 16]; 16] };
    let chunk = &area.chunks[4];
    for z in 0..CHUNK {
        for x in 0..CHUNK {
            // Ground blocks daylight; trees do not.
            mesher.sky[z as usize][x as usize] = (0..chunk.top)
                .rev()
                .find(|&y| {
                    let id = chunk.get(x, y, z);
                    mesher.solid(id) && mesher.pattern(id) != Some(4)
                })
                .unwrap_or(0);
        }
    }

    let light: [f32; 256] = std::array::from_fn(|i| Color::srgb(i as f32 / 255.0, 0.0, 0.0).to_linear().red);
    let mut parts: [Builder; 4] = Default::default();
    let size = IVec3::new(CHUNK, chunk.top, CHUNK);
    let mut mask: Vec<Option<Face>> = Vec::new();
    for (direction, (normal, _, _, corners)) in FACES.into_iter().enumerate() {
        // `d` is the facing axis, `u` and `v` span each flat slice.
        let d = normal.iter().position(|&c| c != 0).unwrap_or(0);
        let (u, v) = ((d + 1) % 3, (d + 2) % 3);
        let (wide, tall) = (size[u] as usize, size[v] as usize);
        for slice in 0..size[d] {
            mask.clear();
            for j in 0..tall {
                for i in 0..wide {
                    let mut cell = IVec3::ZERO;
                    (cell[d], cell[u], cell[v]) = (slice, i as i32, j as i32);
                    mask.push(mesher.face(cell, direction));
                }
            }
            for j in 0..tall {
                let mut i = 0;
                while i < wide {
                    let Some(face) = mask[j * wide + i] else {
                        i += 1;
                        continue;
                    };
                    let (mut w, mut h) = (1, 1);
                    if face.mergeable() {
                        while i + w < wide && mask[j * wide + i + w] == Some(face) {
                            w += 1;
                        }
                        while j + h < tall && (i..i + w).all(|k| mask[(j + h) * wide + k] == Some(face)) {
                            h += 1;
                        }
                    }
                    for row in j..j + h {
                        mask[row * wide + i..row * wide + i + w].fill(None);
                    }

                    let mut origin = Vec3::ZERO;
                    (origin[d], origin[u], origin[v]) = (slice as f32, i as f32, j as f32);
                    let mut scale = Vec3::ONE;
                    (scale[u], scale[v]) = (w as f32, h as f32);
                    let points = corners.map(|c| origin + Vec3::from_array(c) * scale);
                    // Texture repeats once per block.
                    let (across, up) = (points[0].distance(points[1]), points[0].distance(points[3]));
                    let uvs = [[0.0, up], [across, up], [across, 0.0], [0.0, 0.0]];

                    let part = &mut parts[face.part];
                    let start = part.positions.len() as u32;
                    for k in 0..4 {
                        let mut position = points[k];
                        if face.lowered && corners[k][1] > 0.5 {
                            position.y -= 0.12;
                        }
                        part.positions.push(position.to_array());
                        part.uvs.push(uvs[k]);
                        part.layers.push([face.layer as f32, 0.0]);
                        let l = light[face.shade[k] as usize];
                        part.colors.push([l, l, l, 1.0]);
                    }
                    // Split the quad along the diagonal that keeps shadows even.
                    let s = face.shade.map(u16::from);
                    let order = if s[0] + s[2] >= s[1] + s[3] { [0, 1, 2, 0, 2, 3] } else { [1, 2, 3, 1, 3, 0] };
                    part.indices.extend(order.map(|k| start + k));
                    i += w;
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

    fn mesh_of(set: impl Fn(&mut Chunk)) -> [usize; 4] {
        let blocks = crate::mods::base_mod().unwrap().blocks;
        let mut chunk = Chunk::empty();
        set(&mut chunk);
        let empty = Arc::new(Chunk::empty());
        let mut chunks: [Arc<Chunk>; 9] = std::array::from_fn(|_| empty.clone());
        chunks[4] = Arc::new(chunk);
        chunk_mesh(&Area { chunks }, &blocks).map(|m| m.map_or(0, |m| m.count_vertices() / 4))
    }

    #[test]
    fn single_blocks_have_six_faces_and_flat_areas_merge() {
        assert_eq!(mesh_of(|c| c.set(4, 4, 4, 3)), [6, 0, 0, 0]);
        assert_eq!(mesh_of(|c| c.set(8, 4, 8, 7)), [0, 0, 6, 0]);
        assert_eq!(mesh_of(|c| c.set(8, 4, 8, 5)), [0, 6, 0, 0]);
        // A 16 x 16 slab is still only six rectangles.
        let slab = mesh_of(|c| {
            for x in 0..16 {
                for z in 0..16 {
                    c.set(x, 4, z, 3);
                }
            }
        });
        assert_eq!(slab.iter().sum::<usize>(), 6, "{slab:?}");
    }

    #[test]
    fn buried_leaves_turn_solid() {
        // A 3x3x3 ball of leaves: only the centre has all six neighbours.
        let cube = |n: i32| {
            mesh_of(|c| {
                for x in 0..n {
                    for y in 0..n {
                        for z in 0..n {
                            c.set(4 + x, 4 + y, 4 + z, 5);
                        }
                    }
                }
            })
        };
        let [solid, cutout, ..] = cube(3);
        assert!(solid > 0, "the buried centre is drawn solid");
        assert!(cutout > 0, "the outside stays see-through");
        assert_eq!(cube(1)[OPAQUE], 0);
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
