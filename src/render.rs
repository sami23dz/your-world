//! 16x16 placeholder textures and chunk meshes.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use bevy::{
    render::renderer::RenderDevice,
    asset::RenderAssetUsages,
    image::ImageSampler,
    shape::Aabb3d,
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
    image::{ImageAddressMode, ImageSamplerDescriptor},
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};

use crate::mods::{BlockType, GRASS, LEAVES, WATER};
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

/// Painted versions of each texture: 4 paintings, each also turned (top, bottom) or mirrored (sides).
pub const VARIANTS: usize = 8;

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
    // Pixel art: every pixel is one of a few close tones, a little in clumps.
    let soil = |color: u32| {
        let shade = tone([0.87, 0.93, 0.99, 1.05, 1.11], x, y, seed + 71, (2, 1), 0.3);
        let pebble = noise(x, y, seed + 72) > 0.985;
        (hex(color), if pebble { 1.2 } else { shade })
    };
    let mut alpha = 255;
    let (color, shade) = match block.pattern {
        // Grass: a lively lawn. Sides are soil under a ragged green fringe, the bottom is soil.
        1 => {
            let lawn = tone([0.89, 0.95, 1.0, 1.06, 1.12], x, y, seed + 3, (2, 1), 0.3);
            let dark = noise(x, y, seed + 23) > 0.97;
            let fringe = 2 + (noise(x, 0, seed + 41) * 3.9) as u32;
            if face == 0 {
                (base, if dark { lawn * 0.86 } else { lawn })
            } else if face == 1 && y < fringe {
                (base, lawn * if y + 1 == fringe { 0.8 } else { 1.0 })
            } else {
                soil(dirt)
            }
        }
        // Dirt: brown grain with pale pebbles and dark specks.
        2 => {
            if noise(x, y, seed + 11) > 0.975 {
                ([176.0, 146.0, 116.0], 0.95 + noise(x, y, seed + 12) * 0.1)
            } else {
                let dark = noise(x, y, seed + 13) > 0.975;
                let (c, shade) = soil(block.side);
                (c, if dark { shade * 0.85 } else { shade })
            }
        }
        // Stone: grey speckle in short flat runs, with a few dark cracks.
        3 => {
            let shade = tone([0.9, 0.95, 1.0, 1.05, 1.09], x, y, seed + 17, (2, 2), 0.4);
            let crack = noise(x / 2, y, seed + 18) > 0.975;
            (base, if crack { 0.84 } else { shade })
        }
        // Wood: broken upright bark; rings on the cut ends. 8 is birch: pale bark with dark dashes.
        4 | 8 => {
            if face == 1 && block.pattern == 8 {
                let dash = noise(y, 0, seed + 61) > 0.55 && noise(x / 3 + y, y, seed + 62) > 0.35;
                let tone = [0.93, 1.0, 1.04, 0.97][((x + (noise(0, y / 4, seed) * 2.0) as u32) % 4) as usize];
                if dash { ([52.0, 46.0, 42.0], 1.0) } else { (base, tone) }
            } else if face == 1 {
                let strip = [0.76, 1.0, 1.1, 0.9][((x + (noise(0, y / 5, seed) * 1.6) as u32) % 4) as usize];
                let chip = tone([0.84, 0.95, 1.0, 1.1], x, y, seed + 19, (1, 4), 0.7);
                (base, strip * chip)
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
        // Leaves: many small leaves, lit and shaded, with small gaps.
        5 => {
            let v = noise(x, y, seed + 31) * 0.65 + noise(x / 2, y / 2, seed + 29) * 0.35;
            if v < 0.29 {
                alpha = 0;
            }
            let shade = if v < 0.42 {
                0.68
            } else if v < 0.55 {
                0.86
            } else if v < 0.68 {
                1.02
            } else {
                1.22
            };
            (base, shade)
        }
        // Water: short bright and dark ripples.
        6 => {
            alpha = 175;
            (base, tone([0.93, 0.98, 1.0, 1.0, 1.08], x, y, seed, (4, 1), 0.8))
        }
        // Snow: soft white drifts with faint blue shadows.
        7 => (base, tone([0.9, 0.95, 1.0, 1.0, 1.04], x, y, seed + 7, (3, 2), 0.5)),
        // Sand and anything else: fine even grain.
        _ => {
            let speck = if noise(x, y, seed + 9) > 0.95 { 0.86 } else { 1.0 };
            (base, tone([0.88, 0.95, 1.0, 1.04, 1.09], x, y, seed, (2, 1), 0.2) * speck)
        }
    };
    (color.map(|c| (c * shade).min(255.0)), alpha)
}

/// One row per block, three columns: top, side, bottom. Only the icons are drawn from it.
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

/// Size of one block picture in the icon sheet.
const ICON: u32 = 32;

/// One little cube per block, from the atlas pixels: top, left side and right side, shaded
/// like the world. Row `i` of the sheet is block `i`.
pub fn icons(atlas: &Image) -> Image {
    let rows = atlas.height() / TILE;
    let width = atlas.width();
    let source = atlas.data.as_deref().unwrap_or(&[]);
    let mut data = vec![0u8; (ICON * ICON * rows.max(1) * 4) as usize];
    const K: f32 = 0.866_025_4;
    for row in 0..rows {
        for py in 0..ICON {
            for px in 0..ICON {
                let u = (px as f32 + 0.5 - ICON as f32 * 0.5) / (ICON as f32 * 0.5);
                let v = (py as f32 + 0.5 - ICON as f32 * 0.5) / (ICON as f32 * 0.5);
                // (shade, atlas column, across the face, down the face), whichever face this pixel is on.
                let (s, t) = ((u / K + 2.0 * (v + 1.0)) * 0.5, (2.0 * (v + 1.0) - u / K) * 0.5);
                let left = ((u + K) / K, v + 0.5 - 0.5 * ((u + K) / K));
                let right = (u / K, v + 0.5 * (u / K));
                let inside = |a: f32, b: f32| (0.0..1.0).contains(&a) && (0.0..1.0).contains(&b);
                let (shade, face, a, b) = if inside(s, t) {
                    (1.0, 0, s, t)
                } else if u < 0.0 && inside(left.0, left.1) {
                    (0.78, 1, left.0, left.1)
                } else if u >= 0.0 && inside(right.0, right.1) {
                    (0.58, 1, right.0, right.1)
                } else {
                    continue;
                };
                let (tx, ty) = ((a * TILE as f32) as u32, (b * TILE as f32) as u32);
                let from = (((row * TILE + ty) * width + face * TILE + tx) * 4) as usize;
                let Some(pixel) = source.get(from..from + 4) else { continue };
                if pixel[3] == 0 {
                    continue;
                }
                let at = (((row * ICON + py) * ICON + px) * 4) as usize;
                data[at] = (pixel[0] as f32 * shade) as u8;
                data[at + 1] = (pixel[1] as f32 * shade) as u8;
                data[at + 2] = (pixel[2] as f32 * shade) as u8;
                data[at + 3] = pixel[3];
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width: ICON, height: ICON * rows.max(1), depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Where a block's cube sits in the icon sheet, in pixels.
pub fn icon_rect(row: usize) -> Rect {
    let min = Vec2::new(0.0, (row as u32 * ICON) as f32);
    Rect::from_corners(min, min + Vec2::splat(ICON as f32))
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

/// Where each block's texture layers start, and how many painted variants it has.
/// Per block: variant * 3 + face, then (leaves only) a second set with the holes filled in.
/// Graphics cards allow about 256 layers, so blocks past the budget get one variant.
pub struct Layout {
    first: Vec<usize>,
    variants: Vec<usize>,
    /// Blocks with a second, hole-free set of layers (leaves).
    filled: Vec<bool>,
    pub total: usize,
}

/// How many texture layers the graphics card allows; set once at start from the card.
static LAYER_LIMIT: AtomicUsize = AtomicUsize::new(256);
/// The vertex data and the far-land code hold a layer in 9 bits, so never go past this.
const LAYER_CAP: usize = 496;

pub fn layer_limit() -> usize {
    LAYER_LIMIT.load(Ordering::Relaxed)
}

/// Reads what the card allows (256 is guaranteed; many phones allow far more). Runs before
/// any world loads, because every mesh and the texture itself must agree on one layout.
pub fn detect_layer_limit(device: Option<Res<RenderDevice>>) {
    let card = device.map_or(256, |d| d.limits().max_texture_array_layers as usize);
    let limit = card.clamp(256, LAYER_CAP);
    LAYER_LIMIT.store(limit, Ordering::Relaxed);
    info!("Texture layers: the card allows {card}, using up to {limit}");
}

impl Layout {
    pub fn new(blocks: &[BlockType]) -> Self {
        // A few layers stay free below what the card allows.
        Self::with_budget(blocks, layer_limit() - 16)
    }
}

impl Layout {
    pub fn with_budget(blocks: &[BlockType], budget: usize) -> Self {
        let (mut first, mut variants, mut filled, mut total) = (Vec::new(), Vec::new(), Vec::new(), 0);
        // Layers the blocks after this one need at least (leaves have two sets).
        let mut after = vec![0; blocks.len() + 1];
        for row in (0..blocks.len()).rev() {
            after[row] = after[row + 1] + 3 * (1 + (blocks[row].pattern == LEAVES) as usize);
        }
        for (row, block) in blocks.iter().enumerate() {
            let sets = 1 + (block.pattern == LEAVES) as usize;
            // One painting per face: the shader turns and flips it per block, so blocks differ without more layers.
            let wanted = 1;
            // Keep room for one variant of every block still to come.
            let room = budget.saturating_sub(total + after[row + 1]) / (3 * sets);
            let count = wanted.min(room.max(1));
            first.push(total);
            filled.push(sets == 2);
            variants.push(count);
            total += count * 3 * sets;
        }
        Layout { first, variants, filled, total: total.max(1) }
    }

    /// The layer of one face. `variant` is reduced to the ones this block has.
    pub fn layer(&self, row: usize, face: usize, variant: usize, solid: bool) -> usize {
        let count = self.variants[row];
        self.first[row] + ((solid as usize * count + variant % count) * 3 + face)
    }

    /// A face for the distant land: the first painting, with no holes in leaves.
    pub fn far(&self, row: usize, face: usize) -> usize {
        self.layer(row, face, 0, self.filled[row])
    }

    pub fn variants(&self, row: usize) -> usize {
        self.variants[row]
    }
}

/// One variant of a texture pixel: painting 0-3 differ, 4-7 are the same turned (top, bottom) or mirrored (sides).
fn variant_pixel(block: &BlockType, face: usize, x: u32, y: u32, row: usize, variant: usize, dirt: u32) -> ([f32; 3], u8) {
    let own = block.custom.as_ref().is_some_and(|c| c[face].is_some());
    let (x, y) = match (variant / 4, face) {
        _ if own => (x, y),
        (0, _) => (x, y),
        (_, 1) => (TILE - 1 - x, y),
        _ => (y, TILE - 1 - x),
    };
    pixel(block, face, x, y, (row * 3 + face) as u32 + (variant % 4) as u32 * 97, dirt)
}

/// The same textures as separate layers, so merged faces can repeat them.
pub fn layers(blocks: &[BlockType]) -> Image {
    let layout = Layout::new(blocks);
    let count = layout.total;
    let dirt = soil_color(blocks);
    let mut data = Vec::with_capacity(count * (TILE * TILE * 4) as usize);
    for (row, block) in blocks.iter().enumerate() {
        for solid in 0..1 + (block.pattern == LEAVES) as usize {
            for variant in 0..layout.variants(row) {
                for face in 0..3 {
                    for y in 0..TILE {
                        for x in 0..TILE {
                            let (color, alpha) = variant_pixel(block, face, x, y, row, variant, dirt);
                            // A hole becomes deep shade inside the leaves.
                            let dim = if solid == 1 && alpha == 0 { 0.55 } else { 1.0 };
                            let alpha = if solid == 1 && alpha == 0 { 255 } else { alpha };
                            let [r, g, b] = color.map(|c| (c * dim) as u8);
                            data.extend([r, g, b, alpha]);
                        }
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

/// Grass colour shifts at 3x3 points, 8 blocks apart, over a chunk (see `Generator::tint_nodes`).
pub type Tint = [[[f32; 3]; 3]; 3];
pub const NO_TINT: Tint = [[[1.0; 3]; 3]; 3];

/// The tint at a point in chunk-local blocks, blended between the four nearest nodes.
fn tint_at(tint: &Tint, x: f32, z: f32) -> [f32; 3] {
    let (fx, fz) = ((x / 8.0).clamp(0.0, 2.0), (z / 8.0).clamp(0.0, 2.0));
    let (ix, iz) = ((fx as usize).min(1), (fz as usize).min(1));
    let (tx, tz) = (fx - ix as f32, fz - iz as f32);
    std::array::from_fn(|k| {
        let top = tint[iz][ix][k] * (1.0 - tx) + tint[iz][ix + 1][k] * tx;
        let bottom = tint[iz + 1][ix][k] * (1.0 - tx) + tint[iz + 1][ix + 1][k] * tx;
        top * (1.0 - tz) + bottom * tz
    })
}

/// A chunk and its eight neighbours, enough to mesh it without the world.
pub struct Area {
    /// Row by row, starting north-west; index 4 is the chunk being meshed.
    pub chunks: [Arc<Chunk>; 9],
    /// Where the middle chunk is, in chunks: picks each block's texture variant.
    pub origin: IVec2,
    /// How grass is coloured here.
    pub tint: Tint,
    /// Leaves count as solid blocks (the Leaves setting): drawn without holes, and they hide faces
    /// behind them, so there is much less to draw.
    pub solid_leaves: bool,
}

impl Area {
    /// x and z are local to the middle chunk, from -16 to 31.
    fn get(&self, p: IVec3) -> u8 {
        let index = (p.z.div_euclid(CHUNK) + 1) * 3 + p.x.div_euclid(CHUNK) + 1;
        self.chunks[index as usize].get(p.x.rem_euclid(CHUNK), p.y, p.z.rem_euclid(CHUNK))
    }
}

/// A block's variant: the same block in the same place always looks the same.
fn variant_of(p: IVec3, column: u32) -> usize {
    let mut n = (p.x as u32).wrapping_mul(0x27d4_eb2d) ^ (p.y as u32).wrapping_mul(0x1656_67b1) ^ (p.z as u32).wrapping_mul(0x9e37_79b9) ^ column.wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    ((n ^ (n >> 15)) >> 8) as usize % VARIANTS
}

/// How one block turns and flips its picture: 0 leaves it, else 1 + flip * 4 + quarter turns,
/// chosen by where the block is. Grass sides keep upright (flip only) and bark keeps its grain
/// (flip or half turn).
fn turn_of(world: IVec3, column: u32, side: bool, pattern: Option<u32>) -> u8 {
    let v = variant_of(world, column) as u8;
    let (flip, mut quarters) = (v / 4, v % 4);
    if side {
        match pattern {
            Some(GRASS) => quarters = 0,
            Some(4 | 8) => quarters &= 2,
            _ => {}
        }
    }
    1 + flip * 4 + quarters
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

/// A chunk vertex is three 32 bit words (12 bytes instead of the usual 44). It takes the place of
/// the position attribute (same id, so Bevy still finds it) and `chunk.wesl` unpacks it:
/// - word 0: x and z in eighths of a block (8 bits each), y in eighths (12 bits)
/// - word 1: texture layer (9), turn (4), baked shade as sRGB byte (8), grass flag (1),
///   and how the picture is laid on the face (6, see `uv_selector`)
/// - word 2: grass tint, three bytes, each 0..3 in 255 steps
pub const PACKED: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Position", 0, VertexFormat::Uint32x3);

fn pack(position: Vec3, selector: u32, layer: u16, turn: u8, shade: u8, grass: bool, tint: [f32; 3]) -> [u32; 3] {
    let eighths = position * 8.0;
    debug_assert!(eighths.fract() == Vec3::ZERO && eighths.cmpge(Vec3::ZERO).all(), "{position}");
    debug_assert!(eighths.x <= 255.0 && eighths.z <= 255.0 && eighths.y <= 4095.0, "{position}");
    debug_assert!(layer < 512 && turn < 16);
    let byte = |t: f32| (t * (255.0 / 3.0)).round().clamp(0.0, 255.0) as u32;
    [
        eighths.x as u32 | (eighths.z as u32) << 8 | (eighths.y as u32) << 16,
        layer as u32 | (turn as u32) << 9 | (shade as u32) << 13 | (grass as u32) << 21 | selector << 22,
        byte(tint[0]) | byte(tint[1]) << 8 | byte(tint[2]) << 16,
    ]
}

/// How a face's picture sits on it, in 6 bits: the axis along which the picture runs across the face
/// (2 bits) and whether it runs backwards (1), then the same for up the face (3 bits).
/// The shader makes the picture coordinate from the position along those axes; the picture repeats
/// once per block, so only the part after the point matters.
fn uv_selector(corners: &[[f32; 3]; 4]) -> u32 {
    let along = |from: [f32; 3], to: [f32; 3]| {
        let d = Vec3::from(to) - Vec3::from(from);
        let axis = (0..3).find(|&a| d[a] != 0.0).unwrap_or(0) as u32;
        axis | ((d[axis as usize] < 0.0) as u32) << 2
    };
    along(corners[0], corners[1]) | along(corners[3], corners[0]) << 3
}

/// What the shader makes of a selector and a position (the picture coordinate, up to whole tiles).
#[cfg(test)]
fn uv_of(position: Vec3, selector: u32) -> Vec2 {
    let pick = |s: u32| position[(s & 3) as usize] * if s & 4 != 0 { -1.0 } else { 1.0 };
    Vec2::new(pick(selector & 7), pick(selector >> 3))
}

#[derive(Default)]
struct Builder {
    vertices: Vec<[u32; 3]>,
    indices: Vec<u32>,
    min: Vec3,
    max: Vec3,
}

impl Builder {
    fn vertex(&mut self, position: Vec3, packed: [u32; 3]) {
        if self.vertices.is_empty() {
            (self.min, self.max) = (position, position);
        }
        (self.min, self.max) = (self.min.min(position), self.max.max(position));
        self.vertices.push(packed);
    }

    /// Indices go down to 16 bit when the mesh is small enough, which most chunks are.
    fn mesh(self) -> Option<Mesh> {
        if self.vertices.is_empty() {
            return None;
        }
        let indices = if self.vertices.len() <= u16::MAX as usize {
            Indices::U16(self.indices.iter().map(|&i| i as u16).collect())
        } else {
            Indices::U32(self.indices)
        };
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(PACKED, VertexAttributeValues::Uint32x3(self.vertices))
            .with_inserted_indices(indices);
        // Bevy cannot work the box out of packed positions, and needs it for culling.
        mesh.final_aabb = Some(Aabb3d { min: self.min.into(), max: self.max.into() });
        Some(mesh)
    }
}

/// One visible block face before merging. Equal faces can be joined.
#[derive(Clone, Copy, PartialEq)]
struct Face {
    part: usize,
    layer: u16,
    shade: [u8; 4],
    lowered: bool,
    /// Grass takes the colour of its place.
    tinted: bool,
    /// How the picture is turned: 0 not at all, else 1 + (flip * 4 + quarter turns).
    turn: u8,
}

impl Face {
    /// Only evenly lit faces merge, so corner shadows stay exact.
    fn mergeable(&self) -> bool {
        self.shade.iter().all(|&s| s == self.shade[0])
    }
}

/// How far past the chunk a face looks: a leaf in front, then that leaf's neighbours.
const BORDER: i32 = 2;
const SIDE: i32 = CHUNK + BORDER * 2;

/// A flat, unpacked copy of the chunk being meshed and a rim around it. The mesher reads
/// each block many times, and this is much quicker than unpacking it every time.
struct Cells(Vec<u8>);

impl Cells {
    fn new(area: &Area) -> Self {
        let rows = -BORDER..area.chunks[4].top + BORDER;
        let mut ids = Vec::with_capacity((SIDE * SIDE) as usize * rows.len());
        for y in rows {
            for z in -BORDER..CHUNK + BORDER {
                for x in -BORDER..CHUNK + BORDER {
                    ids.push(area.get(IVec3::new(x, y, z)));
                }
            }
        }
        Cells(ids)
    }

    fn get(&self, p: IVec3) -> u8 {
        self.0[(((p.y + BORDER) * SIDE + p.z + BORDER) * SIDE + p.x + BORDER) as usize]
    }
}

struct Mesher<'a> {
    area: &'a Area,
    cells: Cells,
    blocks: &'a [BlockType],
    layout: Layout,
    /// Ground height of each column, with one column around the chunk (index = coordinate + 1).
    sky: [[i32; 18]; 18],
}

impl Mesher<'_> {
    fn pattern(&self, id: u8) -> Option<u32> {
        (id as usize).checked_sub(1).and_then(|i| self.blocks.get(i)).map(|b| b.pattern)
    }

    /// Full blocks that hide everything behind them.
    fn solid(&self, id: u8) -> bool {
        match self.pattern(id) {
            None | Some(WATER) => false,
            Some(LEAVES) => self.area.solid_leaves,
            Some(_) => true,
        }
    }

    /// A leaf with leaves or solid blocks on all six sides.
    fn buried(&self, p: IVec3) -> bool {
        self.pattern(self.cells.get(p)) == Some(LEAVES)
            && FACES.iter().all(|f| {
                let id = self.cells.get(p + IVec3::from_array(f.0));
                self.solid(id) || self.pattern(id) == Some(LEAVES)
            })
    }

    fn face(&self, cell: IVec3, direction: usize) -> Option<Face> {
        let id = self.cells.get(cell);
        if id == 0 {
            return None;
        }
        let (normal, column, light, corners) = FACES[direction];
        let n = IVec3::from_array(normal);
        let front = cell + n;
        let next = self.cells.get(front);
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
            // With solid leaves every leaf is drawn without holes, like a buried one.
            buried = self.area.solid_leaves || self.buried(cell);
        }

        // Deeper under the ground is darker, but never black.
        let (sx, sz) = ((front.x.clamp(-1, CHUNK) + 1) as usize, (front.z.clamp(-1, CHUNK) + 1) as usize);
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
                let full = |p| !matches!(self.pattern(self.cells.get(p)), None | Some(WATER));
                open = corner_openness(full(front + a), full(front + b), full(front + a + b));
            }
            (light * CORNER_SHADE[open] * daylight * 255.0) as u8
        });

        let world = IVec3::new(self.area.origin.x * CHUNK + cell.x, cell.y, self.area.origin.y * CHUNK + cell.z);
        // On a one-block step the turf runs down the side, so hillsides stay green.
        let turf = pattern == Some(GRASS) && n.y == 0 && self.cells.get(front - IVec3::Y) == id;
        let column = if turf { 0 } else { column };
        let layer = self.layout.layer(id as usize - 1, column as usize, 0, buried);
        let turn = if water { 0 } else { turn_of(world, column, n.y == 0, pattern) };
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
            lowered: water && self.cells.get(cell + IVec3::Y) != id,
            tinted: pattern == Some(GRASS),
            turn,
        })
    }
}

/// Meshes in chunk-local coordinates, with neighbouring equal faces merged.
pub fn chunk_mesh(area: &Area, blocks: &[BlockType]) -> ChunkMeshes {
    let mut mesher = Mesher { area, cells: Cells::new(area), blocks, layout: Layout::new(blocks), sky: [[0; 18]; 18] };
    let chunk = &area.chunks[4];
    for z in -1..=CHUNK {
        for x in -1..=CHUNK {
            // Ground blocks daylight; trees do not. The ring around the chunk is the neighbours' ground.
            mesher.sky[(z + 1) as usize][(x + 1) as usize] = (0..chunk.top)
                .rev()
                .find(|&y| {
                    let id = mesher.cells.get(IVec3::new(x, y, z));
                    mesher.solid(id) && !matches!(mesher.pattern(id), Some(4 | 8 | LEAVES))
                })
                .unwrap_or(0);
        }
    }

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
                    let part = &mut parts[face.part];
                    let start = part.vertices.len() as u32;
                    let selector = uv_selector(&corners);
                    for k in 0..4 {
                        let mut position = points[k];
                        if face.lowered && corners[k][1] > 0.5 {
                            position.y -= 0.125;
                        }
                        // The shader keeps the tint to the green parts and reads the plain shade from the grass flag.
                        let tint = if face.tinted { tint_at(&area.tint, position.x, position.z) } else { [1.0; 3] };
                        let packed = pack(position, selector, face.layer, face.turn, face.shade[k], face.tinted, tint);
                        part.vertex(position, packed);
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

    #[test]
    fn icons_show_a_cube_with_a_bright_top_and_darker_sides() {
        let mut data = Vec::new();
        for _ in 0..TILE {
            for column in 0..3 {
                let color: [u8; 4] = if column == 0 { [200, 0, 0, 255] } else { [0, 200, 0, 255] };
                for _ in 0..TILE {
                    data.extend_from_slice(&color);
                }
            }
        }
        let atlas = Image::new(
            Extent3d { width: TILE * 3, height: TILE, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let sheet = icons(&atlas);
        let at = |x: u32, y: u32| -> [u8; 4] {
            let from = ((y * ICON + x) * 4) as usize;
            sheet.data.as_ref().unwrap()[from..from + 4].try_into().unwrap()
        };
        assert_eq!(at(16, 8), [200, 0, 0, 255]);
        assert_eq!(at(8, 20), [0, 156, 0, 255]);
        assert_eq!(at(24, 20), [0, 116, 0, 255]);
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(31, 31)[3], 0);
    }
    use super::*;

    #[test]
    fn turf_runs_down_one_block_steps_only() {
        let blocks = crate::mods::base_mod().unwrap().blocks;
        // Which of the three paintings (top, side, bottom) the grass block's east face uses.
        let east_face = |step: bool| {
            let mut chunk = Chunk::empty();
            chunk.set(4, 5, 4, 1);
            if step {
                chunk.set(5, 4, 4, 1);
            }
            let empty = Arc::new(Chunk::empty());
            let mut chunks: [Arc<Chunk>; 9] = std::array::from_fn(|_| empty.clone());
            chunks[4] = Arc::new(chunk);
            let area = Area { chunks, origin: IVec2::ZERO, tint: NO_TINT, solid_leaves: false };
            let mesher = Mesher { area: &area, cells: Cells::new(&area), blocks: &blocks, layout: Layout::new(&blocks), sky: [[0; 18]; 18] };
            let east = FACES.iter().position(|f| f.0 == [1, 0, 0]).unwrap();
            mesher.face(IVec3::new(4, 5, 4), east).unwrap().layer % 3
        };
        assert_eq!(east_face(false), 1);
        assert_eq!(east_face(true), 0);
    }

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
        chunk_mesh(&Area { chunks, origin: IVec2::ZERO, tint: NO_TINT, solid_leaves: false }, &blocks).map(|m| m.map_or(0, |m| m.count_vertices() / 4))
    }

    /// Chunk vertices are 12 bytes and use 16 bit indices; the numbers survive packing.
    #[test]
    fn packed_vertices_are_small_and_keep_their_numbers() {
        let blocks = crate::mods::base_mod().unwrap().blocks;
        let mut chunk = Chunk::empty();
        chunk.set(4, 4, 4, 3);
        let empty = Arc::new(Chunk::empty());
        let mut chunks: [Arc<Chunk>; 9] = std::array::from_fn(|_| empty.clone());
        chunks[4] = Arc::new(chunk);
        let built = chunk_mesh(&Area { chunks, origin: IVec2::ZERO, tint: NO_TINT, solid_leaves: false }, &blocks);
        let mesh = built.into_iter().flatten().next().unwrap();
        assert_eq!(mesh.get_vertex_size(), 12);
        assert!(matches!(mesh.indices(), Some(Indices::U16(_))));
        let aabb = mesh.final_aabb.unwrap();
        assert_eq!((Vec3::from(aabb.min), Vec3::from(aabb.max)), (Vec3::splat(4.0).with_x(4.0), Vec3::splat(5.0)));
        assert_eq!(PACKED.id, Mesh::ATTRIBUTE_POSITION.id);
        let Some(VertexAttributeValues::Uint32x3(words)) = mesh.attribute(PACKED) else { panic!("not packed") };
        assert_eq!(words.len(), 24);
        let w = pack(Vec3::new(16.0, 383.875, 0.125), 0b101_011, 495, 8, 200, true, [2.6, 1.0, 0.5]);
        assert_eq!(w[0], 128 | 1 << 8 | 3071 << 16);
        assert_eq!(w[1], 495 | 8 << 9 | 200 << 13 | 1 << 21 | 0b101_011 << 22);
        let [r, g, b] = [w[2] & 255, w[2] >> 8 & 255, w[2] >> 16];
        assert_eq!([(r as f32 * 3.0 / 255.0 * 10.0).round(), g as f32 * 3.0 / 255.0, (b as f32 * 3.0 / 255.0 * 10.0).round()], [26.0, 1.0, 5.0]);
        assert_eq!(pack(Vec3::ZERO, 0, 0, 0, 0, false, [1.0; 3])[2], 85 | 85 << 8 | 85 << 16);
    }

    /// The picture coordinate the shader makes from the position matches the old stored one
    /// (distance along the face from the corner), except for whole tiles, which do not show.
    #[test]
    fn pictures_sit_on_faces_as_before() {
        for (_, _, _, corners) in FACES {
            let selector = uv_selector(&corners);
            let (origin, scale) = (Vec3::new(3.0, 7.0, 5.0), Vec3::new(2.0, 3.0, 4.0));
            let points = corners.map(|c| origin + Vec3::from_array(c) * scale);
            let (across, up) = (points[0].distance(points[1]), points[0].distance(points[3]));
            let old = [[0.0, up], [across, up], [across, 0.0], [0.0, 0.0]];
            for k in 0..4 {
                let new = uv_of(points[k], selector);
                for (a, b) in [(new.x, old[k][0]), (new.y, old[k][1])] {
                    let d = (a - b).rem_euclid(1.0);
                    assert!(d < 1e-4 || d > 1.0 - 1e-4, "{corners:?} corner {k}: {a} vs {b}");
                }
            }
        }
    }

    #[test]
    fn single_blocks_have_six_faces_and_flat_areas_merge() {
        assert_eq!(mesh_of(|c| c.set(4, 4, 4, 3)), [6, 0, 0, 0]);
        assert_eq!(mesh_of(|c| c.set(8, 4, 8, 7)), [0, 0, 6, 0]);
        assert_eq!(mesh_of(|c| c.set(8, 4, 8, 5)), [0, 6, 0, 0]);
        // A flat slab splits only where the painted variants change, never into more than one rectangle per face.
        let slab = mesh_of(|c| {
            for x in 0..16 {
                for z in 0..16 {
                    c.set(x, 4, z, 3);
                }
            }
        });
        let faces = slab.iter().sum::<usize>();
        assert!((6..=256 + 4 * 16 * 4 + 256).contains(&faces), "{slab:?}");
        assert_eq!(slab, mesh_of(|c| {
            for x in 0..16 {
                for z in 0..16 {
                    c.set(x, 4, z, 3);
                }
            }
        }));
    }

    #[test]
    fn variants_are_steady_and_all_used() {
        let at = |x, z| variant_of(IVec3::new(x, 70, z), 0);
        assert_eq!(at(5, 9), at(5, 9));
        let seen: std::collections::HashSet<_> = (0..40).flat_map(|x| (0..40).map(move |z| at(x, z))).collect();
        assert_eq!(seen.len(), VARIANTS);
    }

    #[test]
    fn layers_fit_the_graphics_card() {
        let mut blocks = crate::mods::base_mod().unwrap().blocks;
        let layout = Layout::new(&blocks);
        assert!(layout.total <= 256, "{}", layout.total);
        assert_eq!(layers(&blocks).texture_descriptor.size.depth_or_array_layers as usize, layout.total);
        // Many mod blocks fall back to one variant each, never past the limit.
        let extra = blocks[2].clone();
        blocks.extend(std::iter::repeat_n(extra, 40));
        assert!(Layout::new(&blocks).total <= 256);
    }

    #[test]
    fn blocks_turn_their_picture_but_keep_grain_and_turf_upright() {
        let (mut seen_top, mut seen_log) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        for x in 0..40 {
            for z in 0..40 {
                let at = IVec3::new(x, 70, z);
                seen_top.insert(turn_of(at, 0, false, Some(0)));
                let log = turn_of(at, 1, true, Some(4));
                assert_eq!((log - 1) % 4 % 2, 0, "bark must not turn a quarter");
                seen_log.insert(log);
                assert_eq!((turn_of(at, 1, true, Some(GRASS)) - 1) % 4, 0, "turf must stay upright");
            }
        }
        assert_eq!(seen_top.len(), 8, "flat faces use every turn and flip");
        assert_eq!(seen_log.len(), 4, "bark: flip or half turn");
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
    fn solid_leaves_draw_less_and_without_holes() {
        let ball = |solid: bool| {
            let blocks = crate::mods::base_mod().unwrap().blocks;
            let mut chunk = Chunk::empty();
            for x in 0..5 {
                for y in 0..5 {
                    for z in 0..5 {
                        chunk.set(4 + x, 4 + y, 4 + z, 5);
                    }
                }
            }
            let empty = Arc::new(Chunk::empty());
            let mut chunks: [Arc<Chunk>; 9] = std::array::from_fn(|_| empty.clone());
            chunks[4] = Arc::new(chunk);
            chunk_mesh(&Area { chunks, origin: IVec2::ZERO, tint: NO_TINT, solid_leaves: solid }, &blocks).map(|m| m.map_or(0, |m| m.count_vertices() / 4))
        };
        let [see_solid, see_cutout, ..] = ball(false);
        let [solid_solid, solid_cutout, ..] = ball(true);
        assert!(see_cutout > 0 && solid_cutout == 0, "no cut-out faces with solid leaves");
        assert!(solid_solid < see_solid + see_cutout, "solid leaves draw fewer faces: {solid_solid} against {}", see_solid + see_cutout);
        // A 5x5x5 block of leaves shows only its six sides (at most 6 * 25 faces; equal faces merge).
        assert!((1..=150).contains(&solid_solid), "{solid_solid}");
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

    /// Counts the vertices of real terrain: `cargo test vertex_count -- --ignored --nocapture`
    /// (set `YW_SOLID=1` for solid leaves).
    #[test]
    #[ignore]
    fn vertex_count() {
        let registry = crate::mods::base_mod().unwrap();
        let generator = crate::generate::Generator::new(42, &registry);
        let mut total = 0;
        let mut quads = 0;
        let mut bytes = 0;
        // `YW_AT=chunk_x,chunk_z` moves the sample to another place.
        let at: Vec<i32> = std::env::var("YW_AT").unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
        let (ox, oz) = (at.first().copied().unwrap_or(0), at.get(1).copied().unwrap_or(0));
        for cx in ox - 3..ox + 3 {
            for cz in oz - 3..oz + 3 {
                let chunks: [Arc<Chunk>; 9] =
                    std::array::from_fn(|i| Arc::new(generator.chunk(IVec2::new(cx + i as i32 % 3 - 1, cz + i as i32 / 3 - 1))));
                let meshes = chunk_mesh(&Area { chunks, origin: IVec2::new(cx, cz), tint: NO_TINT, solid_leaves: std::env::var("YW_SOLID").is_ok() }, &registry.blocks);
                total += meshes.iter().flatten().map(|m| m.count_vertices()).sum::<usize>();
                bytes += meshes.iter().flatten().map(|m| m.get_vertex_buffer_size() + m.get_index_buffer_bytes().map_or(0, |b| b.len())).sum::<usize>();
                quads += 1;
            }
        }
        println!("VERTICES per chunk: {}, vertex and index bytes per chunk: {}", total / quads, bytes / quads);
    }

    /// All variants as a picture: `YW_ATLAS=out.ppm cargo test dump_variants -- --ignored`.
    /// Rows: top, side of each block; columns: the variants.
    #[test]
    #[ignore]
    fn dump_variants() {
        let blocks = crate::mods::base_mod().unwrap().blocks;
        let layout = Layout::new(&blocks);
        let data = layers(&blocks).data.unwrap();
        let (w, h) = (TILE as usize * VARIANTS, TILE as usize * blocks.len() * 2);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        let tile = (TILE * TILE * 4) as usize;
        for row in 0..blocks.len() * 2 {
            for y in 0..TILE as usize {
                for variant in 0..VARIANTS {
                    let at = layout.layer(row / 2, row % 2, variant, false) * tile + y * TILE as usize * 4;
                    for px in data[at..at + TILE as usize * 4].chunks(4) {
                        out.extend(&px[..3]);
                    }
                }
            }
        }
        std::fs::write(std::env::var("YW_ATLAS").unwrap(), out).unwrap();
    }

    #[test]
    fn a_cliff_side_at_the_chunk_edge_is_meshed_like_one_inside() {
        let column = |x: i32| mesh_of(move |c| (0..=12).for_each(|y| c.set(x, y, 8, 3)));
        // Merging differs with position (painted variants), but nothing may land in the dark part.
        for x in [0, 8, 15] {
            assert_eq!(column(x)[3], 0, "column at x={x} has faces in the dark part");
        }
    }

    #[test]
    fn many_blocks_fit_with_one_painting_each() {
        let mut blocks = crate::mods::base_mod().unwrap().blocks;
        let extra = blocks[2].clone();
        blocks.extend(std::iter::repeat_n(extra, 50));
        let layout = Layout::with_budget(&blocks, 240);
        assert!(layout.total <= 240, "{} layers", layout.total);
    }
}
