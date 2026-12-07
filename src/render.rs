//! 16x16 placeholder textures and chunk meshes.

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

const TILE: u32 = 16;
const CORNER_SHADE: [f32; 4] = [0.4, 0.54, 0.72, 1.0];

fn noise(x: u32, y: u32, seed: u32) -> f32 {
    let mut n = x
        .wrapping_mul(0x27d4_eb2d)
        .wrapping_add(y.wrapping_mul(0x1656_67b1))
        .wrapping_add(seed.wrapping_mul(0x9e37_79b9));
    n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    ((n ^ (n >> 16)) & 255) as f32 / 255.0
}

fn hex(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((color >> shift) & 255) as f32)
}

/// The soil under grass when no block is named "dirt".
const GRASS_SOIL: u32 = 0x86593a;

/// The color of the block named "dirt", which the sides of grass blocks show.
fn soil_color(blocks: &[BlockType]) -> u32 {
    blocks.iter().find(|b| b.name == "dirt").map_or(GRASS_SOIL, |b| b.side)
}

/// Textures are drawn on a 16 x 16 grid.
const GRID: u32 = 16;

/// Picks one of a few flat tones by chance, with `cluster` pulling
/// neighbouring pixels together so the grain has shapes, not static.
fn tone<const N: usize>(tones: [f32; N], x: u32, y: u32, seed: u32, cluster: (u32, u32), weight: f32) -> f32 {
    let (w, h) = cluster;
    let near = noise(x / w, (y + noise(x / w, 0, seed + 5).round() as u32) / h % (GRID / h), seed + 3);
    let own = noise(x, y, seed);
    let v = own * (1.0 - weight) + near * weight;
    // Mixing two random values bunches them in the middle; spread them again.
    let v = ((v - 0.5) * (1.0 + weight) + 0.5).clamp(0.0, 0.999);
    tones[(v * N as f32) as usize]
}

