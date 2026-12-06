//! Flowing water. Generated water and water the player places are sources.
//! Water that has flowed somewhere is tracked with how far it can still spread,
//! and dries up when nothing feeds it any more. Flow is not saved: it is worked out
//! again from the sources and the player's edits when a chunk loads.

use std::collections::{HashMap, HashSet, VecDeque};

use bevy::math::{IVec2, IVec3};

use crate::world::{HEIGHT, World, chunk_of};

/// Sources count as this level. Each step sideways loses one.
const SOURCE: u8 = 7;
/// Water that has just fallen can spread this far.
const FALL: u8 = 6;

const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];
const AROUND: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z, IVec3::Y, IVec3::NEG_Y];

#[derive(Default)]
pub struct Water {
    queue: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    /// Flowing (not source) water and its level.
    flow: HashMap<IVec3, u8>,
}

impl Water {
    /// Look at this cell and its neighbours again.
    pub fn wake(&mut self, cell: IVec3) {
        for p in std::iter::once(cell).chain(AROUND.map(|d| cell + d)) {
            self.enqueue(p);
        }
    }

    fn enqueue(&mut self, p: IVec3) {
        if self.queued.insert(p) {
            self.queue.push_back(p);
        }
    }

    /// The player changed this cell: whatever flowed here is gone.
    pub fn edited(&mut self, cell: IVec3) {
        self.flow.remove(&cell);
        self.wake(cell);
    }

    /// Forget flow in chunks that are no longer loaded.
    pub fn retain(&mut self, keep: impl Fn(IVec2) -> bool) {
        self.flow.retain(|&p, _| keep(chunk_of(p)));
        self.queue.retain(|&p| keep(chunk_of(p)));
        self.queued.retain(|&p| keep(chunk_of(p)));
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    fn level(&self, world: &World, p: IVec3) -> Option<u8> {
        (world.get(p) == world.water && world.water != 0).then(|| self.flow.get(&p).copied().unwrap_or(SOURCE))
    }

    fn open(world: &World, p: IVec3) -> bool {
        (0..HEIGHT).contains(&p.y) && world.loaded(chunk_of(p)) && world.get(p) == 0
    }

    fn fill(&mut self, world: &mut World, p: IVec3, level: u8, changed: &mut Vec<IVec3>) {
        if world.set_transient(p, world.water) {
            self.flow.insert(p, level);
            changed.push(p);
            self.enqueue(p);
        }
    }

    /// Works through at most `budget` cells and returns the ones whose block changed.
    pub fn step(&mut self, world: &mut World, budget: usize) -> Vec<IVec3> {
        let mut changed = Vec::new();
        for _ in 0..budget {
            let Some(p) = self.queue.pop_front() else { break };
            self.queued.remove(&p);
            let Some(level) = self.level(world, p) else {
                // Not water: forget any flow state, and let neighbours flow in.
                self.flow.remove(&p);
                continue;
            };
            if level != SOURCE {
                let fed = self.level(world, p + IVec3::Y).is_some()
                    || SIDES.iter().any(|&d| self.level(world, p + d).is_some_and(|n| n > level));
                if !fed {
                    world.set_transient(p, 0);
                    self.flow.remove(&p);
                    changed.push(p);
                    self.wake(p);
                    continue;
                }
            }
            let below = p - IVec3::Y;
            if Self::open(world, below) {
                self.fill(world, below, FALL, &mut changed);
            } else if level > 1 {
                for d in SIDES {
                    if Self::open(world, p + d) {
                        self.fill(world, p + d, level - 1, &mut changed);
                    }
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{CHUNK, Chunk};

    const WATER: u8 = 9;

    /// Chunks around the origin with stone up to y = 3.
    fn flat() -> World {
        let mut ground = Chunk::empty();
        for x in 0..CHUNK {
            for z in 0..CHUNK {
                for y in 0..4 {
                    ground.set(x, y, z, 1);
                }
            }
        }
        let mut world = World::new(WATER);
        for x in -2..2 {
            for z in -2..2 {
                world.insert(IVec2::new(x, z), ground.clone());
            }
        }
        world
    }

    fn run(water: &mut Water, world: &mut World) {
        for _ in 0..200 {
            water.step(world, 64);
        }
    }

    fn count(world: &World, y: i32) -> usize {
        let mut n = 0;
        for x in -32..32 {
            for z in -32..32 {
                n += (world.get(IVec3::new(x, y, z)) == WATER) as usize;
            }
        }
        n
    }

    fn pour(world: &mut World, water: &mut Water, at: IVec3) {
        world.set(at, WATER);
        water.edited(at);
    }

    #[test]
    fn water_spreads_a_limited_distance_and_stops() {
        let (mut world, mut water) = (flat(), Water::default());
        pour(&mut world, &mut water, IVec3::new(0, 4, 0));
        run(&mut water, &mut world);
        // Diamond of radius 6 around the source.
        assert_eq!(count(&world, 4), 1 + 4 * (1 + 2 + 3 + 4 + 5 + 6));
        assert_eq!(world.get(IVec3::new(6, 4, 0)), WATER);
        assert_eq!(world.get(IVec3::new(7, 4, 0)), 0);
        assert_eq!(water.pending(), 0);
    }

    #[test]
    fn water_falls_into_holes_and_drains_when_the_source_goes() {
        let (mut world, mut water) = (flat(), Water::default());
        for y in 1..4 {
            world.set(IVec3::new(2, y, 0), 0);
        }
        pour(&mut world, &mut water, IVec3::new(0, 4, 0));
        run(&mut water, &mut world);
        assert_eq!(world.get(IVec3::new(2, 1, 0)), WATER);
        assert_eq!(world.get(IVec3::new(2, 3, 0)), WATER);

        world.set(IVec3::new(0, 4, 0), 0);
        water.edited(IVec3::new(0, 4, 0));
        run(&mut water, &mut world);
        for y in 1..6 {
            assert_eq!(count(&world, y), 0, "level {y} should be dry");
        }
    }

    #[test]
    fn flowing_water_leaves_no_player_edits() {
        let (mut world, mut water) = (flat(), Water::default());
        pour(&mut world, &mut water, IVec3::new(0, 4, 0));
        let edits: usize = world.edits().values().map(|e| e.len()).sum();
        run(&mut water, &mut world);
        assert_eq!(world.edits().values().map(|e| e.len()).sum::<usize>(), edits);
    }

    #[test]
    fn each_step_is_capped_and_unloaded_chunks_are_not_flooded() {
        let (mut world, mut water) = (flat(), Water::default());
        pour(&mut world, &mut water, IVec3::new(0, 4, 0));
        assert!(water.step(&mut world, 3).len() <= 12);
        // A source at the edge of the loaded area never fills chunks that are missing.
        let (mut world, mut water) = (flat(), Water::default());
        pour(&mut world, &mut water, IVec3::new(31, 4, 0));
        run(&mut water, &mut world);
        assert!(!world.loaded(IVec2::new(2, 0)));
        assert_eq!(world.get(IVec3::new(32, 4, 0)), 0);
    }
}
