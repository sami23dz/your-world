//! The horizon: terrain beyond the loaded chunks, drawn as big blocks.
//!
//! Far land is built in rings, and the farther the ring the coarser its cells: 1 block
//! (like the real ones) out to 96 blocks, then 2, 3, 4, 6 ... up to 48 blocks. Each ring
//! reaches 96 cells out, so a cell is never much bigger than a ninety-sixth of its distance and
//! the fog, which thickens with distance, hides the rest. Cells are columns textured like the real
//! blocks, trees are boxes that follow the real trees, and the fog fades everything into the
//! sky, so the real chunks hand over to the horizon without a seam. Everything comes from
//! the seeded generator plus what the player changed. Tiles are built on background
//! threads and kept until they are far behind.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use bevy::{
    asset::RenderAssetUsages,
    camera::Projection,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

use crate::generate::{Biome, Generator, HOUSE, SMALL, Species, TOWER};
use crate::material::BlockMaterial;
use crate::noise::unit;
use crate::player::Player;
use crate::settings::{HORIZON_REACH, Settings};
use crate::sky::SkyDome;
use crate::stream::Terrain;
use crate::world::{CHUNK, Chunk, HEIGHT, World, chunk_of};

/// Cell sizes in blocks, one per ring, fine to coarse.
const SIZES: [i32; 11] = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48];
pub const LEVELS: usize = SIZES.len();
/// Cells along one side of a tile.
const CELLS: i32 = 32;
/// Tiles being built at the same time. Chunks keep priority on the shared threads.
const BUILDING: usize = 3;

/// Size of a cell, in blocks.
pub fn cell(level: usize) -> i32 {
    SIZES[level]
}

/// Where a level ends: 96, 192, 288, 384, 576 ... 4608 blocks. A cell is never much more than
/// a ninety-sixth of its distance, which the fog hides from about halfway out.
pub fn outer(level: usize) -> f32 {
    (96 * cell(level)) as f32
}

/// Where a level starts: where the one before it ends.
pub fn inner(level: usize) -> f32 {
    if level == 0 { 0.0 } else { outer(level - 1) }
}

pub fn tile_size(level: usize) -> i32 {
    CELLS * cell(level)
}

/// How many levels a reach in blocks needs.
pub fn levels_for(reach: f32) -> usize {
    (0..LEVELS).take_while(|&l| outer(l) <= reach).count()
}

/// Where a level's land is first drawn. It starts under the finer ring before it, so a
/// cliff on the border has something behind it instead of a slit of sky.
fn reach_in(level: usize) -> f32 {
    inner(level) * 0.8
}

/// Nearest and farthest distance from a point to a tile.
fn span(level: usize, tile: IVec2, eye: Vec2) -> (f32, f32) {
    let size = tile_size(level) as f32;
    let low = tile.as_vec2() * size;
    let high = low + size;
    let near = eye.clamp(low, high).distance(eye);
    let far = [low, high, Vec2::new(low.x, high.y), Vec2::new(high.x, low.y)]
        .into_iter()
        .map(|c| c.distance(eye))
        .fold(0.0, f32::max);
    (near, far)
}

/// Block colors, linear, for painting the far land.
#[derive(Clone, Debug)]
pub struct Palette {
    /// Top and side color of every block, by id minus one.
    blocks: Arc<[([f32; 3], [f32; 3], [u32; 2])]>,
    /// Texture layer plus one (zero: none) of the top and side of the named blocks.
    layers: Arc<HashMap<String, [u32; 2]>>,
    grass: [f32; 3],
    dirt: [f32; 3],
    stone: [f32; 3],
    sand: [f32; 3],
    water: [f32; 3],
    leaves: [f32; 3],
    pine: [f32; 3],
    snow: [f32; 3],
    /// Leaf and log colour of each tree species.
    trees: [([f32; 3], [f32; 3]); Species::ALL.len()],
}

impl Palette {
    /// `colors` gives the 0xRRGGBB top and side colors of a block by name.
    pub fn new(colors: impl Fn(&str) -> (u32, u32)) -> Self {
        let linear = |rgb: u32| {
            let [_, r, g, b] = rgb.to_be_bytes();
            let c = Color::srgb_u8(r, g, b).to_linear();
            [c.red, c.green, c.blue]
        };
        let paint = |name: &str| linear(colors(name).0);
        Palette {
            blocks: Arc::from(Vec::new()),
            layers: Arc::default(),
            grass: paint("grass"),
            dirt: paint("dirt"),
            stone: paint("stone"),
            sand: paint("sand"),
            water: paint("water"),
            // Real leaves are speckled with gaps and read darker than their flat average.
            leaves: paint("leaves").map(|c| c * 0.75),
            pine: paint("pine_leaves").map(|c| c * 0.75),
            snow: paint("snow"),
            trees: Species::ALL.map(|s| {
                let (log, leaves) = s.names();
                (paint(leaves).map(|c| c * 0.75), linear(colors(log).1))
            }),
        }
    }
}

