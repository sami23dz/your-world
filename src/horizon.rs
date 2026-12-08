//! The horizon: terrain beyond the loaded chunks, drawn as big blocks.
//!
//! Far land is built in rings, and the farther the ring the coarser its cells: 2 blocks
//! right at the edge of the real chunks, growing by about 1.4 times per ring up to 64
//! blocks. Each ring reaches 64 cells out, so what you see is about equally sharp on
//! screen at every distance, and no step in detail is bigger than a third. Cells are columns of the same colors as
//! the real blocks, trees are boxes that follow the real trees, and the haze fades
//! everything into the sky, so the real chunks hand over to the horizon without a seam.
//! Everything comes straight from the seeded generator, so nothing has to be visited
//! first. Tiles are built on background threads and kept until they are far behind.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    camera::Projection,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

use crate::generate::{Biome, Generator, HOUSE, SMALL, TOWER};
use crate::material::BlockMaterial;
use crate::noise::unit;
use crate::player::Player;
use crate::settings::{HORIZON_REACH, Settings};
use crate::sky::SkyDome;
use crate::stream::Terrain;

/// Cell sizes in blocks, one per ring, fine to coarse.
const SIZES: [i32; 11] = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64];
pub const LEVELS: usize = SIZES.len();
/// Cells along one side of a tile.
const CELLS: i32 = 32;
/// Tiles being built at the same time. Chunks keep priority on the shared threads.
const BUILDING: usize = 3;

/// Size of a cell, in blocks.
pub fn cell(level: usize) -> i32 {
    SIZES[level]
}

/// Where a level ends: 128, 192, 256, 384 ... 4096 blocks.
pub fn outer(level: usize) -> f32 {
    (64 * cell(level)) as f32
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
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    grass: [f32; 3],
    dirt: [f32; 3],
    stone: [f32; 3],
    sand: [f32; 3],
    water: [f32; 3],
    leaves: [f32; 3],
    snow: [f32; 3],
    wood: [f32; 3],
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
            grass: paint("grass"),
            dirt: paint("dirt"),
            stone: paint("stone"),
            sand: paint("sand"),
            water: paint("water"),
            // Real leaves are speckled with gaps and read darker than their flat average.
            leaves: paint("leaves").map(|c| c * 0.75),
            snow: paint("snow"),
            wood: linear(colors("wood").1),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Water,
    Sand,
    Grass,
    Forest,
    Mountain,
}

#[derive(Clone, Copy)]
struct Cell {
    /// Height of the top face.
    top: i32,
    kind: Kind,
}

/// The cell whose corner is at (x, z).
fn sample(g: &Generator, level: usize, x: i32, z: i32) -> Cell {
    let s = cell(level);
    let c = g.column(x + s / 2, z + s / 2);
    if c.water > c.height {
        return Cell { top: c.water + 1, kind: Kind::Water };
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
        // Trees too small to draw one by one still lift and darken the forest.
        Biome::Forest if s > 4 && s <= 8 => (Kind::Forest, 4),
        Biome::Forest if s > 8 => (Kind::Forest, 9),
        _ => (Kind::Grass, 0),
    };
    Cell { top: height + 1 + canopy, kind }
}

