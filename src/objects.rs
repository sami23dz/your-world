//! Objects in grid cells: things that are not blocks. The ground stays blocks; an object stands in a
//! cell (its origin) and may cover more cells (a bed covers two) and turn in quarter turns. Its
//! shape is built from the shape kit (`shapes.rs`), so it can be round, sloped or branching.
//! This file is the data and the built-in objects; `object_render.rs` draws them.
//!
//! Local space of an object: x and z are blocks from the middle of its origin cell, y is blocks
//! above the floor of that cell, and it faces +Z before turning. A turn of 1 is a quarter turn
//! about Y (+Z becomes +X).

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::shapes::{Cube, Geo, Rgb, hash, mix};

/// What an object is: its name, how many cells it covers, and how its shape is built.
#[derive(Clone)]
pub struct ObjectDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Cells covered, as width (x), height (y) and depth (z) before turning.
    pub footprint: IVec3,
    /// Builds the shape for a seed (the seed varies trees from each other).
    pub build: fn(u32) -> Geo,
}

/// One object standing in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub def: String,
    /// The cell it stands in; the other cells it covers are counted from here.
    pub origin: IVec3,
    /// Quarter turns about Y, 0 to 3.
    pub turn: u8,
    pub seed: u32,
}

/// Turns a whole-cell offset by `turn` quarter turns, the same way `Geo::place` turns the shape.
pub fn turned(offset: IVec2, turn: u8) -> IVec2 {
    match turn % 4 {
        0 => offset,
        1 => IVec2::new(offset.y, -offset.x),
        2 => IVec2::new(-offset.x, -offset.y),
        _ => IVec2::new(-offset.y, offset.x),
    }
}

/// Every cell an object of this footprint covers.
pub fn cells(footprint: IVec3, origin: IVec3, turn: u8) -> Vec<IVec3> {
    let mut out = Vec::new();
    for dx in 0..footprint.x.max(1) {
        for dz in 0..footprint.z.max(1) {
            let o = turned(IVec2::new(dx, dz), turn);
            for dy in 0..footprint.y.max(1) {
                out.push(origin + IVec3::new(o.x, dy, o.y));
            }
        }
    }
    out
}

/// All objects of the world.
#[derive(Resource, Default)]
pub struct Objects {
    items: HashMap<IVec3, Object>,
    taken: HashMap<IVec3, IVec3>,
    version: u64,
}

impl Objects {
    /// Changes whenever something is placed or removed; the renderer redraws on a new number.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Object> {
        self.items.values()
    }

    /// The object that covers a cell, if any.
    pub fn at(&self, cell: IVec3) -> Option<&Object> {
        self.items.get(self.taken.get(&cell)?)
    }

    /// Stands an object in the world. Fails if the name is unknown or a cell it needs is taken
    /// (by another object, or by something `blocked` says is solid).
    pub fn place(&mut self, defs: &[ObjectDef], id: &str, origin: IVec3, turn: u8, seed: u32, blocked: impl Fn(IVec3) -> bool) -> Result<(), String> {
        let def = defs.iter().find(|d| d.id == id).ok_or_else(|| format!("There is no object called \"{id}\"."))?;
        let wanted = cells(def.footprint, origin, turn);
        if let Some(c) = wanted.iter().find(|c| self.taken.contains_key(*c) || blocked(**c)) {
            return Err(format!("No room: the cell {} {} {} is taken.", c.x, c.y, c.z));
        }
        for c in wanted {
            self.taken.insert(c, origin);
        }
        self.items.insert(origin, Object { def: def.id.to_string(), origin, turn: turn % 4, seed });
        self.version += 1;
        Ok(())
    }

    /// Takes away the object that covers a cell and gives it back.
    pub fn remove_at(&mut self, defs: &[ObjectDef], cell: IVec3) -> Option<Object> {
        let origin = *self.taken.get(&cell)?;
        let object = self.items.remove(&origin)?;
        if let Some(def) = defs.iter().find(|d| d.id == object.def) {
            for c in cells(def.footprint, object.origin, object.turn) {
                self.taken.remove(&c);
            }
        }
        self.taken.retain(|_, o| *o != origin);
        self.version += 1;
        Some(object)
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.taken.clear();
        self.version += 1;
    }
}

