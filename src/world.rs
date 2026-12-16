//! Loaded chunks, player edits, picking and collision. No rendering here.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use bevy::math::{IVec2, IVec3, Vec3};

pub const CHUNK: i32 = 16;
pub const HEIGHT: i32 = 384;

pub const HALF_WIDTH: f32 = 0.3;
pub const STAND_HEIGHT: f32 = 1.8;
pub const CROUCH_HEIGHT: f32 = 1.4;

const SECTION: usize = (CHUNK * CHUNK * CHUNK) as usize;

/// 16 x 16 x 16 blocks, stored as small indices into a list of the ids used here.
/// A section with one id (open air, solid rock) stores no indices at all.
#[derive(Clone)]
struct Section {
    palette: Vec<u8>,
    /// Bits per index: 0, 1, 2, 4 or 8, so no index straddles two words.
    bits: usize,
    words: Box<[u64]>,
}

impl Section {
    fn air() -> Self {
        Section { palette: vec![0], bits: 0, words: Box::default() }
    }

    fn index(&self, i: usize) -> usize {
        if self.bits == 0 {
            return 0;
        }
        let at = i * self.bits;
        (self.words[at / 64] >> (at % 64)) as usize & ((1 << self.bits) - 1)
    }

    fn get(&self, i: usize) -> u8 {
        self.palette[self.index(i)]
    }

    fn set(&mut self, i: usize, id: u8) {
        let n = match self.palette.iter().position(|&p| p == id) {
            Some(n) => n,
            None => {
                if self.palette.len() == 1 << self.bits {
                    self.widen();
                }
                self.palette.push(id);
                self.palette.len() - 1
            }
        };
        if self.bits > 0 {
            let at = i * self.bits;
            let mask = (1u64 << self.bits) - 1;
            let word = &mut self.words[at / 64];
            *word = *word & !(mask << (at % 64)) | (n as u64) << (at % 64);
        }
    }

    /// Doubles the bits per index, making room for more ids.
    fn widen(&mut self) {
        let bits = (self.bits * 2).max(1);
        let mut words = vec![0u64; SECTION * bits / 64];
        for i in 0..SECTION {
            let at = i * bits;
            words[at / 64] |= (self.index(i) as u64) << (at % 64);
        }
        self.bits = bits;
        self.words = words.into_boxed_slice();
    }
}

/// A 16 x 384 x 16 column of blocks, in 24 sections from the bottom up.
#[derive(Clone)]
pub struct Chunk {
    sections: Vec<Section>,
    /// One above the highest block ever set.
    pub top: i32,
}

/// Same blocks, however they happen to be packed.
impl PartialEq for Chunk {
    fn eq(&self, other: &Self) -> bool {
        self.top == other.top
            && self.sections.iter().zip(&other.sections).all(|(a, b)| (0..SECTION).all(|i| a.get(i) == b.get(i)))
    }
}

impl Chunk {
    pub fn empty() -> Self {
        Chunk { sections: vec![Section::air(); (HEIGHT / CHUNK) as usize], top: 0 }
    }

    /// Which section, and where in it.
    fn index(x: i32, y: i32, z: i32) -> (usize, usize) {
        ((y / CHUNK) as usize, (((y % CHUNK) * CHUNK + z) * CHUNK + x) as usize)
    }

    /// Local x and z, 0..16.
    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..HEIGHT).contains(&y) {
            return 0;
        }
        let (section, i) = Self::index(x, y, z);
        self.sections[section].get(i)
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, id: u8) {
        if (0..HEIGHT).contains(&y) {
            let (section, i) = Self::index(x, y, z);
            self.sections[section].set(i, id);
            if id != 0 {
                self.top = self.top.max(y + 1);
            }
        }
    }
}

pub fn chunk_of(p: IVec3) -> IVec2 {
    IVec2::new(p.x.div_euclid(CHUNK), p.z.div_euclid(CHUNK))
}