impl Palette {
    /// Gives the palette the colors of every block (0xRRGGBB top and side, id 1 first), so
    /// whatever the player built shows in its own colors.
    pub fn with_blocks(mut self, colors: impl IntoIterator<Item = (u32, u32, [usize; 2])>) -> Self {
        let linear = |rgb: u32| {
            let [_, r, g, b] = rgb.to_be_bytes();
            let c = Color::srgb_u8(r, g, b).to_linear();
            [c.red, c.green, c.blue]
        };
        self.blocks =
            colors.into_iter().map(|(top, side, l)| (linear(top), linear(side), [l[0] as u32 + 1, l[1] as u32 + 1])).collect();
        self
    }

    /// Texture layers of the blocks the land is made of, by name: `layer(name, side)`.
    pub fn with_layers(mut self, layer: impl Fn(&str, bool) -> usize) -> Self {
        let base = ["grass", "dirt", "stone", "sand", "snow"];
        let trees = Species::ALL.into_iter().flat_map(|s| [s.names().0, s.names().1]);
        self.layers = Arc::new(
            base.into_iter().chain(trees).map(|n| (n.to_string(), [layer(n, false) as u32 + 1, layer(n, true) as u32 + 1])).collect(),
        );
        self
    }

    fn tex(&self, name: &str, side: bool) -> u32 {
        self.layers.get(name).map_or(0, |l| l[side as usize])
    }

    /// Top and side of a block: (color, texture layer plus one).
    fn block(&self, id: u8) -> (([f32; 3], u32), ([f32; 3], u32)) {
        let (t, s, l) = (id as usize).checked_sub(1).and_then(|i| self.blocks.get(i)).copied().unwrap_or(([0.5; 3], [0.5; 3], [0, 0]));
        ((t, l[0]), (s, l[1]))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Ground the player changed: the block on top.
    Block(u8),
    Water,
    Sand,
    Grass,
    Forest,
    Pines,
    Mountain,
}

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    /// Height of the top face.
    top: i32,
    kind: Kind,
    /// How the biome shifts the colour of grass here.
    hue: [f32; 3],
}

/// The cell whose corner is at (x, z).
fn sample(g: &Generator, edits: &FarEdits, level: usize, x: i32, z: i32) -> Cell {
    let s = cell(level);
    if let Some((top, id, _)) = edits.changed(g, IVec2::new(x, z), IVec2::new(x + s, z + s)) {
        let kind = if id == edits.water { Kind::Water } else { Kind::Block(id) };
        return Cell { top: top + 1, kind, hue: [1.0; 3] };
    }
    let c = g.column(x + s / 2, z + s / 2);
    if c.water > c.height {
        return Cell { top: c.water + 1, kind: Kind::Water, hue: [1.0; 3] };
    }
    let mut height = c.height;
    if level <= 1 {
        // Near the real chunks, stay at the lowest corner so no cell can poke through them.
        for (dx, dz) in [(0, 0), (s - 1, 0), (0, s - 1), (s - 1, s - 1)] {
            height = height.min(g.column(x + dx, z + dz).height);
        }
    }
    let (kind, canopy) = match c.biome {
        Biome::Mountains => (Kind::Mountain, 0),
        _ if c.height <= g.sea + 1 => (Kind::Sand, 0),
        Biome::Desert => (Kind::Sand, 0),
        Biome::Pines if s > 4 && s <= 8 => (Kind::Pines, 5),
        Biome::Pines if s > 8 => (Kind::Pines, 11),
        // Trees too small to draw one by one still lift and darken the forest.
        Biome::Forest | Biome::Jungle if s > 4 && s <= 8 => (Kind::Forest, 4),
        Biome::Forest | Biome::Jungle if s > 8 => (Kind::Forest, 9),
        _ => (Kind::Grass, 0),
    };
    let hue = Generator::grass_tint(c.biome);
    Cell { top: height + 1 + canopy, kind, hue }
}