/// Color and alpha of one texture pixel. `face`: 0 top, 1 side, 2 bottom.
fn pixel(block: &BlockType, face: usize, px: u32, py: u32, seed: u32, dirt: u32) -> ([f32; 3], u8) {
    if let Some(pixels) = block.custom.as_ref().and_then(|c| c[face].as_ref()) {
        let at = ((py * TILE + px) * 4) as usize;
        return ([pixels[at] as f32, pixels[at + 1] as f32, pixels[at + 2] as f32], pixels[at + 3]);
    }
    let (x, y) = (px * GRID / TILE, py * GRID / TILE);
    let base = hex([block.top, block.side, block.bottom][face]);
    let soil = |color: u32| {
        let shade = tone([0.86, 0.93, 0.99, 1.04, 1.1, 1.17], x, y, 71, (2, 2), 0.35);
        (hex(color), shade)
    };
    let mut alpha = 255;
    let (color, shade) = match block.pattern {
        // Grass: a lively lawn with short darker blades. Sides are soil under a ragged green fringe, the bottom is soil.
        1 => {
            let lawn = tone([0.84, 0.92, 0.99, 1.05, 1.13], x, y, seed + 3, (1, 2), 0.4);
            let blade = noise(x, y / 2, seed + 23) > 0.9;
            let lawn = if blade { lawn * 0.82 } else { lawn };
            // Rows from the top that stay green, 3 to 6 deep, different in each column.
            let fringe = 3 + (noise(x, 0, seed + 41) * 3.9) as u32;
            if face == 0 || (face == 1 && y < fringe) {
                // The last green row hangs a little darker over the soil.
                let edge = if face == 1 && y + 1 == fringe { 0.8 } else { 1.0 };
                (base, lawn * edge)
            } else {
                soil(dirt)
            }
        }
        // Dirt: soil clods of two to three pixels in close browns, with a few small stones that cast a shadow.
        2 => {
            let (cx, cy) = (x / 2, y / 2);
            let clod = [0.88, 0.95, 1.0, 1.06, 1.13][(noise(cx, cy, seed + 13) * 4.99) as usize];
            let grain = 0.97 + noise(x, y, seed + 14) * 0.06;
            let stone = noise(x / 2, y, seed + 11) > 0.965;
            let shadow = y > 0 && noise((x + 1) / 2, y - 1, seed + 11) > 0.965 && !stone;
            if stone {
                ([168.0, 146.0, 120.0], if x % 2 == 0 { 1.0 } else { 0.9 })
            } else {
                (hex(block.side), clod * grain * if shadow { 0.78 } else { 1.0 })
            }
        }
        // Stone: offset chips, lit on the top edge and dark on the bottom, with rare mineral flecks.
        3 => {
            // Chip rows of uneven height; chips of uneven width, shifted per row.
            let (row, top, height) = match y {
                0..=3 => (0, 0, 4),
                4..=6 => (1, 4, 3),
                7..=11 => (2, 7, 5),
                _ => (3, 12, 4),
            };
            let w = 4 + (noise(1, row, seed + 15) * 4.0) as u32;
            let shifted = x + (noise(2, row, seed + 16) * 8.0) as u32;
            let chip = shifted / w + row * 7;
            let chip_tone = [0.88, 0.95, 1.0, 1.05, 1.1][(noise(chip, row, seed + 17) * 4.99) as usize];
            let edge = if y == top + height - 1 {
                0.88
            } else if y == top {
                1.05
            } else if shifted % w == w - 1 {
                0.92
            } else {
                1.0
            };
            let fleck = noise(x, y, seed + 18) > 0.975;
            if fleck {
                ([150.0, 138.0, 128.0], 1.0)
            } else {
                (base, chip_tone * edge * (0.98 + noise(x, y, seed + 19) * 0.04))
            }
        }
        // Wood: upright bark plates split by dark grooves; rings on the cut ends.
        4 => {
            if face == 1 {
                let plate = (x + (noise(0, y / 6, seed) * 2.0) as u32) % 4;
                let groove = if plate == 0 { 0.72 } else if plate == 3 { 0.9 } else { 1.0 };
                let chip = tone([0.88, 0.97, 1.0, 1.08], x / 2, y, seed + 19, (1, 3), 0.6);
                (base, groove * chip)
            } else {
                let ring = (x as i32 * 2 - 15).abs().max((y as i32 * 2 - 15).abs());
                let grain = 0.96 + noise(x, y, seed) * 0.08;
                if ring >= 13 {
                    (hex(block.side), tone([0.8, 0.95, 1.08], x, y, seed, (1, 2), 0.5))
                } else {
                    (base, grain * if ring % 4 == 3 { 0.78 } else { 1.02 })
                }
            }
        }
        // Leaves: small clusters of leaves; each lit on its top left and dark underneath, with small gaps.
        5 => {
            let cluster = noise(x / 2, y / 2, seed + 29);
            let v = noise(x, y, seed + 31) * 0.45 + cluster * 0.55;
            if v < 0.29 {
                alpha = 0;
            }
            let lit = if x % 2 == 0 && y % 2 == 0 { 0.12 } else if x % 2 == 1 && y % 2 == 1 { -0.1 } else { 0.0 };
            let shade = if v < 0.42 {
                0.68
            } else if v < 0.55 {
                0.86
            } else if v < 0.68 {
                1.0
            } else {
                1.16
            };
            (base, shade + lit)
        }
        // Water: short bright and dark ripples.
        6 => {
            alpha = 175;
            (base, tone([0.93, 0.98, 1.0, 1.0, 1.08], x, y, seed, (4, 1), 0.8))
        }
        // Snow: soft white drifts with faint blue shadows.
        7 => (base, tone([0.9, 0.95, 1.0, 1.0, 1.04], x, y, seed + 7, (3, 2), 0.5)),
        // Sand and anything else: fine even grain.
        // Sand: fine grain over faint diagonal ripples, with a few dark specks.
        _ => {
            let ripple = 1.0 + 0.03 * (((x + y) / 3) % 2) as f32;
            let speck = if noise(x, y, seed + 9) > 0.96 { 0.88 } else { 1.0 };
            (base, tone([0.93, 0.98, 1.0, 1.03, 1.06], x, y, seed, (2, 1), 0.2) * ripple * speck)
        }
    };
    (color.map(|c| (c * shade).min(255.0)), alpha)
}