#[derive(Default)]
pub struct World {
    chunks: HashMap<IVec2, Arc<Chunk>>,
    /// What the player changed, kept when a chunk is unloaded.
    edits: HashMap<IVec2, BTreeMap<(i32, i32, i32), u8>>,
    /// Block id of water, which can be swum through.
    pub water: u8,
    /// Counts player edits, so the game knows when there is something to save.
    edit_version: u64,
}

impl World {
    pub fn new(water: u8) -> Self {
        World { water, ..World::default() }
    }

    pub fn insert(&mut self, pos: IVec2, mut chunk: Chunk) {
        if let Some(edits) = self.edits.get(&pos) {
            for (&(x, y, z), &id) in edits {
                chunk.set(x, y, z, id);
            }
        }
        self.chunks.insert(pos, Arc::new(chunk));
    }

    /// Everything the player changed, by chunk and local position.
    pub fn edits(&self) -> &HashMap<IVec2, BTreeMap<(i32, i32, i32), u8>> {
        &self.edits
    }

    pub fn edit_version(&self) -> u64 {
        self.edit_version
    }

    /// Restores saved edits. They are applied as each chunk loads.
    pub fn load_edits(&mut self, edits: HashMap<IVec2, BTreeMap<(i32, i32, i32), u8>>) {
        self.edits = edits;
    }

    /// World positions of the edits in one chunk.
    pub fn edit_cells(&self, pos: IVec2) -> Vec<IVec3> {
        self.edits.get(&pos).map_or_else(Vec::new, |edits| {
            edits.keys().map(|&(x, y, z)| IVec3::new(pos.x * CHUNK + x, y, pos.y * CHUNK + z)).collect()
        })
    }

    /// Changes a block without recording it as a player edit: used by flowing water,
    /// which is worked out again when the chunk is next loaded.
    pub fn set_transient(&mut self, p: IVec3, id: u8) -> bool {
        if !(0..HEIGHT).contains(&p.y) {
            return false;
        }
        let local = (p.x.rem_euclid(CHUNK), p.y, p.z.rem_euclid(CHUNK));
        match self.chunks.get_mut(&chunk_of(p)) {
            Some(chunk) if chunk.get(local.0, local.1, local.2) != id => {
                Arc::make_mut(chunk).set(local.0, local.1, local.2, id);
                true
            }
            _ => false,
        }
    }

    pub fn unload(&mut self, pos: IVec2) {
        self.chunks.remove(&pos);
    }

    pub fn retain(&mut self, keep: impl Fn(IVec2) -> bool) {
        self.chunks.retain(|&pos, _| keep(pos));
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn loaded(&self, pos: IVec2) -> bool {
        self.chunks.contains_key(&pos)
    }

    pub fn chunk(&self, pos: IVec2) -> Option<Arc<Chunk>> {
        self.chunks.get(&pos).cloned()
    }

    pub fn get(&self, p: IVec3) -> u8 {
        self.chunks
            .get(&chunk_of(p))
            .map_or(0, |c| c.get(p.x.rem_euclid(CHUNK), p.y, p.z.rem_euclid(CHUNK)))
    }

    pub fn set(&mut self, p: IVec3, id: u8) {
        let pos = chunk_of(p);
        let local = (p.x.rem_euclid(CHUNK), p.y, p.z.rem_euclid(CHUNK));
        if !(0..HEIGHT).contains(&p.y) {
            return;
        }
        if let Some(chunk) = self.chunks.get_mut(&pos) {
            Arc::make_mut(chunk).set(local.0, local.1, local.2, id);
            self.edits.entry(pos).or_default().insert(local, id);
            self.edit_version += 1;
        }
    }

    /// Unloaded terrain and the bottom of the world count as solid.
    pub fn solid(&self, p: IVec3) -> bool {
        if p.y < 0 {
            return true;
        }
        if !self.loaded(chunk_of(p)) {
            return true;
        }
        let id = self.get(p);
        id != 0 && id != self.water
    }

    /// First block hit, and the empty cell in front of it. Water is ignored.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, reach: f32) -> Option<(IVec3, IVec3)> {
        let dir = dir.normalize();
        let mut cell = origin.floor().as_ivec3();
        let mut previous = cell;
        let step = dir.signum().as_ivec3();
        let delta = dir.recip().abs();
        let first = |o: f32, c: i32, d: f32, per: f32| {
            if d > 0.0 {
                (c as f32 + 1.0 - o) * per
            } else if d < 0.0 {
                (o - c as f32) * per
            } else {
                f32::INFINITY
            }
        };
        let mut next = Vec3::new(
            first(origin.x, cell.x, dir.x, delta.x),
            first(origin.y, cell.y, dir.y, delta.y),
            first(origin.z, cell.z, dir.z, delta.z),
        );
        let mut travelled = 0.0;
        while travelled <= reach {
            let id = self.get(cell);
            if id != 0 && id != self.water {
                return Some((cell, previous));
            }
            previous = cell;
            let axis = if next.x <= next.y && next.x <= next.z {
                0
            } else if next.y <= next.z {
                1
            } else {
                2
            };
            travelled = next[axis];
            next[axis] += delta[axis];
            cell[axis] += step[axis];
        }
        None
    }

