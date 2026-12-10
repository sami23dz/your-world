//! Rivers that really run downhill. A spring in the high land follows the lowest way down a
//! coarse grid until it reaches the sea; where it runs into a hollow it pools there and
//! cuts out through the lowest rim. A river is a pure function of its spring, and springs
//! on the same ground share their way down, so rivers join and chunk order never matters.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::{Arc, Mutex, RwLock};

use bevy::math::{IVec2, Vec2};

use super::{Generator, smooth};
use crate::noise::{fbm, noise2, unit};

/// Blocks between the points a river can pass through.
const STEP: i32 = 24;
/// One possible spring per square of this side.
const SPRINGS: i32 = 384;
/// Longest river, in steps.
const LENGTH: usize = 400;
/// Most cells the search for a way out of a hollow looks at.
const ESCAPE: usize = 3000;
/// Squares of land that remember which river pieces are near them.
const REGION: i32 = 256;
/// Farthest a river changes the land from its middle.
const REACH: f32 = 120.0;
/// A drop this tall between two points is a waterfall, not a slope.
const FALL: f32 = 5.0;

#[derive(Clone, Copy)]
struct Node {
    at: Vec2,
    level: f32,
    width: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Piece {
    from: Node,
    to: Node,
}

/// Rivers already traced, shared by every copy of a generator.
#[derive(Default)]
pub(super) struct Rivers {
    paths: Mutex<HashMap<IVec2, Arc<Vec<Node>>>>,
    regions: RwLock<HashMap<IVec2, Arc<Vec<Piece>>>>,
}

/// What the rivers make of one column.
pub(super) struct Water {
    pub height: f32,
    /// River surface above this column, or beside it (at or below the ground).
    pub level: Option<i32>,
    pub wet: bool,
    /// Distance past the nearest river's edge, in blocks.
    pub away: f32,
}

impl Generator {
    /// Follows one spring down to the sea.
    fn trace(&self, cell: IVec2) -> Vec<Node> {
        let salt = self.salt(130);
        let jitter = |n| (unit(salt, cell.x, n, cell.y) * SPRINGS as f32) as i32;
        let start = (cell * SPRINGS + IVec2::new(jitter(0), jitter(1))).div_euclid(IVec2::splat(STEP));
        let sea = (self.sea - 1) as f32;
        let height = |p: IVec2| self.ground((p.x * STEP) as f32, (p.y * STEP) as f32);
        let (mut at, mut h) = (start, height(start));
        if h < self.sea as f32 + 30.0 {
            return Vec::new();
        }
        let mut level = h - 3.0;
        let mut nodes: Vec<Node> = Vec::new();
        let push = |nodes: &mut Vec<Node>, p: IVec2, level: f32, pool: bool| {
            let width = (1.6 + nodes.len() as f32 * 0.11).min(12.0) * if pool { 2.4 } else { 1.0 };
            nodes.push(Node { at: (p * STEP).as_vec2(), level: level.floor(), width });
        };
        push(&mut nodes, at, level, false);
        while nodes.len() < LENGTH && h > sea {
            let around = (-1..=1).flat_map(|z| (-1..=1).map(move |x| IVec2::new(x, z))).filter(|&d| d != IVec2::ZERO);
            let next = around.map(|d| (at + d, height(at + d))).min_by(|a, b| a.1.total_cmp(&b.1));
            match next {
                Some((p, low)) if low < h => {
                    (at, h) = (p, low);
                    level = level.min(h - 3.0).max(sea);
                    push(&mut nodes, at, level, false);
                }
                _ => {
                    let way = escape(at, h, &height);
                    if let Some(node) = nodes.last_mut() {
                        node.width *= 2.4;
                    }
                    let Some(way) = way else { break };
                    for p in way {
                        (at, h) = (p, height(p));
                        level = level.min(h - 3.0).max(sea);
                        push(&mut nodes, at, level, false);
                    }
                }
            }
        }
        self.soften(nodes)
    }