fn mul(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

/// Where the ground differs from what the generator would make: (top, block, change in height).
type Tops = Vec<Option<(i32, u8, i32)>>;

/// What the player changed in chunks that are not loaded, so the horizon can show it.
#[derive(Clone, Default)]
pub struct FarEdits {
    chunks: Arc<HashMap<IVec2, (u64, Arc<BTreeMap<(i32, i32, i32), u8>>)>>,
    tops: Arc<Mutex<HashMap<IVec2, (u64, Arc<Tops>)>>>,
    leaves: Vec<u8>,
    water: u8,
}

/// The highest block that is not air or leaves, as (height, id).
fn ground(chunk: &Chunk, leaves: &[u8], x: i32, z: i32) -> (i32, u8) {
    for y in (0..chunk.top.min(HEIGHT)).rev() {
        let id = chunk.get(x, y, z);
        if id != 0 && !leaves.contains(&id) {
            return (y, id);
        }
    }
    (-1, 0)
}

impl FarEdits {
    pub fn new(leaves: Vec<u8>, water: u8) -> Self {
        FarEdits { leaves, water, ..FarEdits::default() }
    }

    fn tops(&self, g: &Generator, pos: IVec2) -> Option<Arc<Tops>> {
        let (hash, edits) = self.chunks.get(&pos)?;
        if let Some((h, t)) = self.tops.lock().unwrap().get(&pos)
            && h == hash
        {
            return Some(t.clone());
        }
        let pristine = g.chunk(pos);
        let mut edited = pristine.clone();
        for (&(x, y, z), &id) in edits.iter() {
            edited.set(x, y, z, id);
        }
        let mut tops = vec![None; (CHUNK * CHUNK) as usize];
        for z in 0..CHUNK {
            for x in 0..CHUNK {
                let (before, after) = (ground(&pristine, &self.leaves, x, z), ground(&edited, &self.leaves, x, z));
                if before != after {
                    tops[(z * CHUNK + x) as usize] = Some((after.0, after.1, after.0 - before.0));
                }
            }
        }
        let tops = Arc::new(tops);
        self.tops.lock().unwrap().insert(pos, (*hash, tops.clone()));
        Some(tops)
    }

    /// The biggest change to the ground inside a rectangle of blocks (max exclusive).
    fn changed(&self, g: &Generator, min: IVec2, max: IVec2) -> Option<(i32, u8, i32)> {
        if self.chunks.is_empty() {
            return None;
        }
        let (c0, c1) = (min.div_euclid(IVec2::splat(CHUNK)), (max - 1).div_euclid(IVec2::splat(CHUNK)));
        let mut best: Option<(i32, u8, i32)> = None;
        for cz in c0.y..=c1.y {
            for cx in c0.x..=c1.x {
                let pos = IVec2::new(cx, cz);
                let Some(tops) = self.tops(g, pos) else { continue };
                let (lo, hi) = (min.max(pos * CHUNK) - pos * CHUNK, (max.min(pos * CHUNK + CHUNK)) - pos * CHUNK);
                for z in lo.y..hi.y {
                    for x in lo.x..hi.x {
                        if let Some(t) = tops[(z * CHUNK + x) as usize]
                            && best.is_none_or(|b| t.2.abs() > b.2.abs())
                        {
                            best = Some(t);
                        }
                    }
                }
            }
        }
        best
    }
}

fn hash_edits(edits: &BTreeMap<(i32, i32, i32), u8>) -> u64 {
    edits.iter().fold(0xcbf29ce484222325u64, |h, (&(x, y, z), &id)| {
        [x as u64, y as u64, z as u64, id as u64].iter().fold(h, |h, &v| (h ^ v).wrapping_mul(0x100000001b3))
    })
}

/// Triangles for one tile, before they become a Bevy mesh.
#[derive(Default)]
pub struct TileData {
    /// Set while adding trees: the shader cuts trees exactly at the real chunks' edge.
    tree: bool,
    flags: Vec<[f32; 2]>,
    /// Blocks a texture repeats over, so small cells show it whole and big ones repeat it.
    period: u32,
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl TileData {
    /// A flat four-cornered face. `outward` says which side is the front.
    fn quad(&mut self, corners: [Vec3; 4], outward: Vec3, color: [f32; 3], layer: u32) {
        let base = self.positions.len() as u32;
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        self.positions.extend(corners.map(|c| c.to_array()));
        self.colors.extend([[color[0], color[1], color[2], 1.0]; 4]);
        let code = if layer > 0 { (self.period.max(1) * 512 + layer) as f32 } else { 0.0 };
        self.flags.extend([[self.tree as u8 as f32, code]; 4]);
        let order = if normal.dot(outward) >= 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
        self.indices.extend(order.map(|i| base + i));
    }

    fn cuboid(&mut self, min: Vec3, max: Vec3, color: [f32; 3], layer: u32, underside: bool) {
        let (a, b) = (min, max);
        self.quad([Vec3::new(a.x, b.y, a.z), Vec3::new(a.x, b.y, b.z), Vec3::new(b.x, b.y, b.z), Vec3::new(b.x, b.y, a.z)], Vec3::Y, color, layer);
        if underside {
            self.quad([Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, a.y, b.z), Vec3::new(a.x, a.y, b.z)], Vec3::NEG_Y, color, layer);
        }
        self.quad([Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(b.x, b.y, b.z), Vec3::new(b.x, a.y, b.z)], Vec3::X, color, layer);
        self.quad([Vec3::new(a.x, a.y, a.z), Vec3::new(a.x, a.y, b.z), Vec3::new(a.x, b.y, b.z), Vec3::new(a.x, b.y, a.z)], Vec3::NEG_X, color, layer);
        self.quad([Vec3::new(a.x, a.y, b.z), Vec3::new(b.x, a.y, b.z), Vec3::new(b.x, b.y, b.z), Vec3::new(a.x, b.y, b.z)], Vec3::Z, color, layer);
        self.quad([Vec3::new(a.x, a.y, a.z), Vec3::new(a.x, b.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(b.x, a.y, a.z)], Vec3::NEG_Z, color, layer);
    }

    pub fn into_mesh(self, level: usize) -> Mesh {
        // Where the ring starts and ends, for the shader to cut along. Trees do not overlap:
        // they would show twice.
        let ring: Vec<[f32; 2]> = self
            .flags
            .iter()
            .map(|f| [if f[0] > 0.5 { inner(level) } else { reach_in(level) }, outer(level)])
            .collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, ring)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.flags)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// How far a level's terrain sits below its true height, so real chunks and finer
/// levels always cover it where they overlap.
fn sink(level: usize) -> f32 {
    1.0 + cell(level) as f32 * 0.12
}

/// Builds one tile of one level. Positions are relative to the tile's corner.
pub fn build_tile(g: &Generator, edits: &FarEdits, level: usize, tile: IVec2, palette: &Palette) -> TileData {
    let s = cell(level);
    let origin = tile * tile_size(level);
    // One extra ring of cells, so faces between tiles are drawn the same on both sides.
    let side = CELLS + 2;
    let cells: Vec<Cell> = (-1..=CELLS)
        .flat_map(|j| (-1..=CELLS).map(move |i| (i, j)))
        .map(|(i, j)| sample(g, edits, level, origin.x + i * s, origin.y + j * s))
        .collect();
    let at = |i: i32, j: i32| cells[((j + 1) * side + i + 1) as usize];
    let drop = sink(level);
    // Grass colour fades over biome edges: each cell averages the land around it.
    let hue_at = |i: i32, j: i32| {
        let (mut sum, mut n) = ([0.0; 3], 0.0);
        for (a, b) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
            let near = at(i + a, j + b);
            if matches!(near.kind, Kind::Grass | Kind::Forest | Kind::Pines | Kind::Mountain) {
                (0..3).for_each(|k| sum[k] += near.hue[k]);
                n += 1.0;
            }
        }
        if n == 0.0 { [1.0; 3] } else { sum.map(|v| v / n) }
    };
    let vary = |color: [f32; 3], x: i32, z: i32| {
        let v = 0.9 + 0.2 * unit(g.seed, x, level as i32 + 77, z);
        [color[0] * v, color[1] * v, color[2] * v]
    };
    // Textured faces take the texture's own colors, only brightened or dimmed a little.
    let tint = |(color, layer): ([f32; 3], u32), x: i32, z: i32| vary(if layer > 0 { [1.0; 3] } else { color }, x, z);
    let mut data = TileData { period: s.min(4) as u32, ..TileData::default() };
    for j in 0..CELLS {
        let mut merged_to = 0;
        for i in 0..CELLS {
            let c = at(i, j);
            let (x0, z0) = ((i * s) as f32, (j * s) as f32);
            let (x1, z1) = (x0 + s as f32, z0 + s as f32);
            let y = c.top as f32 - drop;
            let look = |color: [f32; 3], name: &str, side: bool| (color, palette.tex(name, side));
            let plain = |kind: Kind| match kind {
                Kind::Water => ((palette.water, 0), (palette.water, 0)),
                Kind::Block(id) => palette.block(id),
                Kind::Sand => (look(palette.sand, "sand", false), look(palette.sand, "sand", true)),
                Kind::Grass => (look(palette.grass, "grass", false), look(palette.dirt, "grass", true)),
                Kind::Forest => (look(palette.leaves, "leaves", false), look(palette.leaves, "leaves", true)),
                Kind::Pines => (look(palette.pine, "pine_leaves", false), look(palette.pine, "pine_leaves", true)),
                Kind::Mountain => unreachable!(),
            };
            // Flat ground with no edge anywhere near is one long quad per run, not one per cell.
            let flat = |i: i32, j: i32| {
                let c = at(i, j);
                c.kind != Kind::Mountain && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(a, b)| at(i + a, j + b).top == c.top)
            };
            if flat(i, j) {
                if i < merged_to {
                    continue;
                }
                let mut end = i + 1;
                while end < CELLS && flat(end, j) && at(end, j) == c && hue_at(end, j) == hue_at(i, j) {
                    end += 1;
                }
                merged_to = end;
                let (top, _) = plain(c.kind);
                data.quad(
                    [Vec3::new(x0, y, z0), Vec3::new(x0, y, z1), Vec3::new((end * s) as f32, y, z1), Vec3::new((end * s) as f32, y, z0)],
                    Vec3::Y,
                    mul(tint(top, origin.x + i * s, origin.y + j * s), hue_at(i, j)),
                    top.1,
                );
                continue;
            }
            let around = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(di, dj)| at(i + di, j + dj));
            let steep = |n: &Cell| (c.top - n.top).abs() as f32 / s as f32;
            // One steep side is just the edge of a ledge, which stays grass; two is a slope.
            let sides = around.iter().filter(|n| steep(n) >= 0.9).count();
            let slope = around.iter().map(steep).fold(0.0, f32::max);
            let (top, wall) = match c.kind {
                Kind::Water | Kind::Block(_) | Kind::Sand | Kind::Grass | Kind::Forest | Kind::Pines => plain(c.kind),
                Kind::Mountain if g.far_snowy(origin.x + i * s, origin.y + j * s, c.top, slope) => (look(palette.snow, "snow", false), look(palette.stone, "stone", true)),
                Kind::Mountain if sides >= 2 => (look(palette.stone, "stone", false), look(palette.stone, "stone", true)),
                Kind::Mountain => (look(palette.grass, "grass", false), look(palette.stone, "stone", true)),
            };
            let (wx, wz) = (origin.x + i * s, origin.y + j * s);
            // Ridges catch the light and gullies stay dim, so far rock shows its shape.
            let rock = c.kind == Kind::Mountain;
            let relief = (c.top * 4 - around.iter().map(|n| n.top).sum::<i32>()) as f32 / (4 * s) as f32;
            let shape = if rock { 1.0 + (relief * 0.22).clamp(-0.3, 0.18) } else { 1.0 };
            let tint = |look: ([f32; 3], u32), x: i32, z: i32| tint(look, x, z).map(|v| v * shape);
            data.quad(
                [Vec3::new(x0, y, z0), Vec3::new(x0, y, z1), Vec3::new(x1, y, z1), Vec3::new(x1, y, z0)],
                Vec3::Y,
                mul(tint(top, wx, wz), hue_at(i, j)),
                top.1,
            );
            let cap = match c.kind {
                Kind::Mountain => g.snow_cap(wx, wz).map(|h| h as f32 - drop),
                _ => None,
            };
            let snow = (palette.snow, palette.tex("snow", true));
            // Walls down to each lower neighbor.
            for (n, (dx, dz)) in around.iter().zip([(1, 0), (-1, 0), (0, 1), (0, -1)]) {
                let low = n.top as f32 - drop;
                if low >= y {
                    continue;
                }
                let mut side = |top: f32, bottom: f32, look: ([f32; 3], u32)| {
                    let (a, b) = match (dx, dz) {
                        (1, _) => ((x1, z0), (x1, z1)),
                        (-1, _) => ((x0, z0), (x0, z1)),
                        (_, 1) => ((x0, z1), (x1, z1)),
                        _ => ((x0, z0), (x1, z0)),
                    };
                    let corners = [Vec3::new(a.0, top, a.1), Vec3::new(b.0, top, b.1), Vec3::new(b.0, bottom, b.1), Vec3::new(a.0, bottom, a.1)];
                    data.quad(corners, Vec3::new(dx as f32, 0.0, dz as f32), tint(look, wx, wz), look.1);
                    // Rock walls darken toward their foot.
                    if rock {
                        let n = data.colors.len();
                        for color in &mut data.colors[n - 2..] {
                            color[..3].iter_mut().for_each(|v| *v *= 0.7);
                        }
                    }
                };
                // Summits are white all over, which is what shows from below.
                match cap {
                    Some(cap) if y > cap && low < cap => {
                        side(y, cap, snow);
                        side(cap, low, wall);
                    }
                    Some(cap) if y > cap => side(y, low, snow),
                    // Gentle grass steps wear turf, like the real blocks.
                    _ if c.kind == Kind::Grass && y - low <= s as f32 * 1.5 => side(y, low, top),
                    _ => side(y, low, wall),
                }
            }
        }
    }
    // Trees: the finer the level, the smaller the trees worth drawing one by one.
    let classes: &[usize] = match s {
        ..=4 => &[SMALL, HOUSE, TOWER],
        ..=8 => &[HOUSE, TOWER],
        _ => &[TOWER],
    };
    data.tree = true;
    data.period = 2;
    let size = tile_size(level);
    let corner = Vec3::new(origin.x as f32, 0.0, origin.y as f32);
    for &class in classes {
        for b in g.far_trees(class, origin, origin + size) {
            let at = IVec2::new(((b.min.x + b.max.x) / 2.0) as i32, ((b.min.z + b.max.z) / 2.0) as i32);
            if edits.changed(g, at - 1, at + 2).is_some() {
                continue;
            }
            let (min, max) = (b.min - corner, b.max - corner);
            let (log, crown) = b.species.names();
            let (leaf_color, log_color) = palette.trees[b.species as usize];
            let (color, layer) = if b.leaves {
                (leaf_color, palette.tex(crown, false))
            } else {
                (log_color, palette.tex(log, true))
            };
            let tinted = tint((color, layer), b.min.x as i32, b.min.z as i32);
            data.cuboid(min, max, if b.leaves { tinted } else { tint((color, layer), 0, 0) }, layer, b.leaves);
        }
    }
    data
}