    /// Does a player standing with feet at `feet` overlap a solid block?
    pub fn collides(&self, feet: Vec3, height: f32) -> bool {
        let min = (feet - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH)).floor().as_ivec3();
        let max = (feet + Vec3::new(HALF_WIDTH, height, HALF_WIDTH) - Vec3::splat(1e-4))
            .floor()
            .as_ivec3();
        (min.x..=max.x).any(|x| {
            (min.y..=max.y).any(|y| (min.z..=max.z).any(|z| self.solid(IVec3::new(x, y, z))))
        })
    }

    /// Moves one axis at a time. Returns which axes were blocked.
    pub fn slide(&self, feet: &mut Vec3, movement: Vec3, height: f32) -> [bool; 3] {
        let mut blocked = [false; 3];
        let steps = (movement.abs().max_element() / 0.4).ceil().max(1.0);
        let part = movement / steps;
        for _ in 0..steps as u32 {
            for axis in 0..3 {
                if blocked[axis] || part[axis] == 0.0 {
                    continue;
                }
                let mut next = *feet;
                next[axis] += part[axis];
                if !self.collides(next, height) {
                    *feet = next;
                    continue;
                }
                blocked[axis] = true;
                // Close the remaining gap so the player rests against the block.
                let (mut near, mut far) = (0.0, part[axis]);
                for _ in 0..10 {
                    let mid = (near + far) * 0.5;
                    let mut probe = *feet;
                    probe[axis] += mid;
                    if self.collides(probe, height) { far = mid } else { near = mid }
                }
                feet[axis] += near;
            }
        }
        blocked
    }

    /// Would a block at `cell` overlap the player?
    pub fn overlaps_player(cell: IVec3, feet: Vec3, height: f32) -> bool {
        let lo = cell.as_vec3();
        let hi = lo + Vec3::ONE;
        feet.x + HALF_WIDTH > lo.x
            && feet.x - HALF_WIDTH < hi.x
            && feet.y + height > lo.y
            && feet.y < hi.y
            && feet.z + HALF_WIDTH > lo.z
            && feet.z - HALF_WIDTH < hi.z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four flat chunks around the origin, ground up to y = 3.
    fn world() -> World {
        let mut flat = Chunk::empty();
        for x in 0..CHUNK {
            for z in 0..CHUNK {
                for y in 0..4 {
                    flat.set(x, y, z, 1);
                }
            }
        }
        let mut world = World { water: 9, ..World::default() };
        for x in -1..=0 {
            for z in -1..=0 {
                world.insert(IVec2::new(x, z), flat.clone());
            }
        }
        world
    }

    #[test]
    fn packed_chunks_keep_every_block() {
        let mut chunk = Chunk::empty();
        let mut flat = vec![0u8; (CHUNK * HEIGHT * CHUNK) as usize];
        let mut random = 1u32;
        // A growing range of ids walks every index size, including all 256 ids.
        for range in [1, 2, 4, 16, 256] {
            for _ in 0..20_000 {
                let mut next = |n: u32| {
                    random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                    ((random >> 8) % n) as i32
                };
                let (x, y, z, id) = (next(16), next(48), next(16), next(range) as u8);
                chunk.set(x, y, z, id);
                flat[((y * CHUNK + z) * CHUNK + x) as usize] = id;
            }
            for (i, &id) in flat.iter().enumerate() {
                let i = i as i32;
                assert_eq!(chunk.get(i % 16, i / 256, i / 16 % 16), id, "range {range}, block {i}");
            }
        }
        assert!(chunk.sections[3..].iter().all(|s| s.words.is_empty()), "open air costs nothing");
    }

    #[test]
    fn equal_blocks_are_equal_whatever_was_there_before() {
        let (mut a, mut b) = (Chunk::empty(), Chunk::empty());
        b.set(1, 1, 1, 7);
        b.set(1, 1, 1, 3);
        a.set(1, 1, 1, 3);
        assert!(a == b);
        a.set(2, 1, 1, 3);
        assert!(a != b);
    }

    #[test]
    fn negative_coordinates_work_and_edits_survive_unloading() {
        let mut w = world();
        let p = IVec3::new(-3, 10, -3);
        w.set(p, 2);
        assert_eq!(w.get(p), 2);
        w.unload(chunk_of(p));
        assert_eq!(w.get(p), 0);
        w.insert(chunk_of(p), Chunk::empty());
        assert_eq!(w.get(p), 2);
    }

    #[test]
    fn looking_down_hits_the_ground_through_water() {
        let mut w = world();
        w.set(IVec3::new(8 - 16, 4, -8), 9);
        let hit = w.raycast(Vec3::new(-7.5, 6.0, -7.5), Vec3::NEG_Y, 5.0);
        assert_eq!(hit, Some((IVec3::new(-8, 3, -8), IVec3::new(-8, 4, -8))));
        assert_eq!(w.raycast(Vec3::new(-7.5, 6.0, -7.5), Vec3::Y, 5.0), None);
    }

    #[test]
    fn falling_lands_on_the_ground() {
        let mut feet = Vec3::new(-7.5, 10.0, -7.5);
        let blocked = world().slide(&mut feet, Vec3::new(0.0, -20.0, 0.0), STAND_HEIGHT);
        assert!(blocked[1]);
        assert!((feet.y - 4.0).abs() < 0.01, "{feet}");
    }

    #[test]
    fn walls_and_unloaded_chunks_stop_the_player() {
        let mut w = world();
        w.set(IVec3::new(-6, 4, -8), 1);
        let mut feet = Vec3::new(-7.5, 4.0, -7.5);
        w.slide(&mut feet, Vec3::new(5.0, 0.0, 0.0), STAND_HEIGHT);
        assert!((feet.x - -6.3).abs() < 0.01, "{feet}");
        w.slide(&mut feet, Vec3::new(-50.0, 0.0, 0.0), STAND_HEIGHT);
        assert!((feet.x - -15.7).abs() < 0.01, "{feet}");
    }

    #[test]
    fn cannot_place_inside_the_player() {
        let feet = Vec3::new(8.5, 4.0, 8.5);
        assert!(World::overlaps_player(IVec3::new(8, 5, 8), feet, STAND_HEIGHT));
        assert!(!World::overlaps_player(IVec3::new(8, 3, 8), feet, STAND_HEIGHT));
        assert!(!World::overlaps_player(IVec3::new(10, 4, 8), feet, STAND_HEIGHT));
    }
}
