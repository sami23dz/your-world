//! Turns a seed into terrain, water, caves and trees, one chunk at a time.
//! Everything is a pure function of the seed, so chunk order never matters.

use std::sync::Arc;

use bevy::math::{IVec2, IVec3, Vec3};

use crate::mods::Registry;
use crate::noise::{fbm, hash, noise2, noise3, unit};
use crate::world::{CHUNK, Chunk, HEIGHT};

mod land;
mod plates;
mod rivers;

/// Which land a world is made of. Worlds keep the recipe they were created with.
pub const CLASSIC: u32 = 1;
pub const LATEST: u32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Biome {
    Ocean,
    Plains,
    Forest,
    Mountains,
    River,
    Pines,
    Desert,
    Savanna,
    Jungle,
    /// A pond in the desert with grass and palms around it.
    Oasis,
}

#[derive(Clone, Copy)]
pub struct Column {
    pub height: i32,
    pub biome: Biome,
    /// Top of the water above the ground here (a sea, a lake or a mountain pond).
    pub water: i32,
}

/// A box of a distant tree: a trunk (wood) or a canopy (leaves).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeBox {
    pub min: Vec3,
    pub max: Vec3,
    pub leaves: bool,
    pub species: Species,
}

/// Size classes of trees, as in `SIZES`.
pub const SMALL: usize = 0;
pub const HOUSE: usize = 1;
pub const TOWER: usize = 2;

#[derive(Clone)]
pub struct Generator {
    pub seed: u64,
    recipe: u32,
    /// Log and leaf block of each `Species`.
    species_blocks: [(u8, u8); Species::ALL.len()],
    grass: u8,
    dirt: u8,
    stone: u8,
    sand: u8,
    water: u8,
    snow: u8,
    pub sea: i32,
    hills: f32,
    mountains: f32,
    forest: f32,
    trees: f32,
    caves: f32,
    rivers: Arc<rivers::Rivers>,
    /// Mountain barriers west and east of a point, on a coarse grid (see `rain`).
    rain: Arc<std::sync::Mutex<std::collections::HashMap<(i32, i32), (f32, f32)>>>,
    /// Mods that get to reshape each chunk after the built-in terrain.
    mods: Arc<Registry>,
}

const STEP: i32 = 4;

/// Trilinear mix of the eight surrounding grid samples.
fn blend(t: Vec3, sample: impl Fn(IVec3) -> [f32; 3]) -> [f32; 3] {
    let mut out = [0.0; 3];
    for corner in 0..8 {
        let d = IVec3::new(corner & 1, (corner >> 1) & 1, corner >> 2);
        let weight = |t: f32, d: i32| if d == 1 { t } else { 1.0 - t };
        let w = weight(t.x, d.x) * weight(t.y, d.y) * weight(t.z, d.z);
        if w > 0.0 {
            let s = sample(d);
            for i in 0..3 {
                out[i] += s[i] * w;
            }
        }
    }
    out
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which kind of tree grows at a spot. Each has its own log and leaf blocks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Oak,
    /// Spruce and pine.
    Pine,
    Acacia,
    Birch,
    Jungle,
    /// Desert oases.
    Palm,
    /// River and lake banks.
    Willow,
}

impl Species {
    pub const ALL: [Species; 7] =
        [Species::Oak, Species::Pine, Species::Acacia, Species::Birch, Species::Jungle, Species::Palm, Species::Willow];

    /// Names of the log and leaf blocks.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Species::Oak => ("wood", "leaves"),
            Species::Pine => ("spruce_log", "pine_leaves"),
            Species::Acacia => ("acacia_log", "acacia_leaves"),
            Species::Birch => ("birch_log", "birch_leaves"),
            Species::Jungle => ("jungle_log", "jungle_leaves"),
            Species::Palm => ("palm_log", "palm_leaves"),
            Species::Willow => ("willow_log", "willow_leaves"),
        }
    }
}

/// Size classes: grid spacing, chance, and how far a tree can reach sideways.
#[derive(Clone, Copy, PartialEq)]
enum Size {
    Small,
    House,
    Tower,
}

const SIZES: [(Size, i32, i32); 3] = [(Size::Small, 9, 5), (Size::House, 19, 11), (Size::Tower, 72, 22)];

/// A crown as three tiers, narrow at both ends, so it reads as a rounded cloud.
fn tiers(put: &mut impl FnMut(Vec3, f32, f32, f32, bool), center: Vec3, half: f32, low: f32, high: f32) {
    let third = (high - low) / 3.0;
    for (tier, share) in [0.7, 1.0, 0.6].into_iter().enumerate() {
        put(center, half * share, low + third * tier as f32, low + third * (tier + 1) as f32, true);
    }
}

impl Generator {
    pub fn new(seed: u64, mods: &Registry) -> Self {
        Generator {
            seed,
            recipe: CLASSIC,
            species_blocks: Species::ALL.map(|s| {
                let (log, leaves) = s.names();
                // A mod that lacks a tree's blocks gets oak instead of air.
                let or_oak = |name: &str, oak: &str| Some(mods.id(name)).filter(|&id| id != 0).unwrap_or_else(|| mods.id(oak));
                (or_oak(log, "wood"), or_oak(leaves, "leaves"))
            }),
            grass: mods.id("grass"),
            dirt: mods.id("dirt"),
            stone: mods.id("stone"),
            sand: mods.id("sand"),
            water: mods.id("water"),
            snow: mods.id("snow"),
            sea: mods.setting("sea_level", 64.0).clamp(20.0, 120.0) as i32,
            hills: mods.setting("hill_height", 22.0).clamp(0.0, 80.0),
            mountains: mods.setting("mountain_height", 150.0).clamp(0.0, 180.0),
            forest: mods.setting("forest_amount", 0.5).clamp(0.0, 1.0),
            trees: mods.setting("tree_density", 1.0).clamp(0.0, 2.0),
            caves: mods.setting("cave_size", 1.0).clamp(0.0, 2.5),
            rivers: Default::default(),
            rain: Default::default(),
            mods: Arc::new(mods.clone()),
        }
    }

    pub fn with_recipe(mut self, recipe: u32) -> Self {
        self.recipe = recipe;
        self
    }

