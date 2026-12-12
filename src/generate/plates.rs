//! Tectonic plates. The world is cut into drifting plates (a bent Voronoi map). Where two plates
//! move toward each other a long mountain range rises along the border; where they slide past
//! or pull apart the land stays low. That is why real mountains come as a few long ranges
//! instead of blobs scattered everywhere.

use super::{Generator, smooth};
use crate::noise::{fbm, hash, unit};

/// Blocks between plate centres: a plate is about as big as a continent.
const PLATE: f32 = 6000.0;

impl Generator {
    /// How strongly a range rises here, 0 away from collisions to 1 on the crest of a range.
    /// `wx` and `wz` are the already lightly warped coordinates.
    pub(super) fn orogen(&self, wx: f32, wz: f32) -> f32 {
        // Bend the borders a lot, so ranges snake instead of running straight.
        let px = wx + fbm(self.salt(190), wx / 2600.0, wz / 2600.0, 3) * 1100.0;
        let pz = wz + fbm(self.salt(191), wx / 2600.0, wz / 2600.0, 3) * 1100.0;
        let (cx, cz) = ((px / PLATE).floor() as i32, (pz / PLATE).floor() as i32);

        // The two nearest plate centres, with the way each plate drifts.
        let mut near = [(f32::MAX, 0.0, 0.0, 0.0, 0.0); 2];
        for gz in cz - 1..=cz + 1 {
            for gx in cx - 1..=cx + 1 {
                let h = hash(self.salt(192), gx, 0, gz);
                let (sx, sz) = ((gx as f32 + 0.15 + unit(h, 1, 0, 0) * 0.7) * PLATE, (gz as f32 + 0.15 + unit(h, 2, 0, 0) * 0.7) * PLATE);
                let (angle, speed) = (unit(h, 3, 0, 0) * std::f32::consts::TAU, 0.4 + unit(h, 4, 0, 0) * 0.6);
                let d = ((px - sx).powi(2) + (pz - sz).powi(2)).sqrt();
                let entry = (d, sx, sz, angle.cos() * speed, angle.sin() * speed);
                if d < near[0].0 {
                    near[1] = near[0];
                    near[0] = entry;
                } else if d < near[1].0 {
                    near[1] = entry;
                }
            }
        }
        let [(d1, x1, z1, vx1, vz1), (d2, x2, z2, vx2, vz2)] = near;
        let apart = ((x2 - x1).powi(2) + (z2 - z1).powi(2)).sqrt().max(1.0);
        // Distance to the border between the two plates, and how fast they close on each other.
        let border = (d2 * d2 - d1 * d1) / (2.0 * apart);
        let closing = ((vx1 - vx2) * (x2 - x1) + (vz1 - vz2) * (z2 - z1)) / apart;

        let push = smooth(0.0, 0.6, closing);
        let width = 750.0 + push * 1050.0;
        let belt = 1.0 - smooth(0.0, width, border);
        // Ranges have gaps and passes along their length.
        let along = smooth(-0.55, 0.05, fbm(self.salt(193), px / 1300.0, pz / 1300.0, 2));
        belt * push * along
    }
}