    /// Takes the grid out of a path: each point wanders a little (the same for every river
    /// through it) and then leans towards its neighbors.
    fn soften(&self, mut nodes: Vec<Node>) -> Vec<Node> {
        let salt = self.salt(133);
        for node in &mut nodes {
            let (x, z) = (node.at.x as i32, node.at.y as i32);
            node.at += (Vec2::new(unit(salt, x, 0, z), unit(salt, x, 1, z)) - 0.5) * STEP as f32 * 0.7;
        }
        let before: Vec<Vec2> = nodes.iter().map(|n| n.at).collect();
        for i in 1..before.len().saturating_sub(1) {
            nodes[i].at = (before[i - 1] + before[i] * 2.0 + before[i + 1]) / 4.0;
        }
        // The path has moved, so set the water by the land it really crosses now: otherwise
        // it could hang high over a valley and need walls to hold it.
        let mut level = f32::MAX;
        for node in &mut nodes {
            let here = node.at - self.meander(node.at);
            let low = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                .map(|d| {
                    let p = here + d * (node.width + 4.0);
                    self.ground(p.x, p.y)
                })
                .into_iter()
                .fold(f32::MAX, f32::min);
            level = level.min(node.level).min((low - 1.0).floor()).max((self.sea - 1) as f32);
            node.level = level;
        }
        nodes
    }

    /// How far the river bends away from its path here.
    fn meander(&self, p: Vec2) -> Vec2 {
        let bend = |salt| fbm(self.salt(salt), p.x / 64.0, p.y / 64.0, 2) * 28.0;
        Vec2::new(bend(131), bend(132))
    }

    fn path(&self, cell: IVec2) -> Arc<Vec<Node>> {
        if let Some(path) = self.rivers.paths.lock().unwrap().get(&cell) {
            return path.clone();
        }
        let path = Arc::new(self.trace(cell));
        self.rivers.paths.lock().unwrap().entry(cell).or_insert(path).clone()
    }