    fn salt(&self, n: u64) -> u64 {
        self.seed.wrapping_add(n.wrapping_mul(0x2545_F491_4F6C_DD1D))
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
        if self.recipe != CLASSIC {
            return self.land_column(x, z);
        }
        let (fx, fz) = (x as f32, z as f32);
        // Bend the coordinates so coasts and borders wander.
        let wx = fx + fbm(self.salt(1), fx / 90.0, fz / 90.0, 3) * 38.0;
        let wz = fz + fbm(self.salt(2), fx / 90.0, fz / 90.0, 3) * 38.0;
        let sea = self.sea as f32;

        let land = fbm(self.salt(3), wx / 700.0, wz / 700.0, 4) + 0.18;
        let rolling = fbm(self.salt(4), wx / 150.0, wz / 150.0, 4);
        let hilly = smooth(-0.1, 0.45, fbm(self.salt(5), wx / 380.0, wz / 380.0, 2));
        let mut h = sea + 4.0 + rolling * 3.0 + hilly * (rolling + 0.35).max(0.0) * self.hills * 1.4;

        // Lakes: shallow bowls in the lowlands.
        let lake = smooth(0.34, 0.55, fbm(self.salt(6), wx / 110.0, wz / 110.0, 3));
        h -= lake * (1.0 - hilly) * 13.0;

        // Mountains: ridges, terraced ledges on gentle ones, sheer walls on sharp
        // ones, and flat plateaus that can hold ponds (and later villages).
        let range = smooth(0.12, 0.5, fbm(self.salt(7), wx / 520.0, wz / 520.0, 3));
        let mut water = self.sea - 1;
        if range > 0.0 {
            let ridge = 1.0 - fbm(self.salt(8), wx / 170.0, wz / 170.0, 4).abs() * 1.8;
            let sharp = ridge.max(0.0);
            let mut rise = range * range * (0.25 + sharp.powi(2)) * self.mountains * 0.85;
            let step = 17.0;
            let terraced = (rise / step).floor() * step + smooth(0.55, 0.92, (rise / step).fract()) * step;
            let ledges = smooth(-0.05, 0.3, noise2(self.salt(9), wx / 130.0, wz / 130.0));
            rise += (terraced - rise) * ledges;
            let tall = step * 2.0;
            let walled = (rise / tall).floor() * tall + smooth(0.8, 0.86, (rise / tall).fract()) * tall;
            let sheer = smooth(0.1, 0.45, noise2(self.salt(16), wx / 160.0, wz / 160.0)) * smooth(0.35, 0.8, sharp);
            rise += (walled - rise) * sheer;
            // Plateaus: the summit is sliced flat at one of a few heights.
            let cap = step * (3.0 + ((noise2(self.salt(17), wx / 700.0, wz / 700.0) + 1.0) * 1.5).floor());
            let plateau = smooth(0.1, 0.35, noise2(self.salt(14), wx / 240.0, wz / 240.0));
            let flat = plateau * smooth(cap - 6.0, cap, rise);
            rise += (rise.min(cap) - rise) * plateau;
            h += rise + fbm(self.salt(10), fx / 23.0, fz / 23.0, 3) * 5.0 * range * (1.0 - flat * 0.85);
            if flat > 0.9 {
                let pond = smooth(0.35, 0.5, noise2(self.salt(15), wx / 38.0, wz / 38.0));
                if pond > 0.0 {
                    water = h.round() as i32 - 2;
                    h -= pond * 5.0;
                }
            }
        }

        // Sink into the sea away from the continents.
        let shore = smooth(-0.22, 0.04, land);
        let floor = sea - 22.0 + rolling * 6.0;
        h = floor + (h - floor) * shore;
        let height = (h.round() as i32).clamp(4, 216);

        let biome = if height < self.sea {
            Biome::Ocean
        } else if range > 0.3 && height > self.sea + 22 {
            Biome::Mountains
        } else {
            // A crisp but wavy border: warped coordinates, hard threshold.
            let jag = noise2(self.salt(11), fx / 7.0, fz / 7.0) * 0.025;
            let wooded = fbm(self.salt(12), wx / 260.0, wz / 260.0, 3) + jag;
            if wooded > 0.35 - self.forest * 0.7 { Biome::Forest } else { Biome::Plains }
        };
        Column { height, biome, water: if height < self.sea { self.sea - 1 } else { water } }
    }

    /// Cave noise at one point: two tunnel fields and the cavern field.
    fn cave_noise(&self, x: i32, y: i32, z: i32) -> [f32; 3] {
        let (fx, fy, fz) = (x as f32, y as f32, z as f32);
        [
            noise3(self.salt(21), fx / 34.0, fy / 22.0, fz / 34.0),
            noise3(self.salt(22), fx / 34.0, fy / 22.0, fz / 34.0),
            noise3(self.salt(23), fx / 55.0, fy / 28.0, fz / 55.0),
        ]
    }

    /// Is this underground cell hollow, given the noise there?
    fn hollow(&self, x: i32, y: i32, z: i32, column: Column, noise: impl Fn() -> [f32; 3]) -> bool {
        if self.caves <= 0.0 || y < 3 || y > column.height {
            return false;
        }
        // Keep the sea and lake beds sealed.
        if column.height <= self.sea + 2 && y > column.height - 7 {
            return false;
        }
        // River beds and banks are sealed too.
        if self.recipe != CLASSIC && column.water >= self.sea && y > column.water - 8 {
            return false;
        }
        // Only a few places break through to the surface.
        if y > column.height - 6 && noise2(self.salt(20), x as f32 / 45.0, z as f32 / 45.0) < 0.35 {
            return false;
        }
        let [a, b, c] = noise();
        // Mountains are riddled with extra tunnels and have big rooms inside.
        let mountain = column.height > self.sea + 30;
        let tunnels = 0.009 * self.caves * if mountain { 2.2 } else { 1.0 };
        let room = mountain && y > self.sea + 6 && y < column.height - 10 && c > 0.45 / self.caves.sqrt();
        a * a + b * b < tunnels || room || (y < self.sea - 14 && c > 0.55 / self.caves.sqrt())
    }

    /// Cave noise on a coarse grid, blended in between: about 30x less work.
    fn cave_grid(&self, origin: IVec2, top: i32) -> Vec<[f32; 3]> {
        let mut grid = Vec::new();
        for gy in 0..=top / STEP + 1 {
            for gz in 0..=CHUNK / STEP {
                for gx in 0..=CHUNK / STEP {
                    grid.push(self.cave_noise(origin.x + gx * STEP, gy * STEP, origin.y + gz * STEP));
                }
            }
        }
        grid
    }

    /// The same blend for one cell, whichever chunk it is in.
    fn cave(&self, x: i32, y: i32, z: i32, column: Column) -> bool {
        self.hollow(x, y, z, column, || {
            let low = IVec3::new(x, y, z).map(|v| v.div_euclid(STEP) * STEP);
            let t = (IVec3::new(x, y, z) - low).as_vec3() / STEP as f32;
            blend(t, |d| self.cave_noise(low.x + d.x * STEP, low.y + d.y * STEP, low.z + d.z * STEP))
        })
    }

    /// How much a biome shifts the colour of grass from plains grass, in linear light.
    pub fn grass_tint(biome: Biome) -> [f32; 3] {
        let ratio: [f32; 3] = match biome {
            Biome::Forest => [0.69, 0.87, 0.92],
            Biome::Pines => [0.64, 0.79, 1.24],
            Biome::Savanna => [1.55, 0.97, 1.11],
            Biome::Jungle => [0.56, 0.88, 0.79],
            _ => [1.0; 3],
        };
        ratio.map(|c| c.powf(2.2))
    }

    /// Grass tint at the 3x3 nodes, 8 blocks apart, that cover one chunk. Each node blends the
    /// biomes around it, so the colour fades over biome edges; the same node gives the same
    /// value from every chunk that shares it.
    pub fn tint_nodes(&self, pos: IVec2) -> [[[f32; 3]; 3]; 3] {
        const REACH: i32 = 16;
        std::array::from_fn(|iz| {
            std::array::from_fn(|ix| {
                let (x, z) = (pos.x * CHUNK + ix as i32 * 8, pos.y * CHUNK + iz as i32 * 8);
                let mut sum = [0.0; 3];
                for (dx, dz) in [(0, 0), (-REACH, 0), (REACH, 0), (0, -REACH), (0, REACH)] {
                    let t = Self::grass_tint(self.column(x + dx, z + dz).biome);
                    (0..3).for_each(|k| sum[k] += t[k] / 5.0);
                }
                sum
            })
        })
    }