/// The objects the game ships.
pub fn builtin() -> Vec<ObjectDef> {
    vec![ObjectDef { id: "tree", name: "Blocky tree", footprint: IVec3::ONE, build: tree }]
}

// ---- the blocky tree ----

/// Size of one small log cube of the tree, in blocks: a quarter block.
pub const SMALL: f32 = 0.25;
/// Leaf cubes are this many log cubes wide (2 = half a block). Quarter-block leaves look finer but
/// cost four times the triangles, too many for a phone with many trees.
pub const LEAF: i32 = 2;
/// The texture strip of objects: tile 0 bark, tile 1 the cut end of a log, tile 2 leaves
/// (painted in `object_render.rs`).
pub const TILES: u32 = 3;
const BARK: u8 = 0;
const END: u8 = 1;
const LEAVES: u8 = 2;

/// Leaf tints, multiplied with the leaf texture.
const LEAF_LIGHT: Rgb = [1.0, 1.0, 0.92];
const LEAF_DARK: Rgb = [0.62, 0.78, 0.6];
const LEAF_WARM: Rgb = [1.0, 0.94, 0.62];

/// A slim tree made of small cubes (a quarter block) with a texture: a straight square trunk (4 cubes
/// wide at the root foot, then 2, 1 at the very top), straight square branches that run out along one
/// side and turn straight up, and loose clumps of half-block leaf cubes with gaps. 11 to 16 blocks tall.
pub fn tree(seed: u32) -> Geo {
    let r = |i: u32| hash(seed, i);
    let rv = |p: IVec3, salt: u32| hash(seed.wrapping_add(salt), (p.x.wrapping_mul(73856093) ^ p.y.wrapping_mul(19349663) ^ p.z.wrapping_mul(83492791)) as u32);
    let rows = (44.0 + r(1) * 20.0) as i32; // trunk height in small cubes

    let mut leaves: HashMap<IVec3, Cube> = HashMap::new();
    let mut logs: HashMap<IVec3, Cube> = HashMap::new();
    let log = |logs: &mut HashMap<IVec3, Cube>, p: IVec3| {
        let shade = 0.84 + 0.16 * rv(p, 7);
        logs.insert(p, Cube { colour: [shade; 3], side: BARK, end: END });
    };

    // The trunk: perfectly straight. Wide at the foot (a root flare), 2 cubes through most of it, 1 at the top.
    for y in -1..rows {
        let (lo, hi) = if y < 2 { (-2, 2) } else if y < rows - 3 { (-1, 1) } else { (-1, 0) };
        for x in lo..hi {
            for z in lo..hi {
                log(&mut logs, IVec3::new(x, y, z));
            }
        }
    }

    // A clump of leaf cubes with gaps, around `at` (in small cubes).
    let clump = |leaves: &mut HashMap<IVec3, Cube>, at: IVec3, radius: Vec3, salt: u32| {
        let at = IVec3::new(at.x.div_euclid(LEAF), at.y.div_euclid(LEAF), at.z.div_euclid(LEAF));
        let radius = (radius / LEAF as f32).max(Vec3::splat(1.2));
        let reach = radius.ceil().as_ivec3() + IVec3::ONE;
        for dx in -reach.x..=reach.x {
            for dy in -reach.y..=reach.y {
                for dz in -reach.z..=reach.z {
                    let d = IVec3::new(dx, dy, dz);
                    let q = d.as_vec3() / radius;
                    let p = at + d;
                    let edge = q.length_squared() + (rv(p, salt) - 0.5) * 0.9;
                    if edge > 1.0 || rv(p, salt + 1) < 0.1 {
                        continue;
                    }
                    let height = (q.y * 0.5 + 0.5).clamp(0.0, 1.0);
                    let tone = mix(LEAF_DARK, LEAF_LIGHT, height * 0.7 + rv(p, salt + 2) * 0.45);
                    let tone = mix(tone, LEAF_WARM, rv(p, salt + 3) * 0.35);
                    leaves.insert(p, Cube { colour: tone, side: LEAVES, end: LEAVES });
                }
            }
        }
    };

    // Branches: each runs straight out of the trunk along one side (a different side each time), then
    // turns straight up. Lower ones are longer. Cross-section 2x2 cubes near the trunk, then 1x1.
    let count = 5 + (r(5) * 3.0) as u32;
    let first = (r(6) * 4.0) as u32;
    for k in 0..count {
        let t = (0.42 + 0.5 * (k as f32 + r(10 + k) * 0.6) / count as f32).min(0.92);
        let y0 = (t * rows as f32) as i32;
        let side = (first + k) % 4;
        let (along, across) = match side {
            0 => (IVec3::X, IVec3::Z),
            1 => (IVec3::Z, IVec3::X),
            2 => (IVec3::NEG_X, IVec3::NEG_Z),
            _ => (IVec3::NEG_Z, IVec3::X),
        };
        // The first cube outside the trunk on that side, on the trunk's middle line.
        let edge = match side {
            0 => IVec3::new(1, y0, -1),
            1 => IVec3::new(-1, y0, 1),
            2 => IVec3::new(-2, y0, 0),
            _ => IVec3::new(0, y0, -2),
        };
        let length = (rows as f32 * 0.2 * (1.15 - t * 0.7) * (0.8 + r(30 + k) * 0.4)).round() as i32;
        let length = length.max(4);
        let mut tip = edge;
        for s in 0..length {
            let p = edge + along * s;
            log(&mut logs, p);
            if s < 3 {
                log(&mut logs, p + across);
                log(&mut logs, p + IVec3::Y);
                log(&mut logs, p + across + IVec3::Y);
            }
            tip = p;
        }
        let rise = 2 + (r(50 + k) * 3.0) as i32;
        for h in 1..=rise {
            log(&mut logs, tip + IVec3::Y * h);
        }
        tip += IVec3::Y * rise;
        let size = 4.0 + r(40 + k) * 2.0;
        clump(&mut leaves, tip + IVec3::Y * 2, Vec3::new(size, size * 0.62, size), 100 + k * 13);
    }

    // The crown on top of the trunk.
    let top = IVec3::new(0, rows, 0);
    clump(&mut leaves, top + IVec3::Y * 2, Vec3::new(6.0, 3.8, 6.0), 500);
    clump(&mut leaves, top + IVec3::new(4, 0, 2), Vec3::new(4.0, 2.6, 4.0), 520);
    clump(&mut leaves, top + IVec3::new(-3, -1, -3), Vec3::new(4.0, 2.6, 4.0), 540);

    let mut g = Geo::default();
    g.add_voxels(Vec3::ZERO, SMALL * LEAF as f32, &leaves, TILES);
    g.add_voxels(Vec3::ZERO, SMALL, &logs, TILES);
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn two_cells() -> Vec<ObjectDef> {
        vec![ObjectDef { id: "bed", name: "Bed", footprint: IVec3::new(2, 1, 1), build: |_| Geo::default() }]
    }

    #[test]
    fn footprints_turn_with_the_object() {
        let c = cells(IVec3::new(2, 1, 1), IVec3::new(5, 3, 5), 0);
        assert_eq!(c, vec![IVec3::new(5, 3, 5), IVec3::new(6, 3, 5)]);
        let c = cells(IVec3::new(2, 1, 1), IVec3::new(5, 3, 5), 1);
        assert_eq!(c, vec![IVec3::new(5, 3, 5), IVec3::new(5, 3, 4)]);
        let c = cells(IVec3::new(2, 1, 1), IVec3::new(5, 3, 5), 2);
        assert!(c.contains(&IVec3::new(4, 3, 5)));
        let c = cells(IVec3::new(2, 1, 1), IVec3::new(5, 3, 5), 3);
        assert!(c.contains(&IVec3::new(5, 3, 6)));
    }

    #[test]
    fn the_shape_turns_the_same_way_as_the_cells() {
        // A shape stretched along +X, turned once, must reach into the cell the footprint says.
        let mut g = Geo::default();
        g.add_box(Vec3::new(1.0, 0.5, 0.0), Vec3::new(0.5, 0.5, 0.5), 0.0, [0.5; 3]);
        g.place(PI / 2.0, Vec3::ZERO);
        let (lo, hi) = g.bounds();
        let mid = (lo + hi) / 2.0;
        let cell = turned(IVec2::new(1, 0), 1);
        assert!((mid.x - cell.x as f32).abs() < 1e-4 && (mid.z - cell.y as f32).abs() < 1e-4, "{mid} vs {cell}");
    }

    #[test]
    fn an_object_takes_all_its_cells_and_gives_them_back() {
        let defs = two_cells();
        let mut o = Objects::default();
        let v = o.version();
        o.place(&defs, "bed", IVec3::new(0, 1, 0), 0, 1, |_| false).unwrap();
        assert!(o.version() > v);
        assert_eq!(o.at(IVec3::new(1, 1, 0)).map(|b| b.origin), Some(IVec3::new(0, 1, 0)));
        assert!(o.place(&defs, "bed", IVec3::new(1, 1, 0), 0, 1, |_| false).is_err());
        assert!(o.place(&defs, "bed", IVec3::new(1, 1, 1), 1, 1, |_| false).is_err());
        assert!(o.place(&defs, "bed", IVec3::new(5, 1, 5), 0, 1, |c| c.x == 6).is_err());
        assert!(o.place(&defs, "chair", IVec3::new(9, 1, 9), 0, 1, |_| false).is_err());
        assert_eq!(o.len(), 1);
        assert!(o.remove_at(&defs, IVec3::new(1, 1, 0)).is_some());
        assert!(o.is_empty() && o.at(IVec3::new(0, 1, 0)).is_none());
        o.place(&defs, "bed", IVec3::new(1, 1, 0), 0, 1, |_| false).unwrap();
    }

    #[test]
    fn the_trunk_is_straight() {
        for seed in 0..10 {
            let g = tree(seed);
            // Low on the tree, only the trunk exists: its sides must be the same at every height.
            let reach = |lo: f32, hi: f32| {
                g.positions.iter().filter(|p| p[1] > lo && p[1] < hi).map(|p| (p[0].abs().max(p[2].abs()) * 8.0).round() as i32).max().unwrap()
            };
            assert_eq!(reach(0.6, 1.0), reach(1.0, 1.6), "seed {seed}");
        }
    }

    #[test]
    fn a_tree_is_thin_tall_blocky_and_repeatable() {
        let (a, b) = (tree(7), tree(7));
        assert_eq!(a.positions, b.positions);
        assert_ne!(a.positions, tree(8).positions);
        for seed in 0..20 {
            let g = tree(seed);
            let (lo, hi) = g.bounds();
            assert!((11.0..=19.5).contains(&hi.y), "seed {seed} is {} tall", hi.y);
            assert!(lo.y >= -0.3);
            assert!(g.triangles() < 6_000, "seed {seed} has {} triangles", g.triangles());
            // Everything sits on the quarter-block grid: it is made of small cubes.
            assert!(g.positions.iter().all(|p| p.iter().all(|v| ((v / SMALL) - (v / SMALL).round()).abs() < 1e-3)), "seed {seed} is off the grid");
            // The trunk stays inside the cell it grows from at the base; only branches and leaves reach out.
            let base_reach = g.positions.iter().filter(|p| p[1] < 0.5).map(|p| p[0].abs().max(p[2].abs())).fold(0.0, f32::max);
            assert!(base_reach <= 0.51, "seed {seed} base reaches {base_reach}");
            assert!(lo.x > -9.0 && hi.x < 9.0 && lo.z > -9.0 && hi.z < 9.0);
        }
    }
}