    /// Every piece of river that can touch one region.
    fn pieces(&self, region: IVec2) -> Arc<Vec<Piece>> {
        if let Some(found) = self.rivers.regions.read().unwrap().get(&region) {
            return found.clone();
        }
        let low = (region * REGION).as_vec2() - REACH;
        let high = low + REGION as f32 + 2.0 * REACH;
        // How far a spring can be and still reach here.
        let far = (LENGTH as i32 * STEP) * 3 / 4;
        let first = (region * REGION - far).div_euclid(IVec2::splat(SPRINGS));
        let last = (region * REGION + REGION + far).div_euclid(IVec2::splat(SPRINGS));
        let mut found = Vec::new();
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                for pair in self.path(IVec2::new(x, z)).windows(2) {
                    let (a, b) = (pair[0].at, pair[1].at);
                    if a.max(b).cmpge(low).all() && a.min(b).cmple(high).all() {
                        found.push(Piece { from: pair[0], to: pair[1] });
                    }
                }
            }
        }
        let mut regions = self.rivers.regions.write().unwrap();
        if regions.len() > 4096 {
            regions.clear();
        }
        regions.entry(region).or_insert(Arc::new(found)).clone()
    }

    #[cfg(test)]
    pub(super) fn river_levels(&self, cell: IVec2) -> Vec<i32> {
        self.path(cell).iter().map(|n| n.level as i32).collect()
    }

    /// Cuts the rivers into ground of height `h` at one column.
    pub(super) fn river(&self, x: i32, z: i32, h: f32) -> Water {
        let (fx, fz) = (x as f32, z as f32);
        // Bend the straight pieces into meanders.
        let p = Vec2::new(fx, fz) + self.meander(Vec2::new(fx, fz));
        let sea = (self.sea - 1) as f32;
        let region = IVec2::new((p.x.floor() as i32).div_euclid(REGION), (p.y.floor() as i32).div_euclid(REGION));
        let (mut ground, mut bank) = (h, f32::MIN);
        // The surface and bed of the lowest river over this column.
        let mut wet: Option<(f32, f32)> = None;
        let mut beside: Option<f32> = None;
        let mut away = f32::MAX;
        // The lowest water running close by.
        let mut under = f32::MAX;
        // Rough edges for lips and rocks.
        let (jag, crag) = (noise2(self.salt(134), fx / 5.0, fz / 5.0), noise2(self.salt(135), fx / 9.0, fz / 9.0));
        for piece in self.pieces(region).iter() {
            let (a, b) = (piece.from, piece.to);
            let along = b.at - a.at;
            let t = ((p - a.at).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            let distance = p.distance(a.at + along * t);
            let mut width = a.width + (b.width - a.width) * t;
            let drop = a.level - b.level;
            let falls = drop >= FALL;
            let mut level = (a.level + (b.level - a.level) * t).round();
            // A fall steps down in up to three tiers, each lip a ragged horseshoe.
            let (mut past, mut curtain, mut plunge) = (0.0, None, 0.0);
            if falls {
                let length = along.length();
                let tiers = (drop / 16.0).ceil().min(3.0);
                let spacing = length * 0.42 / tiers;
                past = t * length - length * 0.18 + (1.0 - (distance / width).min(1.0).powi(2)) * 3.0 + jag * 3.0;
                let done = if past < 0.0 { 0.0 } else { ((past / spacing).floor() + 1.0).min(tiers) };
                let step = |k: f32| (a.level - drop * k / tiers).round();
                level = step(done);
                if done > 0.0 {
                    let below = past - (done - 1.0) * spacing;
                    if below < 1.8 + jag * 1.4 {
                        // The falling sheet, uneven across.
                        curtain = Some(step(done - 1.0));
                        width = width.max(2.5) * (1.05 + crag * 0.3);
                    } else if below < 9.0 {
                        // The pool it digs underneath.
                        width *= 1.35;
                        plunge = 2.0;
                    }
                }
            }
            let edge = distance - width;
            away = away.min(edge);
            if edge > REACH - 30.0 {
                continue;
            }
            if edge < 5.0 {
                under = under.min(level);
            }
            if edge <= 0.0 {
                let depth = 1.0 + plunge + 3.0 * (1.0 - (distance / width).powi(2)) * (width / 6.0).min(1.0);
                let (surface, bed) = match curtain {
                    Some(above) => (above, level - 3.0),
                    None => (level, level - depth.round()),
                };
                if wet.is_none_or(|(s, b)| surface < s || (surface == s && bed < b)) {
                    wet = Some((surface, bed));
                }
            } else {
                // Valley walls: the higher the land above the water, the wider the slope.
                let slope = (8.0 + (h - level).max(0.0) * 1.1).min(REACH - 32.0);
                // Broken rock, not a smooth cut.
                let broken = (edge + crag * 6.0 + jag * 4.0).max(0.0);
                if edge < slope && h > level + 1.0 {
                    ground = ground.min(level + 1.0 + (h - level - 1.0) * smooth(0.0, slope, broken));
                }
                if h >= sea && level > sea && edge < 22.0 {
                    // Where the land is lower than the water it rises to hold it, as a rocky
                    // shoulder that eases away, never as a thin wall.
                    let ease = (edge - 2.5).max(0.0);
                    let rough = if ease > 0.0 { crag * 3.0 + jag * 1.5 } else { 0.0 };
                    let mut rise = level + 1.0 - ease * 0.9 + rough;
                    // Short rocky flanks hug the falling water, nothing taller than needed.
                    if falls && past > 0.0 && edge < 5.0 {
                        rise = rise.max(a.level + 1.0 - past * 2.2 - edge * 2.5 + crag * 4.0 + jag * 2.0);
                    }
                    // Only the very edge may be built up far; farther out the shoulder
                    // stays close to the land, so no cliff appears where it ends.
                    let most = if ease > 0.0 { h + (14.0 - ease * 0.75).max(0.0) } else { f32::MAX };
                    bank = bank.max(rise.min(most));
                    if edge < 3.0 {
                        beside = Some(beside.map_or(level, |w: f32| w.min(level)));
                    }
                }
            }
        }
        match wet {
            // Another river's valley must not dig out from under this one, or its water would
            // stand as a wall in the air.
            Some((level, bed)) => Water { height: h.min(bed), level: Some(level as i32), wet: true, away },
            // Beside a drop, rock is not piled high to hold the upper water: it just falls.
            None => Water { height: ground.max(bank.min(under + 6.0)), level: beside.map(|l| l as i32), wet: false, away },
        }
    }
}

/// The lowest way out of a hollow: spreads over the lowest ground first until it finds
/// somewhere below the bottom of the hollow.
fn escape(from: IVec2, floor: f32, height: &impl Fn(IVec2) -> f32) -> Option<Vec<IVec2>> {
    let key = |h: f32| (h * 64.0) as i64;
    let mut open = BinaryHeap::from([Reverse((key(floor), from.x, from.y))]);
    let mut came = HashMap::from([(from, from)]);
    for _ in 0..ESCAPE {
        let Reverse((h, x, z)) = open.pop()?;
        let at = IVec2::new(x, z);
        if h < key(floor) {
            let mut way = vec![at];
            let mut back = came[&at];
            while back != from {
                way.push(back);
                back = came[&back];
            }
            way.reverse();
            return Some(way);
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = at + IVec2::new(dx, dz);
            came.entry(next).or_insert_with(|| {
                open.push(Reverse((key(height(next)), next.x, next.y)));
                at
            });
        }
    }
    None
}