    /// Block ids of leaves, which the horizon looks past when it reads the ground.
    pub fn foliage_ids(&self) -> Vec<u8> {
        let mut ids: Vec<u8> = self.species_blocks.iter().map(|b| b.1).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Above this height a summit is snow all through, cliffs included.
    pub fn snow_cap(&self, x: i32, z: i32) -> Option<i32> {
        (self.recipe != CLASSIC).then(|| {
            let jag = noise2(self.salt(13), x as f32 / 9.0, z as f32 / 9.0);
            self.snow_line(x, z) + 55 + (jag * 10.0) as i32
        })
    }

    /// Whether a far mountain cell looks snowy.
    pub fn far_snowy(&self, x: i32, z: i32, top: i32, slope: f32) -> bool {
        if self.recipe == CLASSIC {
            return slope < 2.0 && top > self.sea + 87;
        }
        let line = self.snow_line(x, z);
        top > line && (slope < 3.5 || top > line + 40)
    }

    pub fn chunk(&self, pos: IVec2) -> Chunk {
        let mut chunk = Chunk::empty();
        let origin = pos * CHUNK;
        // Each column once, including a two-block rim for slopes.
        let columns: Vec<Column> = (-2..CHUNK + 2)
            .flat_map(|z| (-2..CHUNK + 2).map(move |x| (x, z)))
            .map(|(x, z)| self.column(origin.x + x, origin.y + z))
            .collect();
        let at = |x: i32, z: i32| columns[((z + 2) * (CHUNK + 4) + x + 2) as usize];
        let top = columns.iter().map(|c| c.height).max().unwrap_or(0);
        let grid = self.cave_grid(origin, top);
        let side = CHUNK / STEP + 1;
        for lz in 0..CHUNK {
            for lx in 0..CHUNK {
                let (x, z) = (origin.x + lx, origin.y + lz);
                let column = at(lx, lz);
                let h = column.height;
                // How much the ground drops next door: steep ground shows rock.
                let steep = [(2, 0), (-2, 0), (0, 2), (0, -2)]
                    .iter()
                    .map(|(dx, dz)| (h - at(lx + dx, lz + dz).height).abs())
                    .max()
                    .unwrap_or(0);
                let mountain = column.biome == Biome::Mountains;
                let patch = noise2(self.salt(13), x as f32 / 9.0, z as f32 / 9.0);
                // Sharp rock stays bare, flatter ledges grow grass, and the
                // highest gentle ground wears snow.
                let bare = mountain && (steep >= 6 || (steep >= 3 && patch > 0.0));
                let classic = self.recipe == CLASSIC;
                let (bare, snowy) = if classic {
                    (bare, mountain && h > self.sea + 86 + (patch * 6.0) as i32 && steep <= 7)
                } else {
                    let line = self.snow_line(x, z) + (patch * 8.0) as i32;
                    let rocky = steep >= 7 || (mountain && ((steep >= 4 && patch > 0.0) || (h > line - 28 && patch > 0.35)));
                    (rocky, h > line && (steep <= 9 || h > line + 40))
                };
                let cap = self.snow_cap(x, z).unwrap_or(HEIGHT);
                let desert = column.biome == Biome::Desert;
                let beach = h <= self.sea + 1 || (!classic && column.water >= self.sea && h <= column.water + 1);
                for y in 0..=h.max(column.water) {
                    let id = if y > h {
                        self.water
                    } else if self.hollow(x, y, z, column, || {
                        let low = IVec3::new(lx, y, lz) / STEP;
                        let t = (IVec3::new(lx, y, lz) - low * STEP).as_vec3() / STEP as f32;
                        blend(t, |d| grid[(((low.y + d.y) * side + low.z + d.z) * side + low.x + d.x) as usize])
                    }) {
                        0
                    } else if (snowy && y >= h - 1) || y > cap {
                        self.snow
                    } else if bare || y < h - 3 {
                        self.stone
                    } else if beach || desert {
                        self.sand
                    } else if y < h {
                        self.dirt
                    } else {
                        self.grass
                    };
                    chunk.set(lx, y, lz, id);
                }
            }
        }
        self.plant(pos, &mut chunk);
        self.mods.generate(self.seed, pos, &mut chunk);
        chunk
    }

    /// The tree rooted in one grid square of a size class, if any.
    fn tree_in(&self, class: usize, gx: i32, gz: i32) -> Option<(IVec3, Species)> {
        let (size, spacing, _) = SIZES[class];
        let salt = self.salt(40 + class as u64);
        let jitter = |n| (unit(salt, gx, n, gz) * spacing as f32 * 0.7) as i32;
        let (x, z) = (gx * spacing + jitter(1), gz * spacing + jitter(2));
        let column = self.column(x, z);
        let classic = self.recipe == CLASSIC;
        let chance = match (column.biome, size) {
            (Biome::Pines, Size::Small) => 0.7,
            (Biome::Pines, Size::House) => 0.8,
            (Biome::Forest, Size::Tower) if !classic => 0.2,
            (Biome::Plains, Size::Tower) if !classic => 0.006,
            // Savanna: a few lone trees. Jungle: dense, with many giants.
            (Biome::Savanna, Size::Small) => 0.07,
            (Biome::Savanna, Size::House) => 0.08,
            (Biome::Savanna, Size::Tower) => 0.004,
            (Biome::Jungle, Size::Small) => 0.75,
            (Biome::Jungle, Size::House) => 0.85,
            (Biome::Jungle, Size::Tower) => 0.6,
            (Biome::Mountains, Size::Small) if !classic => 0.35,
            (Biome::Mountains, Size::House) if !classic => 0.18,
            (Biome::Forest, Size::Small) => 0.55,
            (Biome::Forest, Size::House) => 0.62,
            (Biome::Forest, Size::Tower) => 0.55,
            (Biome::Plains, Size::Small) => 0.05,
            (Biome::Plains, Size::House) => 0.025,
            (Biome::Plains, Size::Tower) => 0.03,
            (Biome::Mountains, Size::Small) => 0.04,
            // Palms grow only beside water (see `near_water`).
            (Biome::Desert | Biome::Oasis, Size::Small) if !classic => 0.6,
            (Biome::Desert | Biome::Oasis, Size::House) if !classic => 0.45,
            _ => 0.0,
        };
        let treeline = if classic { 60 } else { 105 };
        let dry = column.height > self.sea + 1 && column.height < self.sea + treeline;
        let base = IVec3::new(x, column.height, z);
        // No trees hovering over a cave mouth.
        let dry = dry && column.water <= column.height;
        let roll = unit(salt, gx, 0, gz);
        let oasis = matches!(column.biome, Biome::Desert | Biome::Oasis);
        let willow_land = !classic && size == Size::House && matches!(column.biome, Biome::Plains | Biome::Forest);
        // Water is only looked for when the roll could use it: palms and willows hug the banks.
        let wet = (oasis && roll < chance * self.trees || willow_land && roll < 0.45 * self.trees) && self.near_water(x, z);
        let grows = if oasis { wet } else { roll < chance * self.trees || wet && willow_land };
        (dry && grows && !self.cave(x, column.height, z, column))
            .then(|| {
                let species = if classic {
                    Species::Oak
                } else if oasis {
                    Species::Palm
                } else if wet && willow_land {
                    Species::Willow
                } else if column.biome == Biome::Jungle {
                    Species::Jungle
                } else if column.biome == Biome::Savanna && size != Size::Tower {
                    Species::Acacia
                } else if size != Size::Tower && self.is_pine(column.biome, x, z) {
                    Species::Pine
                } else if size != Size::Tower && self.is_birch(column.biome, x, z) {
                    Species::Birch
                } else {
                    Species::Oak
                };
                (base, species)
            })
    }

    /// Whether open water lies within a few blocks.
    fn near_water(&self, x: i32, z: i32) -> bool {
        [(12, 0), (-12, 0), (0, 12), (0, -12), (8, 8), (-8, -8), (8, -8), (-8, 8)].into_iter().any(|(dx, dz)| {
            let c = self.column(x + dx, z + dz);
            c.water > c.height
        })
    }

    /// Birches grow in groves: a few among the oaks of the plains, many in the forest.
    fn is_birch(&self, biome: Biome, x: i32, z: i32) -> bool {
        let base = match biome {
            Biome::Plains => 0.05,
            Biome::Forest => 0.1,
            _ => return false,
        };
        let grove = smooth(-0.1, 0.35, fbm(self.salt(160), x as f32 / 90.0, z as f32 / 90.0, 2));
        unit(self.salt(161), x, 0, z) < base + grove * if biome == Biome::Forest { 0.6 } else { 0.4 }
    }

    /// Pines take over gradually as the climate cools.
    fn is_pine(&self, biome: Biome, x: i32, z: i32) -> bool {
        let temp = self.climate(x as f32, z as f32).0;
        let share = smooth(0.04, -0.09, temp);
        // High slopes are cold, but not in the hot south.
        (biome == Biome::Mountains && temp < 0.2) || unit(self.salt(121), x, 0, z) < share
    }

    /// The trees of one size class rooted in `min..max` (blocks, x and z), each as a few
    /// boxes that follow the real tree's size and shape closely enough to read from afar.
    /// Costs a column lookup per tree, not a chunk.
    pub fn far_trees(&self, class: usize, min: IVec2, max: IVec2) -> Vec<TreeBox> {
        let (_, spacing, reach) = SIZES[class];
        let first = (min - reach - spacing).map(|v| v.div_euclid(spacing));
        let last = (max + reach).map(|v| v.div_euclid(spacing));
        let mut boxes = Vec::new();
        for gz in first.y..=last.y {
            for gx in first.x..=last.x {
                let Some((base, species)) = self.tree_in(class, gx, gz) else { continue };
                let pine = species == Species::Pine;
                if base.x < min.x || base.x >= max.x || base.z < min.y || base.z >= max.y {
                    continue;
                }
                let random = hash(self.salt(60), base.x, class as i32, base.z);
                let r = |n| unit(random, n, 0, 0);
                let foot = Vec3::new(base.x as f32 + 0.5, base.y as f32 + 1.0, base.z as f32 + 0.5);
                let mut put = |center: Vec3, half: f32, low: f32, high: f32, leaves: bool| {
                    boxes.push(TreeBox {
                        min: Vec3::new(center.x - half, foot.y + low, center.z - half),
                        max: Vec3::new(center.x + half, foot.y + high, center.z + half),
                        leaves,
                        species,
                    });
                };
                if species == Species::Acacia {
                    let (height, wide) = acacia_size(class, random);
                    put(foot, 0.5, 0.0, height, false);
                    put(foot + Vec3::Y * 0.0, wide, height - 0.5, height + 1.5, true);
                    continue;
                }
                if species == Species::Palm {
                    let (height, wide) = palm_size(class, random);
                    put(foot, 0.5, 0.0, height, false);
                    put(foot, wide * 0.9, height - 0.8, height + 1.2, true);
                    continue;
                }
                if species == Species::Willow {
                    let (height, wide) = willow_size(random);
                    put(foot, 0.8, 0.0, height, false);
                    put(foot, wide, height - 1.5, height + 1.8, true);
                    put(foot, wide * 0.95, height - 4.5, height - 1.5, true);
                    continue;
                }
                if species == Species::Birch {
                    let (height, wide) = birch_size(class, random);
                    put(foot, 0.5, 0.0, height * 0.8, false);
                    put(foot, wide * 0.85, height * 0.5, height + 1.5, true);
                    continue;
                }
                if pine {
                    let (height, wide) = pine_size(class, random);
                    put(foot, if class == SMALL { 0.5 } else { 1.0 }, 0.0, height * 0.3, false);
                    for (low, high, share) in [(0.22, 0.52, 1.0), (0.52, 0.8, 0.65), (0.8, 1.08, 0.3)] {
                        put(foot, wide * share * 0.85, height * low, height * high, true);
                    }
                    continue;
                }
                match class {
                    SMALL if self.recipe != CLASSIC => {
                        let height = 4.0 + r(2) * 3.0;
                        put(foot, 0.5, 0.0, height, false);
                        tiers(&mut put, foot, 2.4 + r(5) * 0.6, height - 1.5, height + 3.0);
                    }
                    SMALL => {
                        let height = 4.5 + r(2) * 3.0;
                        let angle = r(1) * std::f32::consts::TAU;
                        let top = foot + Vec3::new(angle.cos(), 0.0, angle.sin()) * (1.5 + r(3) * 1.5);
                        put(foot, 0.8, 0.0, height * 0.9, false);
                        tiers(&mut put, top, 2.6 + r(5), height - 0.6, height + 1.6);
                    }
                    HOUSE => {
                        let height = 9.0 + r(1) * 7.0;
                        put(foot, 1.7, 0.0, height * 0.6, false);
                        tiers(&mut put, foot, 8.0, height * 0.62, height * 0.95);
                        tiers(&mut put, foot, 4.2, height * 0.9, height * 1.1 + 2.4);
                    }
                    _ => {
                        let height = 38.0 + r(1) * 28.0;
                        let girth = 3.0 + r(2) * 1.3;
                        let lean = Vec3::new(r(3) * 8.0 - 4.0, 0.0, r(4) * 8.0 - 4.0);
                        put(foot, girth + 5.0, -3.0, 10.0, false);
                        put(foot + lean * 0.5, girth * 0.85, 10.0, height * 0.95, false);
                        tiers(&mut put, foot + lean * 0.5, 19.0, height * 0.55, height * 0.78 + 6.0);
                        tiers(&mut put, foot + lean * 0.8, 14.0, height * 0.78, height + 6.5);
                    }
                }
            }
        }
        boxes
    }

    fn plant(&self, pos: IVec2, chunk: &mut Chunk) {
        let origin = pos * CHUNK;
        for (class, &(size, spacing, reach)) in SIZES.iter().enumerate() {
            let first = (origin - reach - spacing).map(|v| v.div_euclid(spacing));
            let last = (origin + CHUNK + reach).map(|v| v.div_euclid(spacing));
            for gz in first.y..=last.y {
                for gx in first.x..=last.x {
                    let Some((base, species)) = self.tree_in(class, gx, gz) else { continue };
                    let pine = species == Species::Pine;
                    let (wood, leaves) = self.species_blocks[species as usize];
                    let mut brush = Brush { chunk, origin, wood, leaves };
                    let random = hash(self.salt(60), base.x, class as i32, base.z);
                    match size {
                        _ if pine => brush.pine(base, class, random),
                        _ if species == Species::Acacia => brush.acacia(base, class, random),
                        _ if species == Species::Birch => brush.birch(base, class, random),
                        _ if species == Species::Palm => brush.palm(base, class, random),
                        _ if species == Species::Willow => brush.willow(base, random),
                        Size::Small if self.recipe != CLASSIC => brush.oak(base, random),
                        Size::Small => brush.small(base, random),
                        Size::House => brush.spreading(base, random),
                        Size::Tower => brush.tower(base, random),
                    }
                }
            }
        }
    }

    /// A dry, open place to start that differs from seed to seed.
    pub fn spawn(&self) -> IVec3 {
        let start = IVec2::new(
            (hash(self.seed, 1, 2, 3) % 4000) as i32 - 2000,
            (hash(self.seed, 4, 5, 6) % 4000) as i32 - 2000,
        );
        let mut fallback = None;
        // Continents are big, so the new land looks farther for dry ground than the classic one.
        let reach = if self.recipe == CLASSIC { 24.0 } else { 48.0 };
        for i in 0..4000 {
            // Walk outward in a golden-angle spiral.
            let (radius, angle) = ((i as f32).sqrt() * reach, i as f32 * 2.399_963);
            let x = start.x + (angle.cos() * radius) as i32;
            let z = start.y + (angle.sin() * radius) as i32;
            let column = self.column(x, z);
            let spot = IVec3::new(x, column.height + 1, z);
            if column.biome == Biome::Plains && column.height > self.sea + 2 {
                return spot;
            }
            if column.height > self.sea && fallback.is_none() {
                fallback = Some(spot);
            }
        }
        fallback.unwrap_or(IVec3::new(start.x, self.sea + 1, start.y))
    }
}

/// Height and umbrella radius of an acacia.
fn acacia_size(class: usize, random: u64) -> (f32, f32) {
    let (a, b) = (unit(random, 91, 0, 0), unit(random, 92, 0, 0));
    if class == SMALL { (5.0 + a * 2.5, 3.4 + b) } else { (9.0 + a * 4.0, 5.5 + b * 1.5) }
}

/// Height and crown radius of a birch.
fn birch_size(class: usize, random: u64) -> (f32, f32) {
    let (a, b) = (unit(random, 93, 0, 0), unit(random, 94, 0, 0));
    if class == SMALL { (7.0 + a * 3.0, 1.9 + b * 0.5) } else { (11.0 + a * 5.0, 2.6 + b * 0.8) }
}

/// Height and frond length of a palm.
fn palm_size(class: usize, random: u64) -> (f32, f32) {
    let (a, b) = (unit(random, 95, 0, 0), unit(random, 96, 0, 0));
    if class == SMALL { (6.0 + a * 3.0, 3.6 + b * 0.8) } else { (10.0 + a * 4.0, 4.8 + b * 1.0) }
}

/// Height and crown radius of a willow (house size only).
fn willow_size(random: u64) -> (f32, f32) {
    (6.0 + unit(random, 97, 0, 0) * 3.0, 4.2 + unit(random, 98, 0, 0) * 1.0)
}

/// Height and widest radius of a conifer.
fn pine_size(class: usize, random: u64) -> (f32, f32) {
    let r = unit(random, 90, 0, 0);
    if class == SMALL { (7.0 + r * 5.0, 3.3) } else { (17.0 + r * 12.0, 4.9) }
}

/// Draws tree parts, keeping only the cells inside the chunk being built.
struct Brush<'a> {
    chunk: &'a mut Chunk,
    origin: IVec2,
    wood: u8,
    leaves: u8,
}