enum Slot {
    Building(Task<Mesh>),
    Ready(Entity),
}

#[derive(Resource)]
pub struct Horizon {
    material: Handle<BlockMaterial>,
    palette: Palette,
    tiles: HashMap<(usize, IVec2), Slot>,
    edits: FarEdits,
    /// Every edited chunk with a fingerprint of its edits, and the version it was read at.
    all: HashMap<IVec2, (u64, Arc<BTreeMap<(i32, i32, i32), u8>>)>,
    version: Option<u64>,
    wait: f32,
}

impl Horizon {
    pub fn new(material: Handle<BlockMaterial>, palette: Palette, edits: FarEdits) -> Self {
        Horizon { material, palette, tiles: HashMap::new(), edits, all: HashMap::new(), version: None, wait: 0.0 }
    }

    /// Looks for edited chunks that left or entered the loaded area, or changed, and throws
    /// away the tiles that show them so they are built again.
    fn follow_edits(&mut self, world: &World, commands: &mut Commands) {
        if self.version != Some(world.edit_version()) {
            self.version = Some(world.edit_version());
            let old = std::mem::take(&mut self.all);
            for (&pos, edits) in world.edits() {
                let hash = hash_edits(edits);
                let kept = old.get(&pos).filter(|(h, _)| *h == hash).map(|(_, e)| e.clone());
                self.all.insert(pos, (hash, kept.unwrap_or_else(|| Arc::new(edits.clone()))));
            }
        }
        // Loaded chunks show themselves.
        let far: HashMap<IVec2, (u64, Arc<BTreeMap<(i32, i32, i32), u8>>)> =
            self.all.iter().filter(|(pos, _)| !world.loaded(**pos)).map(|(p, v)| (*p, v.clone())).collect();
        let mut changed = Vec::new();
        for (pos, (hash, _)) in &far {
            if self.edits.chunks.get(pos).is_none_or(|(h, _)| h != hash) {
                changed.push(*pos);
            }
        }
        changed.extend(self.edits.chunks.keys().filter(|p| !far.contains_key(*p)));
        if changed.is_empty() {
            return;
        }
        self.edits.chunks = Arc::new(far);
        for pos in changed {
            let (low, high) = (pos * CHUNK, pos * CHUNK + CHUNK);
            for level in 0..LEVELS {
                let (size, pad) = (tile_size(level), cell(level));
                let (first, last) = ((low - pad).div_euclid(IVec2::splat(size)), (high + pad).div_euclid(IVec2::splat(size)));
                for z in first.y..=last.y {
                    for x in first.x..=last.x {
                        if let Some(Slot::Ready(entity)) = self.tiles.remove(&(level, IVec2::new(x, z))) {
                            commands.entity(entity).despawn();
                        }
                    }
                }
            }
        }
    }