/// One row per block, three columns: top, side, bottom.
pub fn atlas(blocks: &[BlockType]) -> Image {
    let (width, height) = (TILE * 3, TILE * blocks.len().max(1) as u32);
    let dirt = soil_color(blocks);
    let mut data = vec![255u8; (width * height * 4) as usize];
    for (row, block) in blocks.iter().enumerate() {
        for face in 0..3 {
            for y in 0..TILE {
                for x in 0..TILE {
                    let (color, alpha) = pixel(block, face, x, y, (row * 3 + face) as u32, dirt);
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

/// Normal, atlas column, brightness (the shader shades by the sun's direction), corners (bottom-left, bottom-right, top-right, top-left).
const FACES: [([i32; 3], u32, f32, [[f32; 3]; 4]); 6] = [
    ([0, 1, 0], 0, 1.0, [[0., 1., 1.], [1., 1., 1.], [1., 1., 0.], [0., 1., 0.]]),
    ([0, -1, 0], 2, 1.0, [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]]),
    ([1, 0, 0], 1, 1.0, [[1., 0., 1.], [1., 0., 0.], [1., 1., 0.], [1., 1., 1.]]),
    ([-1, 0, 0], 1, 1.0, [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]]),
    ([0, 0, 1], 1, 1.0, [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]]),
    ([0, 0, -1], 1, 1.0, [[1., 0., 0.], [0., 0., 0.], [0., 1., 0.], [1., 1., 0.]]),
];

/// The same textures as separate layers, so merged faces can repeat them.
/// Layer = block * 3 + face. A second set follows with the holes filled in.
pub fn layers(blocks: &[BlockType]) -> Image {
    let count = blocks.len().max(1) * 6;
    let dirt = soil_color(blocks);
    let mut data = Vec::with_capacity(count * (TILE * TILE * 4) as usize);
    for solid in [false, true] {
        for (row, block) in blocks.iter().enumerate() {
            for face in 0..3 {
                for y in 0..TILE {
                    for x in 0..TILE {
                        let (color, alpha) = pixel(block, face, x, y, (row * 3 + face) as u32, dirt);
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
    fn mod_textures_replace_the_generated_pixels() {
        let mut r = crate::mods::base_mod().unwrap();
        let red: Vec<u8> = (0..TILE * TILE).flat_map(|_| [200, 10, 20, 255]).collect();
        assert!(r.retexture("stone", [None, Some(red), None]));
        let stone = &r.blocks[r.id("stone") as usize - 1];
        assert_eq!(pixel(stone, 1, 3, 4, 0, GRASS_SOIL), ([200.0, 10.0, 20.0], 255));
        assert_ne!(pixel(stone, 0, 3, 4, 0, GRASS_SOIL).0, [200.0, 10.0, 20.0]);
        assert!(!r.retexture("nothing", [None, None, None]));
    }

    #[test]
    fn only_leaves_have_holes() {
        for block in crate::mods::base_mod().unwrap().blocks {
            let holes = (0..TILE * TILE)
                .filter(|i| pixel(&block, 1, i % TILE, i / TILE, 13, GRASS_SOIL).1 == 0)
                .count();
            let share = holes as f32 / (TILE * TILE) as f32;
            if block.pattern == LEAVES {
                assert!((0.05..0.45).contains(&share), "{share}");
            } else {
                assert_eq!(holes, 0, "{}", block.name);
            }
        }
    }

    /// Writes the atlas as a PPM for a look: `YW_ATLAS=/path cargo test dump_atlas -- --ignored`.
    #[test]
    #[ignore]
    fn dump_atlas() {
        let blocks = crate::mods::base_mod().unwrap().blocks;
        let image = atlas(&blocks);
        let (w, h) = (image.width(), image.height());
        let data = image.data.unwrap();
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for px in data.chunks(4) {
            out.extend(&px[..3]);
        }
        std::fs::write(std::env::var("YW_ATLAS").unwrap(), out).unwrap();
    }
}