impl Brush<'_> {
    /// Fills an ellipsoid. Wood replaces leaves; nothing replaces the ground.
    fn blob(&mut self, center: Vec3, radius: Vec3, id: u8, ragged: u64) {
        let lo = (center - radius).floor().as_ivec3();
        let hi = (center + radius).ceil().as_ivec3();
        let x0 = lo.x.max(self.origin.x);
        let x1 = hi.x.min(self.origin.x + CHUNK - 1);
        let z0 = lo.z.max(self.origin.y);
        let z1 = hi.z.min(self.origin.y + CHUNK - 1);
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in lo.y.max(1)..=hi.y.min(HEIGHT - 1) {
                    let d = ((IVec3::new(x, y, z).as_vec3() + 0.5 - center) / radius).length_squared();
                    let edge = if ragged != 0 { 0.75 + unit(ragged, x, y, z) * 0.5 } else { 1.0 };
                    if d > edge {
                        continue;
                    }
                    let (lx, lz) = (x - self.origin.x, z - self.origin.y);
                    let there = self.chunk.get(lx, y, lz);
                    if there == 0 || (id == self.wood && there == self.leaves) {
                        self.chunk.set(lx, y, lz, id);
                    }
                }
            }
        }
    }

    /// A tapering, curved wooden limb.
    fn limb(&mut self, from: Vec3, bend: Vec3, to: Vec3, thick: f32, thin: f32) {
        let steps = ((from.distance(bend) + bend.distance(to)) * 1.4).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let point = from.lerp(bend, t).lerp(bend.lerp(to, t), t);
            let r = (thick + (thin - thick) * t).max(0.6);
            self.blob(point, Vec3::splat(r), self.wood, 0);
        }
    }

    /// A flat-bottomed cloud of leaves.
    fn crown(&mut self, center: Vec3, wide: f32, tall: f32, random: u64) {
        self.blob(center, Vec3::new(wide, tall, wide), self.leaves, random | 1);
        self.blob(center + Vec3::Y * tall * 0.55, Vec3::new(wide * 0.65, tall * 0.8, wide * 0.65), self.leaves, random | 1);
    }

    /// A tall, narrow conifer: rings of needles, wide and narrow in turn.
    fn pine(&mut self, base: IVec3, class: usize, random: u64) {
        let (height, wide) = pine_size(class, random);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let thick = if class == SMALL { 0.6 } else { 1.1 };
        self.limb(foot - Vec3::Y, foot + Vec3::Y * height * 0.4, foot + Vec3::Y * height * 0.8, thick, 0.6);
        let (low, high) = ((height * 0.2) as i32, height as i32);
        // Tiers of three layers: wide at the bottom where the branches droop, narrowing up.
        for y in low..=high {
            let step = (y - low) % 3;
            let t = (y - low - step) as f32 / (high - low).max(1) as f32;
            let radius = (wide * (1.0 - t)).max(1.3) * [1.0, 0.66, 0.34][step as usize];
            let ragged = if step == 0 { random | 1 } else { 0 };
            self.blob(foot + Vec3::Y * (y as f32 + 0.5), Vec3::new(radius.max(0.6), 0.5, radius.max(0.6)), self.leaves, ragged);
        }
        self.blob(foot + Vec3::Y * (high as f32 + 1.5), Vec3::new(0.5, 1.0, 0.5), self.leaves, 0);
    }

    /// A palm: a slim curved trunk topped by a ring of long drooping fronds.
    fn palm(&mut self, base: IVec3, class: usize, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let (height, length) = palm_size(class, random);
        let angle = r(1) * std::f32::consts::TAU;
        let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
        let top = foot + dir * (1.0 + r(3) * 2.0) + Vec3::Y * height;
        self.limb(foot - Vec3::Y, foot + dir * 0.2 + Vec3::Y * height * 0.6, top, 0.6, 0.6);
        self.blob(top + Vec3::Y * 0.5, Vec3::new(1.1, 0.8, 1.1), self.leaves, 0);
        let fronds = 9;
        for i in 0..fronds {
            let a = i as f32 / fronds as f32 * std::f32::consts::TAU + r(10) * 0.4;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let reach = length * (0.8 + r(20 + i) * 0.3);
            let mut t = 1.0;
            while t <= reach {
                let at = top + out * t + Vec3::Y * (1.3 - 0.16 * t * t / (length / 4.5).max(1.0));
                self.blob(at, Vec3::new(0.75, 0.45, 0.75), self.leaves, 0);
                t += 0.9;
            }
        }
    }

    /// A willow: a short thick leaning trunk under a wide low dome, with curtains of leaves
    /// hanging from its rim.
    fn willow(&mut self, base: IVec3, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let (height, wide) = willow_size(random);
        let angle = r(1) * std::f32::consts::TAU;
        let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
        let top = foot + dir * (1.0 + r(3) * 1.5) + Vec3::Y * height;
        self.limb(foot - Vec3::Y, foot + dir * 0.4 + Vec3::Y * height * 0.5, top, 1.2, 0.9);
        let fork = foot.lerp(top, 0.6);
        let out = -dir * (2.0 + r(6) * 1.5);
        self.limb(fork, fork + out * 0.5, fork + out + Vec3::Y * 2.0, 0.7, 0.6);
        self.blob(top + Vec3::Y * 0.6, Vec3::new(wide, 1.7, wide), self.leaves, random | 1);
        let strands = 16;
        for i in 0..strands {
            let a = i as f32 / strands as f32 * std::f32::consts::TAU + r(10) * 0.4;
            let rim = top + Vec3::new(a.cos(), 0.0, a.sin()) * (wide - 0.6 - r(30 + i) * 1.2);
            let drop = 2 + (r(50 + i) * 3.0) as i32;
            for k in 1..=drop {
                self.blob(rim - Vec3::Y * k as f32 + Vec3::Y * 0.4, Vec3::splat(0.8), self.leaves, 0);
            }
        }
    }

    /// A birch: a slim, straight, slightly leaning trunk under a light, narrow oval crown with a
    /// few tufts on thin side branches.
    fn birch(&mut self, base: IVec3, class: usize, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let (height, wide) = birch_size(class, random);
        let angle = r(1) * std::f32::consts::TAU;
        let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
        let top = foot + dir * (0.6 + r(3) * 1.2) + Vec3::Y * height;
        self.limb(foot - Vec3::Y, foot + dir * 0.2 + Vec3::Y * height * 0.55, top, 0.6, 0.6);
        let centre = foot.lerp(top, 0.8);
        self.blob(centre, Vec3::new(wide, height * 0.26, wide), self.leaves, random | 1);
        self.blob(top + Vec3::Y * 0.9, Vec3::new(wide * 0.55, 1.5, wide * 0.55), self.leaves, random | 1);
        let tufts = if class == SMALL { 2 } else { 3 };
        for i in 0..tufts {
            let a = angle + 1.2 + i as f32 * 2.2 + r(10 + i) * 0.6;
            let out = Vec3::new(a.cos(), 0.0, a.sin()) * (1.5 + wide * 0.5);
            let from = foot.lerp(top, 0.5 + r(20 + i) * 0.2);
            let tip = from + out + Vec3::Y * 1.2;
            self.limb(from, from + out * 0.5, tip, 0.6, 0.6);
            self.blob(tip + Vec3::Y * 0.3, Vec3::new(1.7, 1.3, 1.7), self.leaves, random.wrapping_add(i as u64) | 1);
        }
    }

    /// A savanna tree: a slim leaning trunk under a wide, thin, flat umbrella of leaves.
    fn acacia(&mut self, base: IVec3, class: usize, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let (height, wide) = acacia_size(class, random);
        let angle = r(1) * std::f32::consts::TAU;
        let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
        let top = foot + dir * (1.0 + r(3) * 2.0) + Vec3::Y * height;
        let thick = if class == SMALL { 0.6 } else { 1.0 };
        self.limb(foot - Vec3::Y, foot + dir * 0.3 + Vec3::Y * height * 0.6, top, thick, thick * 0.7);
        self.blob(top + Vec3::Y * 0.4, Vec3::new(wide, 0.9, wide), self.leaves, random | 1);
        self.blob(top + Vec3::Y * 1.3, Vec3::new(wide * 0.6, 0.7, wide * 0.6), self.leaves, random | 1);
        if class != SMALL {
            // A second, lower arm with its own umbrella.
            let fork = foot + dir * 0.6 + Vec3::Y * height * 0.65;
            let out = -dir * (3.0 + r(6) * 2.0);
            let tip = fork + out + Vec3::Y * 3.0;
            self.limb(fork, fork + out * 0.5, tip, 0.7, 0.6);
            self.blob(tip + Vec3::Y * 0.4, Vec3::new(wide * 0.7, 0.8, wide * 0.7), self.leaves, random.wrapping_add(1) | 1);
        }
    }

    /// A young broadleaf: a straight trunk under a round head.
    fn oak(&mut self, base: IVec3, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let height = 4.0 + r(2) * 3.0;
        let top = foot + Vec3::Y * height;
        self.limb(foot - Vec3::Y, foot + Vec3::Y * height * 0.5, top, 0.6, 0.6);
        let wide = 2.4 + r(5) * 0.6;
        self.blob(top + Vec3::Y * 0.5, Vec3::new(wide, wide * 0.9, wide), self.leaves, random | 1);
        let angle = r(1) * std::f32::consts::TAU;
        let side = top + Vec3::new(angle.cos(), -0.4, angle.sin()) * 1.8;
        self.blob(side, Vec3::splat(1.6), self.leaves, random | 1);
    }

    /// A young windswept tree: an S-bent trunk with two flat tufts.
    fn small(&mut self, base: IVec3, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        let angle = r(1) * std::f32::consts::TAU;
        let lean = Vec3::new(angle.cos(), 0.0, angle.sin());
        let height = 4.5 + r(2) * 3.0;
        let top = foot + lean * (1.5 + r(3) * 1.5) + Vec3::Y * height;
        self.limb(foot, foot - lean * 1.8 + Vec3::Y * height * 0.55, top, 0.7, 0.6);
        let fork = foot - lean * 0.6 + Vec3::Y * height * 0.5;
        let side = fork - lean * (2.0 + r(4)) + Vec3::Y * 1.0;
        self.limb(fork, fork - lean, side, 0.6, 0.6);
        self.crown(top + Vec3::Y * 0.5, 2.6 + r(5), 1.1, random);
        self.crown(side + Vec3::Y * 0.3, 1.7 + r(6) * 0.6, 0.9, random.wrapping_add(1));
    }

    /// House-sized: a leaning trunk that splits into limbs under wide pads.
    fn spreading(&mut self, base: IVec3, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let height = 9.0 + r(1) * 7.0;
        let fork = foot + Vec3::new(r(2) * 4.0 - 2.0, height * 0.6, r(3) * 4.0 - 2.0);
        self.limb(foot, foot + Vec3::Y * height * 0.4, fork, 1.7, 1.1);
        let limbs = 3 + (random % 2) as i32;
        let turn = r(4) * std::f32::consts::TAU;
        for i in 0..limbs {
            let angle = turn + i as f32 / limbs as f32 * std::f32::consts::TAU;
            let out = Vec3::new(angle.cos(), 0.0, angle.sin()) * (3.5 + r(10 + i) * 2.5);
            let tip = fork + out + Vec3::Y * (height * 0.25 + r(20 + i) * 3.0);
            self.limb(fork, fork + out * 0.8, tip, 0.9, 0.6);
            self.crown(tip, 3.4 + r(30 + i) * 1.2, 2.0, random.wrapping_add(i as u64));
        }
        self.crown(fork + Vec3::Y * height * 0.5, 4.2, 2.4, random);
    }

    /// Tower-sized: buttress roots, a huge twisting trunk and layered canopies.
    fn tower(&mut self, base: IVec3, random: u64) {
        let r = |n| unit(random, n, 0, 0);
        let foot = base.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let height = 38.0 + r(1) * 28.0;
        let girth = 3.0 + r(2) * 1.3;
        let lean = Vec3::new(r(3) * 8.0 - 4.0, 0.0, r(4) * 8.0 - 4.0);
        let bend = foot - lean * 0.6 + Vec3::Y * height * 0.5;
        let top = foot + lean + Vec3::Y * height;
        self.limb(foot - Vec3::Y * 3.0, bend, top, girth, 1.2);
        let turn = r(5) * std::f32::consts::TAU;
        for i in 0..6 {
            let angle = turn + i as f32 * std::f32::consts::TAU / 6.0 + r(40 + i);
            let out = Vec3::new(angle.cos(), 0.0, angle.sin()) * (girth + 4.0 + r(50 + i) * 3.0);
            self.limb(foot + Vec3::Y * (6.0 + r(60 + i) * 4.0), foot + out * 0.5, foot + out - Vec3::Y * 4.0, 1.6, 0.8);
        }
        for i in 0..7 {
            let angle = turn + i as f32 * 2.4;
            let t = 0.52 + i as f32 * 0.065;
            let on_trunk = (foot).lerp(bend, t).lerp(bend.lerp(top, t), t);
            let out = Vec3::new(angle.cos(), 0.0, angle.sin()) * (13.0 - i as f32 * 0.9);
            let tip = on_trunk + out + Vec3::Y * (3.0 + r(70 + i) * 3.0);
            self.limb(on_trunk, on_trunk + out * 0.7, tip, 1.5, 0.7);
            self.crown(tip, 6.0 + r(80 + i) * 1.5, 3.0, random.wrapping_add(i as u64));
        }
        self.crown(top + Vec3::Y * 2.0, 9.0, 4.5, random);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generator(seed: u64) -> Generator {
        Generator::new(seed, &crate::mods::base_mod().unwrap())
    }

    #[test]
    fn same_seed_same_world_and_seeds_differ() {
        let at = IVec2::new(3, -7);
        assert!(generator(1).chunk(at) == generator(1).chunk(at));
        assert!(generator(1).chunk(at) != generator(2).chunk(at));
        assert_ne!(generator(1).spawn(), generator(2).spawn());
    }

    #[test]
    fn every_biome_cliffs_and_lakes_appear() {
        let g = generator(7);
        let mut seen = Vec::new();
        let (mut highest, mut cliff) = (0, 0);
        for x in (-4000..4000).step_by(16) {
            for z in (-4000..4000).step_by(16) {
                let c = g.column(x, z);
                highest = highest.max(c.height);
                cliff = cliff.max((c.height - g.column(x + 2, z).height).abs());
                if !seen.contains(&c.biome) {
                    seen.push(c.biome);
                }
            }
        }
        assert_eq!(seen.len(), 4, "{seen:?}");
        assert!(highest > 150, "{highest}");
        assert!(cliff >= 8, "{cliff}");
    }

    #[test]
    fn mountains_have_grass_snow_ponds_and_caves() {
        let g = generator(7);
        let (mut grass, mut snow, mut stone, mut pond, mut hollow) = (0, 0, 0, 0, 0);
        for cx in (-250..250).step_by(5) {
            for cz in (-250..250).step_by(5) {
                let pos = IVec2::new(cx, cz);
                if g.column(cx * CHUNK + 8, cz * CHUNK + 8).biome != Biome::Mountains {
                    continue;
                }
                let chunk = g.chunk(pos);
                for x in 0..CHUNK {
                    for z in 0..CHUNK {
                        let c = g.column(pos.x * CHUNK + x, pos.y * CHUNK + z);
                        if c.biome != Biome::Mountains {
                            continue;
                        }
                        let id = chunk.get(x, c.height, z);
                        grass += (id == g.grass) as i32;
                        snow += (id == g.snow) as i32;
                        stone += (id == g.stone) as i32;
                        pond += (c.water > g.sea && c.water > c.height) as i32;
                        hollow += ((g.sea + 6..c.height - 10).filter(|&y| chunk.get(x, y, z) == 0).count() > 0) as i32;
                    }
                }
            }
        }
        eprintln!("grass {grass} snow {snow} stone {stone} pond {pond} hollow {hollow}");
        assert!(grass > 0 && snow > 0 && stone > 0 && pond > 0 && hollow > 0);
    }

    #[test]
    fn caves_exist_and_spawn_is_dry() {
        for seed in [1, 2, 3, 99] {
            let g = generator(seed);
            let s = g.spawn();
            assert!(s.y > g.sea, "{s}");
        }
        let g = generator(5);
        let s = g.spawn();
        let mut hollow = 0;
        for cx in -3..3 {
            let chunk = g.chunk(IVec2::new(s.x / CHUNK + cx, s.z / CHUNK));
            for x in 0..CHUNK {
                for z in 0..CHUNK {
                    hollow += (3..50).filter(|&y| chunk.get(x, y, z) == 0).count();
                }
            }
        }
        assert!(hollow > 100, "{hollow}");
    }

    #[test]
    fn coasts_have_beaches_and_most_are_not_cliffs() {
        let g = generator(7).with_recipe(LATEST);
        let sea = g.sea;
        let (mut widths, mut cliffs) = (Vec::new(), 0);
        for z in (-3000..3000).step_by(240) {
            let mut prev = g.column(-3000, z).height - sea;
            for x in -2999..3000 {
                let h = g.column(x, z).height - sea;
                if prev < 0 && h >= 0 {
                    let mut w = 0;
                    while g.column(x + w, z).height - sea <= 1 && w < 200 {
                        w += 1;
                    }
                    let up = (0..5).map(|k| g.column(x + k, z).height - sea).max().unwrap_or(0);
                    cliffs += (up > 4) as usize;
                    widths.push(w);
                }
                prev = h;
            }
        }
        widths.sort();
        let median = widths[widths.len() / 2];
        // Before the shoreline shaping the median was 3 and 3 in 10 coasts were cliffs.
        assert!(median >= 6, "median beach {median} over {} coasts", widths.len());
        assert!(cliffs * 6 < widths.len(), "{cliffs} cliffs in {} coasts", widths.len());
    }

    #[test]
    fn a_desert_oasis_has_a_pond_a_grass_ring_and_palms() {
        let g = generator(7).with_recipe(LATEST);
        let (mut cx, mut cz) = (0, 0);
        'scan: for z in (2000..14000).step_by(40) {
            for x in (-12000..12000).step_by(40) {
                let c = g.column(x, z);
                if c.biome == Biome::Oasis && c.water > c.height {
                    (cx, cz) = (x, z);
                    break 'scan;
                }
            }
        }
        assert!(cx != 0 || cz != 0, "no oasis found");
        let (mut ponds, mut ring) = (0, 0);
        for x in cx - 60..cx + 60 {
            for z in cz - 60..cz + 60 {
                let c = g.column(x, z);
                ponds += (c.biome == Biome::Oasis && c.water > c.height) as i32;
                ring += (c.biome == Biome::Oasis) as i32;
            }
        }
        assert!(ponds > 20 && ring > ponds * 2, "{ponds} {ring}");
        let mut palms = 0;
        for class in [SMALL, HOUSE] {
            let spacing = SIZES[class].1;
            for gz in ((cz - 80) / spacing)..((cz + 80) / spacing) {
                for gx in ((cx - 80) / spacing)..((cx + 80) / spacing) {
                    palms += matches!(g.tree_in(class, gx, gz), Some((_, Species::Palm))) as i32;
                }
            }
        }
        assert!(palms >= 2, "{palms}");
    }

    #[test]
    fn latest_land_has_every_biome_tall_peaks_and_rivers() {
        let g = generator(7).with_recipe(LATEST);
        let mut count = std::collections::HashMap::new();
        let mut highest = 0;
        for x in (-12000..12000).step_by(48) {
            for z in (-12000..12000).step_by(48) {
                let c = g.column(x, z);
                highest = highest.max(c.height);
                *count.entry(format!("{:?}", c.biome)).or_insert(0) += 1;
            }
        }
        eprintln!("{count:?} highest {highest}");
        // Oases are rare and only in deep desert; they have their own test.
        count.remove("Oasis");
        assert_eq!(count.len(), 9, "{count:?}");
        assert!(highest > 230 && highest < HEIGHT - 20, "{highest}");
        for seed in [1, 2, 3, 99] {
            let g = generator(seed).with_recipe(LATEST);
            let s = g.spawn();
            assert!(s.y > g.sea, "{s}");
        }
    }

    #[test]
    fn world_map_has_continents_and_plenty_of_ocean() {
        let g = Generator::new(7, &crate::mods::base_mod().unwrap()).with_recipe(LATEST);
        let (mut land, mut total) = (0, 0);
        for i in -40..40 {
            for j in -40..40 {
                total += 1;
                land += (g.ground((i * 250) as f32, (j * 250) as f32) > g.sea as f32) as i32;
            }
        }
        let share = land as f32 / total as f32;
        assert!((0.25..0.6).contains(&share), "land share {share}");
    }

    #[test]
    fn land_east_of_a_range_is_in_its_rain_shadow() {
        let g = generator(7).with_recipe(LATEST);
        // The strongest spot of a range near the one at 1500 -12300.
        let (mut best, mut at) = (0.0, (0.0, 0.0));
        for x in (-1500..4500).step_by(50) {
            for z in (-14500..-10500).step_by(50) {
                let r = g.orogen(x as f32, z as f32) * smooth(0.0, 0.3, g.continent(x as f32, z as f32));
                if r > best {
                    (best, at) = (r, (x as f32, z as f32));
                }
            }
        }
        assert!(best > 0.6, "no range found: {best}");
        let (x, z) = at;
        let (west_shadow, west_lift) = g.rain(x - 700.0, z);
        let (east_shadow, east_lift) = g.rain(x + 700.0, z);
        assert!(east_shadow > west_shadow + 0.2, "shadow west {west_shadow} east {east_shadow}");
        assert!(west_lift > east_lift, "lift west {west_lift} east {east_lift}");
    }

    #[test]
    fn north_is_cold_and_south_is_hot() {
        let g = Generator::new(7, &crate::mods::base_mod().unwrap()).with_recipe(LATEST);
        let mean = |z: i32| (-20..20).map(|i| g.climate(i as f32 * 400.0, z as f32).0).sum::<f32>() / 40.0;
        assert!(mean(-9000) < mean(0) - 0.2 && mean(0) < mean(9000) - 0.2);
    }

    #[test]
    fn the_hot_south_has_savanna_and_jungle() {
        let g = Generator::new(7, &crate::mods::base_mod().unwrap()).with_recipe(LATEST);
        let seen = |want: Biome| {
            (0..60).any(|i| (0..60).any(|j| g.land_column(-6000 + i * 200, j * 200).biome == want))
        };
        assert!(seen(Biome::Savanna) && seen(Biome::Jungle));
        assert!(Generator::grass_tint(Biome::Savanna)[0] > 1.0 && Generator::grass_tint(Biome::Jungle)[0] < 1.0);
    }

    #[test]
    fn grass_tint_is_shared_between_chunks_and_plains_is_plain() {
        let g = Generator::new(7, &crate::mods::base_mod().unwrap()).with_recipe(LATEST);
        let (left, right) = (g.tint_nodes(IVec2::new(3, -2)), g.tint_nodes(IVec2::new(4, -2)));
        for row in 0..3 {
            assert_eq!(left[row][2], right[row][0]);
        }
        assert_eq!(Generator::grass_tint(Biome::Plains), [1.0; 3]);
        assert!(Generator::grass_tint(Biome::Pines)[0] < 1.0 && Generator::grass_tint(Biome::Pines)[2] > 1.0);
    }

    #[test]
    fn latest_chunks_have_sand_pines_and_snow() {
        let g = generator(7).with_recipe(LATEST);
        let find = |want: Biome| {
            (0..250000)
                .map(|i| IVec2::new((i % 500 - 250) * 2, (i / 500 - 250) * 2))
                .find(|p| g.column(p.x * CHUNK + 8, p.y * CHUNK + 8).biome == want)
                .unwrap()
        };
        let has = |pos: IVec2, id: u8| {
            let chunk = g.chunk(pos);
            (0..HEIGHT).any(|y| (0..CHUNK * CHUNK).any(|i| chunk.get(i % CHUNK, y, i / CHUNK) == id))
        };
        assert!(has(find(Biome::Desert), g.sand));
        let cold = find(Biome::Pines);
        let spruce = g.species_blocks[Species::Pine as usize].1;
        assert!((-4..=4).any(|d| has(cold + IVec2::new(d, 0), spruce) || has(cold + IVec2::new(0, d), spruce)));
        let peak = (0..250000)
            .map(|i| IVec2::new((i % 500 - 250) * 4, (i / 500 - 250) * 4))
            .find(|p| g.column(p.x * CHUNK + 8, p.y * CHUNK + 8).height > g.sea + 190)
            .unwrap();
        assert!(has(peak, g.snow));
    }

    #[test]
    fn rivers_run_downhill_to_the_sea() {
        let g = generator(7).with_recipe(LATEST);
        let (mut rivers, mut falls, mut to_sea, mut high) = (0, 0, 0, 0);
        for x in -20..20 {
            for z in -20..20 {
                let levels = g.river_levels(IVec2::new(x, z));
                if levels.len() < 2 {
                    continue;
                }
                rivers += 1;
                assert!(levels.windows(2).all(|w| w[1] <= w[0]), "{levels:?}");
                falls += levels.windows(2).any(|w| w[0] - w[1] >= 5) as i32;
                to_sea += (levels[levels.len() - 1] == g.sea - 1) as i32;
                high += (levels[0] > g.sea + 60) as i32;
            }
        }
        eprintln!("rivers {rivers} falls {falls} to sea {to_sea} from high {high}");
        assert!(rivers > 10 && falls > 0 && to_sea * 2 > rivers && high > 0);
        // Water is found above sea level, and chunk order does not change the land.
        let other = generator(7).with_recipe(LATEST);
        let wet = (0..400)
            .flat_map(|i| (0..400).map(move |j| (i * 7 - 1400, j * 7 - 1400)))
            .find(|&(x, z)| {
                let c = g.column(x, z);
                c.water > g.sea + 10 && c.water > c.height
            })
            .expect("a river in the high land");
        let pos = IVec2::new(wet.0.div_euclid(CHUNK), wet.1.div_euclid(CHUNK));
        let _ = other.chunk(pos + IVec2::new(40, -40));
        assert!(g.chunk(pos) == other.chunk(pos));
    }

    /// `cargo test tower_save -- --ignored` writes `/tmp/claude-0/ywt/world.yw`: seed 42 with a
    /// stone tower, a wood house and a pit far from the player, to look at edits on the horizon.
    #[test]
    #[ignore]
    fn tower_save() {
        let reg = crate::mods::base_mod().unwrap();
        let (stone, wood, planks) = (reg.id("stone"), reg.id("wood"), reg.id("snow"));
        let mut edits: crate::save::Edits = Default::default();
        let mut put = |x: i32, y: i32, z: i32, id: u8| {
            let pos = IVec2::new(x.div_euclid(CHUNK), z.div_euclid(CHUNK));
            edits.entry(pos).or_default().insert((x.rem_euclid(CHUNK), y, z.rem_euclid(CHUNK)), id);
        };
        let g = generator(42);
        for (cx, cz) in [(-649, 475), (-600, 575)] {
            let base = g.column(cx, cz).height;
            for dx in 0..6 {
                for dz in 0..6 {
                    for y in base - 2..base + 90 {
                        put(cx + dx, y, cz + dz, if cx == -649 { stone } else { planks });
                    }
                }
            }
        }
        let base = g.column(-700, 600).height;
        for dx in 0..24 {
            for dz in 0..24 {
                for y in base..base + 12 {
                    let wall = dx == 0 || dz == 0 || dx == 23 || dz == 23;
                    put(-700 + dx, y, 600 + dz, if wall { wood } else { 0 });
                }
                put(-700 + dx, base + 12, 600 + dz, wood);
            }
        }
        let names: Vec<String> = reg.blocks.iter().map(|b| b.name.clone()).collect();
        let data = crate::save::SaveData { seed: 42, time: 0.3, player: None, edits };
        std::fs::create_dir_all("/tmp/claude-0/ywt").unwrap();
        std::fs::write("/tmp/claude-0/ywt/world.yw", crate::save::encode(&data, &names)).unwrap();
    }

    /// `cargo test cave_save -- --ignored --nocapture` writes `/tmp/claude-0/ywc/world-42.yw` with the
    /// player standing in a cave of seed 42, to look at caves with `YW_DIR=/tmp/claude-0/ywc YW_SEED=42`.
    #[test]
    #[ignore]
    fn cave_save() {
        let g = generator(42);
        let s = g.spawn();
        let mut best: Option<(i32, IVec3)> = None;
        for cx in -8..8 {
            for cz in -8..8 {
                let pos = IVec2::new(s.x.div_euclid(CHUNK) + cx, s.z.div_euclid(CHUNK) + cz);
                let chunk = g.chunk(pos);
                for x in 0..CHUNK {
                    for z in 0..CHUNK {
                        let (wx, wz) = (pos.x * CHUNK + x, pos.y * CHUNK + z);
                        let h = g.column(wx, wz).height;
                        for y in 12..h - 10 {
                            // Standing room: floor, two air cells, and open air all round.
                            let room = (-2..=2).all(|d| chunk.get((x + d).clamp(0, 15), y + 1, z) == 0 && chunk.get(x, y + 1, (z + d).clamp(0, 15)) == 0);
                            if chunk.get(x, y, z) != 0 && chunk.get(x, y + 1, z) == 0 && chunk.get(x, y + 2, z) == 0 && room {
                                let depth = h - y;
                                if depth >= 12 && best.is_none_or(|(d, _)| depth < d) {
                                    best = Some((depth, IVec3::new(wx, y + 1, wz)));
                                }
                            }
                        }
                    }
                }
            }
        }
        let (depth, at) = best.expect("a cave");
        eprintln!("cave at {at}, {depth} below the surface");
        let data = crate::save::SaveData {
            seed: 42,
            time: 0.5,
            player: Some(crate::save::PlayerState { feet: Vec3::new(at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5), yaw: 0.0, pitch: 0.0, flying: false }),
            edits: Default::default(),
        };
        std::fs::create_dir_all("/tmp/claude-0/ywc").unwrap();
        std::fs::write("/tmp/claude-0/ywc/world-42.yw", crate::save::encode(&data, &[])).unwrap();
    }

    /// `cargo test map -- --ignored` writes a top-down picture of a seed.
    #[test]
    #[ignore]
    fn map() {
        let g = generator(7).with_recipe(LATEST);
        let size = 700;
        let mut out = format!("P6 {size} {size} 255\n").into_bytes();
        for pz in 0..size {
            for px in 0..size {
                let c = g.column((px - size / 2) * 4, (pz - size / 2) * 4);
                let west = g.column((px - size / 2) * 4 - 4, (pz - size / 2) * 4);
                let base: [f32; 3] = match c.biome {
                    Biome::Ocean => [40.0, 100.0, 190.0],
                    Biome::Plains => [130.0, 200.0, 80.0],
                    Biome::Forest => [40.0, 120.0, 50.0],
                    Biome::Mountains => [150.0, 145.0, 140.0],
                    Biome::River => [60.0, 140.0, 220.0],
                    Biome::Pines => [30.0, 85.0, 65.0],
                    Biome::Desert => [230.0, 205.0, 130.0],
                    Biome::Savanna => [190.0, 180.0, 90.0],
                    Biome::Oasis => [60.0, 150.0, 70.0],
                    Biome::Jungle => [20.0, 100.0, 40.0],
                };
                let light = 1.0 + ((c.height - west.height) as f32 * 0.06).clamp(-0.35, 0.35)
                    + (c.height - 70) as f32 * 0.003;
                out.extend(base.map(|v| (v * light).clamp(0.0, 255.0) as u8));
            }
        }
        std::fs::write("target-map.ppm", out).unwrap();
    }
}