    /// Removes every tile, before another world replaces this one.
    pub fn despawn_all(&mut self, commands: &mut Commands) {
        for (_, slot) in self.tiles.drain() {
            if let Slot::Ready(entity) = slot {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// Builds the tiles the rings need, nearest first, and drops the ones left far behind.
pub fn stream_horizon(
    mut commands: Commands,
    mut horizon: ResMut<Horizon>,
    mut meshes: ResMut<Assets<Mesh>>,
    terrain: Res<Terrain>,
    settings: Res<Settings>,
    time: Res<Time>,
    player: Single<&Player>,
) {
    horizon.wait -= time.delta_secs();
    if horizon.wait <= 0.0 {
        horizon.wait = 0.5;
        horizon.follow_edits(&terrain.world, &mut commands);
    }
    let levels = levels_for(HORIZON_REACH[settings.horizon.min(HORIZON_REACH.len() - 1)]);
    let eye = player.feet().xz();
    // Tiles lying well inside the real chunks are never seen (only chunks that are drawn count).
    let drawn = terrain.drawn_radius(chunk_of(player.feet().floor().as_ivec3()));
    let hidden = (drawn.max(0) * CHUNK) as f32 * 0.6;

    // A little slack, so walking back and forth over a border does not rebuild tiles.
    horizon.tiles.retain(|&(level, tile), slot| {
        let slack = tile_size(level) as f32 * 0.5;
        let (near, far) = span(level, tile, eye);
        let keep = level < levels && near < outer(level) + slack && far > reach_in(level) - slack && far > hidden;
        if let (false, Slot::Ready(entity)) = (keep, &*slot) {
            commands.entity(*entity).despawn();
        }
        keep
    });

    let material = horizon.material.clone();
    let mut busy = 0;
    for (&(level, tile), slot) in horizon.tiles.iter_mut() {
        let done = match slot {
            Slot::Building(task) => block_on(future::poll_once(task)),
            Slot::Ready(_) => continue,
        };
        match done {
            Some(mesh) => {
                let at = (tile * tile_size(level)).as_vec2();
                let entity = commands
                    .spawn((
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(material.clone()),
                        Transform::from_xyz(at.x, 0.0, at.y),
                        NotShadowCaster,
                    ))
                    .id();
                *slot = Slot::Ready(entity);
            }
            None => busy += 1,
        }
    }

    // The real chunks come first: the horizon starts once they are all loaded and drawn.
    if busy >= BUILDING || !terrain.settled(chunk_of(player.feet().floor().as_ivec3())) {
        return;
    }
    let mut wanted = Vec::new();
    for level in 0..levels {
        let size = tile_size(level);
        let reach = outer(level);
        let first = ((eye - reach) / size as f32).floor().as_ivec2();
        let last = ((eye + reach) / size as f32).floor().as_ivec2();
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                let tile = IVec2::new(x, z);
                let (near, far) = span(level, tile, eye);
                if near < outer(level) && far > reach_in(level) && far > hidden && !horizon.tiles.contains_key(&(level, tile)) {
                    wanted.push((near, level, tile));
                }
            }
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pool = AsyncComputeTaskPool::get();
    for (_, level, tile) in wanted.into_iter().take(BUILDING - busy) {
        let generator = terrain.generator.clone();
        let (palette, edits) = (horizon.palette.clone(), horizon.edits.clone());
        let task = pool.spawn(async move { build_tile(&generator, &edits, level, tile, &palette).into_mesh(level) });
        horizon.tiles.insert((level, tile), Slot::Building(task));
    }
}

/// Moves the far plane and the sky out past the horizon.
pub fn fit_camera(
    settings: Res<Settings>,
    mut camera: Single<&mut Projection, With<Camera3d>>,
    mut dome: Single<&mut Transform, With<SkyDome>>,
) {
    let reach = HORIZON_REACH[settings.horizon.min(HORIZON_REACH.len() - 1)];
    // The sky is a sphere around the camera: it must lie beyond the farthest terrain.
    let sky = if reach > 0.0 { reach + 400.0 } else { 700.0 };
    let far = if reach > 0.0 { sky * 1.05 } else { 1000.0 };
    if let Projection::Perspective(p) = &mut **camera
        && p.far != far
    {
        p.far = far;
    }
    let scale = Vec3::splat(sky / 700.0);
    if dome.scale != scale {
        dome.scale = scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generator() -> Generator {
        Generator::new(7, &crate::mods::base_mod().unwrap())
    }

    fn palette() -> Palette {
        Palette::new(|name| (name.len() as u32 * 0x0f0f0f, 0x303030))
    }

    #[test]
    fn the_rings_meet_without_gaps_or_overlap() {
        for level in 1..LEVELS {
            assert_eq!(inner(level), outer(level - 1));
        }
        for d in [0.0, 1.0, 95.9, 96.0, 191.9, 192.0, 700.0, 2047.0, 4607.0] {
            let rings = (0..LEVELS).filter(|&l| d >= inner(l) && d < outer(l)).count();
            assert_eq!(rings, 1, "distance {d}");
        }
    }

    #[test]
    fn reach_picks_the_levels() {
        assert_eq!(levels_for(0.0), 0);
        assert_eq!(levels_for(288.0), 3);
        assert_eq!(levels_for(300.0), 3);
        assert_eq!(levels_for(1152.0), 7);
        assert_eq!(levels_for(4608.0), LEVELS);
        // Every setting asks for a whole number of rings.
        for reach in HORIZON_REACH {
            assert!(reach == 0.0 || outer(levels_for(reach) - 1) == reach);
        }
    }

    /// `cargo test horizon_cost -- --ignored --nocapture`: triangles for every reach, eye at the origin.
    #[test]
    #[ignore]
    fn horizon_cost() {
        let g = generator();
        for reach in HORIZON_REACH.into_iter().skip(1).take(3) {
            let (mut tris, mut tiles) = (0, 0);
            for level in 0..levels_for(reach) {
                let size = tile_size(level);
                let n = (outer(level) / size as f32).ceil() as i32;
                for z in -n..n {
                    for x in -n..n {
                        let tile = IVec2::new(x, z);
                        let (near, far) = span(level, tile, Vec2::ZERO);
                        if near < outer(level) && far > reach_in(level) && far > 77.0 {
                            tris += build_tile(&g, &FarEdits::default(), level, tile, &palette()).indices.len() / 3;
                            tiles += 1;
                        }
                    }
                }
            }
            println!("reach {reach}: {tiles} tiles, {tris} triangles");
        }
    }

    #[test]
    fn detail_changes_gradually_with_distance() {
        for level in 1..LEVELS {
            let step = cell(level) as f32 / cell(level - 1) as f32;
            assert!(step > 1.0 && step <= 2.0, "level {level}: {step}");
        }
        assert_eq!(cell(0), 1, "the first ring has the size of real blocks");
        assert_eq!(cell(LEVELS - 1), 48);
    }

    #[test]
    fn every_level_costs_about_the_same() {
        let g = generator();
        let palette = palette();
        let counts: Vec<usize> = (0..3).map(|l| build_tile(&g, &FarEdits::default(), l, IVec2::new(2, -3), &palette).positions.len()).collect();
        // Far tiles cover more ground but hold the same number of cells.
        for c in &counts {
            assert!(*c >= 4 * CELLS as usize, "{counts:?}");
            assert!(*c < 400_000, "{counts:?}");
        }
    }

    #[test]
    fn tiles_are_built_the_same_every_time() {
        let g = generator();
        let (a, b) = (build_tile(&g, &FarEdits::default(), 1, IVec2::new(1, 1), &palette()), build_tile(&g, &FarEdits::default(), 1, IVec2::new(1, 1), &palette()));
        assert_eq!(a.positions, b.positions);
        assert_eq!(a.indices, b.indices);
    }

    #[test]
    fn a_tile_is_a_valid_mesh() {
        let g = generator();
        for level in [0, 1, 5] {
            let t = build_tile(&g, &FarEdits::default(), level, IVec2::new(0, 0), &palette());
            assert_eq!(t.positions.len(), t.colors.len());
            assert!(t.indices.len() % 3 == 0);
            assert!(t.indices.iter().all(|&i| (i as usize) < t.positions.len()));
            assert!(t.positions.iter().flatten().all(|v| v.is_finite()));
            assert!(t.colors.iter().flatten().all(|v| (0.0..=1.5).contains(v)));
        }
    }

    #[test]
    fn faces_point_away_from_the_land() {
        let g = generator();
        let t = build_tile(&g, &FarEdits::default(), 2, IVec2::new(0, 0), &palette());
        // The first face of every tile is the top of a cell: it must face up.
        let p = |i: usize| Vec3::from(t.positions[t.indices[i] as usize]);
        let normal = (p(1) - p(0)).cross(p(2) - p(0));
        assert!(normal.y > 0.0, "{normal:?}");
    }

    #[test]
    fn a_cell_stands_at_the_height_of_the_ground() {
        let g = generator();
        let (level, tile) = (2, IVec2::new(5, 5));
        let origin = tile * tile_size(level);
        let c = sample(&g, &FarEdits::default(), level, origin.x, origin.y);
        let t = build_tile(&g, &FarEdits::default(), level, tile, &palette());
        let expected = c.top as f32 - sink(level);
        assert!((t.positions[0][1] - expected).abs() < 1e-3, "{} vs {expected}", t.positions[0][1]);
        let ground = g.column(origin.x + cell(level) / 2, origin.y + cell(level) / 2);
        assert!(c.top >= ground.height.min(g.sea), "the cell never sinks below its ground");
    }

    #[test]
    fn far_trees_fit_their_tile_and_stay_put() {
        let g = generator();
        let mut found = 0;
        for class in [SMALL, HOUSE, TOWER] {
            for x in -6..6 {
                let (lo, hi) = (IVec2::new(x * 128, 0), IVec2::new(x * 128 + 128, 128));
                let trees = g.far_trees(class, lo, hi);
                assert_eq!(trees, g.far_trees(class, lo, hi));
                for b in &trees {
                    assert!(b.min.x < b.max.x && b.min.y < b.max.y && b.min.z < b.max.z);
                }
                found += trees.len();
            }
        }
        assert!(found > 0, "a seed's world has trees somewhere in 1500 blocks");
        // Tiles side by side never draw the same tree twice.
        let both = g.far_trees(TOWER, IVec2::new(0, 0), IVec2::new(512, 512)).len();
        let halves = g.far_trees(TOWER, IVec2::new(0, 0), IVec2::new(256, 512)).len()
            + g.far_trees(TOWER, IVec2::new(256, 0), IVec2::new(512, 512)).len();
        assert_eq!(both, halves);
    }

    /// `cargo test --release timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing() {
        let g = generator();
        for level in 0..LEVELS {
            let start = std::time::Instant::now();
            let t = build_tile(&g, &FarEdits::default(), level, IVec2::new(3, 4), &palette());
            println!("level {level}: {:?}, {} vertices", start.elapsed(), t.positions.len());
        }
        // How many tiles a full horizon holds around one spot.
        let eye = Vec2::new(10.0, 10.0);
        let tiles: usize = (0..LEVELS)
            .map(|l| {
                let size = tile_size(l);
                let r = (outer(l) / size as f32).ceil() as i32 + 1;
                (-r..=r).flat_map(|z| (-r..=r).map(move |x| IVec2::new(x, z)))
                    .filter(|&t| { let (n, f) = span(l, t, eye); n < outer(l) && f > inner(l) })
                    .count()
            })
            .sum();
        println!("tiles in a full horizon: {tiles}");
    }

    #[test]
    fn edits_show_in_the_far_land_and_remove_trees() {
        let g = generator();
        let stone = crate::mods::base_mod().unwrap().id("stone");
        let pos = IVec2::new(40, 40);
        let mut edits = BTreeMap::new();
        for y in 0..220 {
            edits.insert((3, y, 3), stone);
        }
        let mut far = FarEdits::new(g.foliage_ids(), 0);
        far.chunks = Arc::new(HashMap::from([(pos, (hash_edits(&edits), Arc::new(edits)))]));
        let (x, z) = (pos.x * CHUNK + 3, pos.y * CHUNK + 3);
        let cell = sample(&g, &far, 0, x, z);
        assert_eq!(cell.kind, Kind::Block(stone));
        assert_eq!(cell.top, 220);
        // Another chunk is untouched.
        let plain = sample(&g, &far, 0, 0, 0);
        assert_eq!(plain.top, sample(&g, &FarEdits::default(), 0, 0, 0).top);
        // A coarse cell holding the tower shows it too.
        assert_eq!(sample(&g, &far, 5, x.div_euclid(8) * 8, z.div_euclid(8) * 8).top, 220);
        // Changing the edits changes what the cache returns.
        let tile = IVec2::new(x.div_euclid(tile_size(0)), z.div_euclid(tile_size(0)));
        let (with, without) = (build_tile(&g, &far, 0, tile, &palette()), build_tile(&g, &FarEdits::default(), 0, tile, &palette()));
        assert!(with.positions.iter().any(|p| p[1] > 200.0));
        assert!(without.positions.iter().all(|p| p[1] < 200.0));
    }

    #[test]
    fn tiles_nearest_the_player_come_first() {
        let eye = Vec2::new(10.0, 10.0);
        let (near, far) = span(0, IVec2::new(0, 0), eye);
        assert_eq!(near, 0.0);
        assert!(far > tile_size(0) as f32 * 0.9);
        let (near, _) = span(0, IVec2::new(3, 0), eye);
        assert!((near - (3.0 * tile_size(0) as f32 - 10.0)).abs() < 1e-3);
    }
}