/// Triangles for one tile, before they become a Bevy mesh.
#[derive(Default)]
pub struct TileData {
    /// Set while adding trees: the shader cuts trees exactly at the real chunks' edge.
    tree: bool,
    flags: Vec<[f32; 2]>,
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl TileData {
    /// A flat four-cornered face. `outward` says which side is the front.
    fn quad(&mut self, corners: [Vec3; 4], outward: Vec3, color: [f32; 3]) {
        let base = self.positions.len() as u32;
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        self.positions.extend(corners.map(|c| c.to_array()));
        self.colors.extend([[color[0], color[1], color[2], 1.0]; 4]);
        self.flags.extend([[self.tree as u8 as f32, 0.0]; 4]);
        let order = if normal.dot(outward) >= 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
        self.indices.extend(order.map(|i| base + i));
    }

    fn cuboid(&mut self, min: Vec3, max: Vec3, color: [f32; 3], underside: bool) {
        let (a, b) = (min, max);
        self.quad([Vec3::new(a.x, b.y, a.z), Vec3::new(a.x, b.y, b.z), Vec3::new(b.x, b.y, b.z), Vec3::new(b.x, b.y, a.z)], Vec3::Y, color);
        if underside {
            self.quad([Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, a.y, b.z), Vec3::new(a.x, a.y, b.z)], Vec3::NEG_Y, color);
        }
        self.quad([Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(b.x, b.y, b.z), Vec3::new(b.x, a.y, b.z)], Vec3::X, color);
        self.quad([Vec3::new(a.x, a.y, a.z), Vec3::new(a.x, a.y, b.z), Vec3::new(a.x, b.y, b.z), Vec3::new(a.x, b.y, a.z)], Vec3::NEG_X, color);
        self.quad([Vec3::new(a.x, a.y, b.z), Vec3::new(b.x, a.y, b.z), Vec3::new(b.x, b.y, b.z), Vec3::new(a.x, b.y, b.z)], Vec3::Z, color);
        self.quad([Vec3::new(a.x, a.y, a.z), Vec3::new(a.x, b.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(b.x, a.y, a.z)], Vec3::NEG_Z, color);
    }

    pub fn into_mesh(self, level: usize) -> Mesh {
        // Where the ring starts and ends, for the shader to cut along.
        let ring = vec![[inner(level), outer(level)]; self.positions.len()];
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
pub fn build_tile(g: &Generator, level: usize, tile: IVec2, palette: &Palette) -> TileData {
    let s = cell(level);
    let origin = tile * tile_size(level);
    // One extra ring of cells, so faces between tiles are drawn the same on both sides.
    let side = CELLS + 2;
    let cells: Vec<Cell> = (-1..=CELLS)
        .flat_map(|j| (-1..=CELLS).map(move |i| (i, j)))
        .map(|(i, j)| sample(g, level, origin.x + i * s, origin.y + j * s))
        .collect();
    let at = |i: i32, j: i32| cells[((j + 1) * side + i + 1) as usize];
    let drop = sink(level);
    let vary = |color: [f32; 3], x: i32, z: i32| {
        let v = 0.9 + 0.2 * unit(g.seed, x, level as i32 + 77, z);
        [color[0] * v, color[1] * v, color[2] * v]
    };
    let mut data = TileData::default();
    for j in 0..CELLS {
        for i in 0..CELLS {
            let c = at(i, j);
            let (x0, z0) = ((i * s) as f32, (j * s) as f32);
            let (x1, z1) = (x0 + s as f32, z0 + s as f32);
            let y = c.top as f32 - drop;
            let around = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(di, dj)| at(i + di, j + dj));
            let steep = |n: &Cell| (c.top - n.top).abs() as f32 / s as f32;
            // One steep side is just the edge of a ledge, which stays grass; two is a slope.
            let sides = around.iter().filter(|n| steep(n) >= 0.9).count();
            let slope = around.iter().map(steep).fold(0.0, f32::max);
            let (top, wall) = match c.kind {
                Kind::Water => (palette.water, palette.water),
                Kind::Sand => (palette.sand, palette.dirt),
                Kind::Grass => (palette.grass, palette.dirt),
                Kind::Forest => (palette.leaves, palette.leaves),
                Kind::Mountain if c.top > g.sea + 87 && slope < 2.0 => (palette.snow, palette.stone),
                Kind::Mountain if sides >= 2 => (palette.stone, palette.stone),
                Kind::Mountain => (palette.grass, palette.stone),
            };
            let (wx, wz) = (origin.x + i * s, origin.y + j * s);
            data.quad(
                [Vec3::new(x0, y, z0), Vec3::new(x0, y, z1), Vec3::new(x1, y, z1), Vec3::new(x1, y, z0)],
                Vec3::Y,
                vary(top, wx, wz),
            );
            // Walls down to each lower neighbor.
            for (n, (dx, dz)) in around.iter().zip([(1, 0), (-1, 0), (0, 1), (0, -1)]) {
                let low = n.top as f32 - drop;
                if low >= y {
                    continue;
                }
                let corners = match (dx, dz) {
                    (1, _) => [Vec3::new(x1, y, z0), Vec3::new(x1, y, z1), Vec3::new(x1, low, z1), Vec3::new(x1, low, z0)],
                    (-1, _) => [Vec3::new(x0, y, z0), Vec3::new(x0, y, z1), Vec3::new(x0, low, z1), Vec3::new(x0, low, z0)],
                    (_, 1) => [Vec3::new(x0, y, z1), Vec3::new(x1, y, z1), Vec3::new(x1, low, z1), Vec3::new(x0, low, z1)],
                    _ => [Vec3::new(x0, y, z0), Vec3::new(x1, y, z0), Vec3::new(x1, low, z0), Vec3::new(x0, low, z0)],
                };
                data.quad(corners, Vec3::new(dx as f32, 0.0, dz as f32), vary(wall, wx, wz));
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
    let size = tile_size(level);
    let corner = Vec3::new(origin.x as f32, 0.0, origin.y as f32);
    for &class in classes {
        for b in g.far_trees(class, origin, origin + size) {
            let (min, max) = (b.min - corner, b.max - corner);
            let color = if b.leaves { vary(palette.leaves, b.min.x as i32, b.min.z as i32) } else { palette.wood };
            data.cuboid(min, max, color, b.leaves);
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
}

impl Horizon {
    pub fn new(material: Handle<BlockMaterial>, palette: Palette) -> Self {
        Horizon { material, palette, tiles: HashMap::new() }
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
    player: Single<&Player>,
) {
    let levels = levels_for(HORIZON_REACH[settings.horizon.min(HORIZON_REACH.len() - 1)]);
    let eye = player.feet().xz();

    // A little slack, so walking back and forth over a border does not rebuild tiles.
    horizon.tiles.retain(|&(level, tile), slot| {
        let slack = tile_size(level) as f32 * 0.5;
        let (near, far) = span(level, tile, eye);
        let keep = level < levels && near < outer(level) + slack && far > inner(level) - slack;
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

    if busy >= BUILDING {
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
                if near < outer(level) && far > inner(level) && !horizon.tiles.contains_key(&(level, tile)) {
                    wanted.push((near, level, tile));
                }
            }
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pool = AsyncComputeTaskPool::get();
    for (_, level, tile) in wanted.into_iter().take(BUILDING - busy) {
        let generator = terrain.generator.clone();
        let palette = horizon.palette;
        let task = pool.spawn(async move { build_tile(&generator, level, tile, &palette).into_mesh(level) });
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
        for d in [0.0, 1.0, 127.9, 128.0, 255.9, 256.0, 700.0, 2047.0, 4095.0] {
            let rings = (0..LEVELS).filter(|&l| d >= inner(l) && d < outer(l)).count();
            assert_eq!(rings, 1, "distance {d}");
        }
    }

    #[test]
    fn reach_picks_the_levels() {
        assert_eq!(levels_for(0.0), 0);
        assert_eq!(levels_for(256.0), 3);
        assert_eq!(levels_for(300.0), 3);
        assert_eq!(levels_for(1024.0), 7);
        assert_eq!(levels_for(4096.0), LEVELS);
        // Every setting asks for a whole number of rings.
        for reach in HORIZON_REACH {
            assert!(reach == 0.0 || outer(levels_for(reach) - 1) == reach);
        }
    }

    #[test]
    fn detail_changes_gradually_with_distance() {
        for level in 1..LEVELS {
            let step = cell(level) as f32 / cell(level - 1) as f32;
            assert!(step > 1.0 && step <= 1.5, "level {level}: {step}");
        }
        assert_eq!(cell(0), 2, "the first ring is only twice as coarse as real blocks");
        assert_eq!(cell(LEVELS - 1), 64);
    }

    #[test]
    fn every_level_costs_about_the_same() {
        let g = generator();
        let palette = palette();
        let counts: Vec<usize> = (0..3).map(|l| build_tile(&g, l, IVec2::new(2, -3), &palette).positions.len()).collect();
        // Far tiles cover more ground but hold the same number of cells.
        for c in &counts {
            assert!(*c >= 4 * (CELLS * CELLS) as usize, "{counts:?}");
            assert!(*c < 400_000, "{counts:?}");
        }
    }

    #[test]
    fn tiles_are_built_the_same_every_time() {
        let g = generator();
        let (a, b) = (build_tile(&g, 1, IVec2::new(1, 1), &palette()), build_tile(&g, 1, IVec2::new(1, 1), &palette()));
        assert_eq!(a.positions, b.positions);
        assert_eq!(a.indices, b.indices);
    }

    #[test]
    fn a_tile_is_a_valid_mesh() {
        let g = generator();
        for level in [0, 1, 5] {
            let t = build_tile(&g, level, IVec2::new(0, 0), &palette());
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
        let t = build_tile(&g, 2, IVec2::new(0, 0), &palette());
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
        let c = sample(&g, level, origin.x, origin.y);
        let t = build_tile(&g, level, tile, &palette());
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
            let t = build_tile(&g, level, IVec2::new(3, 4), &palette());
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
    fn tiles_nearest_the_player_come_first() {
        let eye = Vec2::new(10.0, 10.0);
        let (near, far) = span(0, IVec2::new(0, 0), eye);
        assert_eq!(near, 0.0);
        assert!(far > tile_size(0) as f32 * 0.9);
        let (near, _) = span(0, IVec2::new(3, 0), eye);
        assert!((near - (3.0 * tile_size(0) as f32 - 10.0)).abs() < 1e-3);
    }
}
