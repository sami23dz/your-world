//! Block storage, picking and player collision. No rendering here.

use bevy::math::{IVec3, Vec3};

pub const CHUNK: i32 = 16;
pub const CHUNKS: i32 = 8;
pub const WIDTH: i32 = CHUNK * CHUNKS;
pub const HEIGHT: i32 = 48;

pub const HALF_WIDTH: f32 = 0.3;
pub const STAND_HEIGHT: f32 = 1.8;
pub const CROUCH_HEIGHT: f32 = 1.4;

pub struct World {
    blocks: Vec<u8>,
}

impl World {
    pub fn flat(layers: &[(u8, u32)]) -> Self {
        let mut world = World {
            blocks: vec![0; (WIDTH * HEIGHT * WIDTH) as usize],
        };
        let mut y = 0;
        for &(id, thickness) in layers {
            for _ in 0..thickness {
                if y >= HEIGHT {
                    break;
                }
                for x in 0..WIDTH {
                    for z in 0..WIDTH {
                        world.set(IVec3::new(x, y, z), id);
                    }
                }
                y += 1;
            }
        }
        world
    }

    pub fn inside(p: IVec3) -> bool {
        (0..WIDTH).contains(&p.x) && (0..HEIGHT).contains(&p.y) && (0..WIDTH).contains(&p.z)
    }

    fn index(p: IVec3) -> usize {
        ((p.y * WIDTH + p.z) * WIDTH + p.x) as usize
    }

    pub fn get(&self, p: IVec3) -> u8 {
        if Self::inside(p) { self.blocks[Self::index(p)] } else { 0 }
    }

    pub fn set(&mut self, p: IVec3, id: u8) {
        if Self::inside(p) {
            self.blocks[Self::index(p)] = id;
        }
    }

    /// How open a face corner is: 0 (tucked in) to 3 (fully open).
    /// `front` is the empty cell the face looks into.
    pub fn corner_openness(&self, front: IVec3, side_a: IVec3, side_b: IVec3) -> usize {
        let full = |p| (self.get(p) != 0) as usize;
        let (a, b) = (full(front + side_a), full(front + side_b));
        if a == 1 && b == 1 { 0 } else { 3 - a - b - full(front + side_a + side_b) }
    }

    /// The edges and floor of this test world act as walls.
    fn solid(&self, p: IVec3) -> bool {
        p.x < 0 || p.z < 0 || p.x >= WIDTH || p.z >= WIDTH || p.y < 0 || self.get(p) != 0
    }

    /// First block hit, and the empty cell in front of it.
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
            if self.get(cell) != 0 {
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

    fn world() -> World {
        World::flat(&[(1, 4)])
    }

    #[test]
    fn corners_darken_next_to_blocks() {
        let mut w = world();
        let front = IVec3::new(5, 4, 5);
        assert_eq!(w.corner_openness(front, IVec3::X, IVec3::Z), 3);
        w.set(front + IVec3::X, 1);
        assert_eq!(w.corner_openness(front, IVec3::X, IVec3::Z), 2);
        w.set(front + IVec3::Z, 1);
        assert_eq!(w.corner_openness(front, IVec3::X, IVec3::Z), 0);
    }

    #[test]
    fn flat_layers() {
        assert_eq!(world().get(IVec3::new(5, 3, 5)), 1);
        assert_eq!(world().get(IVec3::new(5, 4, 5)), 0);
    }

    #[test]
    fn looking_down_hits_the_ground() {
        let hit = world().raycast(Vec3::new(8.5, 6.0, 8.5), Vec3::NEG_Y, 5.0);
        assert_eq!(hit, Some((IVec3::new(8, 3, 8), IVec3::new(8, 4, 8))));
        assert_eq!(world().raycast(Vec3::new(8.5, 6.0, 8.5), Vec3::Y, 5.0), None);
    }

    #[test]
    fn falling_lands_on_the_ground() {
        let mut feet = Vec3::new(8.5, 10.0, 8.5);
        let blocked = world().slide(&mut feet, Vec3::new(0.0, -20.0, 0.0), STAND_HEIGHT);
        assert!(blocked[1]);
        assert!((feet.y - 4.0).abs() < 0.01, "{feet}");
    }

    #[test]
    fn walls_and_edges_stop_the_player() {
        let mut w = world();
        w.set(IVec3::new(10, 4, 8), 1);
        let mut feet = Vec3::new(8.5, 4.0, 8.5);
        w.slide(&mut feet, Vec3::new(5.0, 0.0, 0.0), STAND_HEIGHT);
        assert!((feet.x - 9.7).abs() < 0.01, "{feet}");
        w.slide(&mut feet, Vec3::new(-50.0, 0.0, 0.0), STAND_HEIGHT);
        assert!((feet.x - 0.3).abs() < 0.01, "{feet}");
    }

    #[test]
    fn cannot_place_inside_the_player() {
        let feet = Vec3::new(8.5, 4.0, 8.5);
        assert!(World::overlaps_player(IVec3::new(8, 5, 8), feet, STAND_HEIGHT));
        assert!(!World::overlaps_player(IVec3::new(8, 3, 8), feet, STAND_HEIGHT));
        assert!(!World::overlaps_player(IVec3::new(10, 4, 8), feet, STAND_HEIGHT));
    }
}
