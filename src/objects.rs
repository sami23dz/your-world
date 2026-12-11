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

use crate::shapes::{Geo, Rgb, hash, mix};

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
    vec![ObjectDef { id: "tree", name: "Thin tree", footprint: IVec3::ONE, build: tree }]
}

// ---- the thin curved tree ----

const BARK_LOW: Rgb = [0.27, 0.18, 0.11];
const BARK_HIGH: Rgb = [0.42, 0.31, 0.20];
const LEAF_LIGHT: Rgb = [0.42, 0.68, 0.24];
const LEAF_DARK: Rgb = [0.14, 0.34, 0.14];
const LEAF_WARM: Rgb = [0.58, 0.72, 0.22];

/// A slim trunk that flares at the root, bends gently as it climbs and thins to a tip, with
/// branches that rise and curl outwards, ending in loose clumps of leaves. 11 to 16 blocks tall.
pub fn tree(seed: u32) -> Geo {
    let r = |i: u32| hash(seed, i);
    let height = 11.0 + r(1) * 5.0;
    let heading = r(2) * TAU;
    let bend = 0.5 + r(3) * 1.1;
    let phase = r(4) * 3.0;
    let sway = |t: f32| -> Vec3 {
        let off = (t * 2.6 + phase).sin() * bend * t;
        Vec3::new(heading.cos() * off, t * height, heading.sin() * off)
    };
    let trunk_radius = |t: f32| -> f32 {
        let y = t * height;
        0.24 * (1.0 - t).powf(0.8) + 0.09 + 0.2 * (1.0 - y / 1.6).max(0.0).powi(2)
    };

    let mut g = Geo::default();
    let steps = 14;
    let mut path = vec![Vec3::new(0.0, -0.4, 0.0)];
    let mut radii = vec![trunk_radius(0.0)];
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        path.push(sway(t));
        radii.push(trunk_radius(t));
    }
    g.add_tube(&path, &radii, 8, BARK_LOW, BARK_HIGH, true);

    let leaf = |g: &mut Geo, at: Vec3, size: f32, i: u32| {
        let tone = mix(mix(LEAF_DARK, LEAF_LIGHT, 0.5 + 0.5 * hash(seed, i)), LEAF_WARM, hash(seed, i + 500) * 0.6);
        let radii = Vec3::new(size * (0.9 + 0.3 * hash(seed, i + 1)), size * 0.62, size * (0.9 + 0.3 * hash(seed, i + 2)));
        g.add_blob(at, radii, 5, 8, 0.16, seed.wrapping_add(i), mix(tone, [1.0; 3], 0.08), mix(tone, [0.0; 3], 0.45));
    };

    // Branches: lower ones longer, each curving up and out, ending in a leaf clump.
    let count = 5 + (r(5) * 3.0) as u32;
    for k in 0..count {
        let t = 0.42 + 0.5 * (k as f32 + r(10 + k) * 0.6) / count as f32;
        let t = t.min(0.93);
        let from = sway(t);
        let angle = heading + k as f32 * 2.4 + r(20 + k) * 0.8;
        let along = Vec3::new(angle.cos(), 0.0, angle.sin());
        let length = height * 0.26 * (1.15 - t * 0.7) * (0.8 + r(30 + k) * 0.4);
        let pts: Vec<Vec3> = (0..=5)
            .map(|j| {
                let u = j as f32 / 5.0;
                from + along * length * u + Vec3::Y * length * (0.62 * u - 0.18 * u * u)
            })
            .collect();
        let base = 0.17 * (1.0 - t * 0.5);
        let rad: Vec<f32> = (0..=5).map(|j| (base * (1.0 - j as f32 / 5.0)).max(0.03)).collect();
        g.add_tube(&pts, &rad, 5, mix(BARK_LOW, BARK_HIGH, t), BARK_HIGH, true);
        let tip = *pts.last().unwrap();
        leaf(&mut g, tip + Vec3::Y * 0.5, 1.7 + r(40 + k) * 0.8, 100 + k * 7);
        if length > 2.4 {
            leaf(&mut g, pts[3] + Vec3::Y * 0.5, 1.1 + r(50 + k) * 0.5, 200 + k * 7);
        }
    }

    // The crown on the top of the trunk.
    let top = sway(1.0);
    leaf(&mut g, top + Vec3::Y * 0.9, 2.4, 300);
    leaf(&mut g, top + Vec3::new(1.2, 0.2, 0.5), 1.7, 310);
    leaf(&mut g, top + Vec3::new(-1.0, 0.0, -0.8), 1.6, 320);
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
    fn a_tree_is_thin_tall_curved_and_repeatable() {
        let (a, b) = (tree(7), tree(7));
        assert_eq!(a.positions, b.positions);
        assert_ne!(a.positions, tree(8).positions);
        for seed in 0..20 {
            let g = tree(seed);
            let (lo, hi) = g.bounds();
            assert!((11.0..=19.5).contains(&hi.y), "seed {seed} is {} tall", hi.y);
            assert!(lo.y >= -0.5);
            assert!(g.triangles() < 6_000, "seed {seed} has {} triangles", g.triangles());
            // The trunk stays inside the cell it grows from at the base; only the branches and leaves reach out.
            let base_reach = g.positions.iter().filter(|p| p[1] < 1.0).map(|p| p[0].abs().max(p[2].abs())).fold(0.0, f32::max);
            assert!(base_reach < 0.6, "seed {seed} base reaches {base_reach}");
            // Nothing floats far away.
            assert!(lo.x > -9.0 && hi.x < 9.0 && lo.z > -9.0 && hi.z < 9.0);
        }
    }
}
