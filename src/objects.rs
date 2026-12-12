//! Objects in grid cells: things that are not blocks. The ground stays blocks; an object stands in a
//! cell (its origin) and may cover more cells (a bed covers two) and turn in quarter turns. Its
//! shape is built from the shape kit (`shapes.rs`), so it can be round, sloped or branching.
//! This file is the data and the built-in objects; `object_render.rs` draws them.
//!
//! Local space of an object: x and z are blocks from the middle of its origin cell, y is blocks
//! above the floor of that cell, and it faces +Z before turning. A turn of 1 is a quarter turn
//! about Y (+Z becomes +X).

use std::collections::HashMap;

use bevy::prelude::*;

use crate::shapes::Geo;

/// What an object is: its name, how many cells it covers, and how its shape is built.
#[derive(Clone)]
pub struct ObjectDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Cells covered, as width (x), height (y) and depth (z) before turning.
    pub footprint: IVec3,
    /// Builds the shape for a seed (the seed lets one definition vary, for example trees).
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

/// The objects the game ships. None yet: the tree (a blocky one made of small cubes, see git history of
/// this file, PRs 61 and 63) was taken out at Sami's request and comes back later.
pub fn builtin() -> Vec<ObjectDef> {
    Vec::new()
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
}
