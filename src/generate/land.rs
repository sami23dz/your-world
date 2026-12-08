//! Recipe 2 land: tall mountains, river valleys, and climates that blend gradually.
//! Every shape comes from smooth weights; only the ground cover and trees are dithered.

use super::{Biome, Column, Generator, smooth};
use crate::noise::{fbm, noise2, unit};
use crate::world::HEIGHT;

impl Generator {
    /// Temperature and moisture, roughly -0.5..0.5.
    pub(super) fn climate(&self, x: f32, z: f32) -> (f32, f32) {
        (fbm(self.salt(101), x / 1700.0, z / 1700.0, 3), fbm(self.salt(102), x / 1200.0, z / 1200.0, 3))
    }

    /// How far this is from the middle of a river, in blocks.
    fn river_distance(&self, x: f32, z: f32) -> f32 {
        let n = |x: f32, z: f32| fbm(self.salt(103), x / 620.0, z / 620.0, 3);
        let here = n(x, z);
        let (gx, gz) = ((n(x + 8.0, z) - here) / 8.0, (n(x, z + 8.0) - here) / 8.0);
        here.abs() / (gx * gx + gz * gz).sqrt().max(0.0004)
    }

    pub(super) fn land_column(&self, x: i32, z: i32) -> Column {
        let (fx, fz) = (x as f32, z as f32);
        let wx = fx + fbm(self.salt(104), fx / 240.0, fz / 240.0, 3) * 70.0;
        let wz = fz + fbm(self.salt(105), fx / 240.0, fz / 240.0, 3) * 70.0;
        let sea = self.sea as f32;
        let (temp, moist) = self.climate(wx, wz);

        let continent = fbm(self.salt(106), wx / 1600.0, wz / 1600.0, 4) + 0.3;
        let rolling = fbm(self.salt(107), wx / 170.0, wz / 170.0, 4);
        let hilly = smooth(-0.1, 0.45, fbm(self.salt(108), wx / 450.0, wz / 450.0, 2));
        let mut h = sea + 5.0 + rolling * 4.0 + hilly * (rolling + 0.35).max(0.0) * self.hills * 1.5;
        h -= smooth(0.36, 0.55, fbm(self.salt(109), wx / 130.0, wz / 130.0, 3)) * (1.0 - hilly) * 13.0;

        let distance = self.river_distance(wx, wz);
        let width = 9.0 + noise2(self.salt(110), wx / 300.0, wz / 300.0) * 4.0;

        // Mountains: sharp ridges that fall away into the river valleys.
        let range = smooth(0.0, 0.38, fbm(self.salt(111), wx / 900.0, wz / 900.0, 3));
        if range > 0.0 {
            let ridge = (1.0 - fbm(self.salt(112), wx / 260.0, wz / 260.0, 4).abs() * 2.4).max(0.0);
            let mut rise = range * range * (0.2 + ridge * ridge * 0.95) * self.mountains * 1.35;
            let step = 24.0;
            let walled = (rise / step).floor() * step + smooth(0.7, 0.86, (rise / step).fract()) * step;
            rise += (walled - rise) * smooth(0.05, 0.4, noise2(self.salt(113), wx / 160.0, wz / 160.0));
            rise += fbm(self.salt(114), fx / 23.0, fz / 23.0, 3) * 6.0 * range;
            h += rise * smooth(width, width + 70.0 + range * 190.0, distance);
        }

        // Dunes grow in as the desert does.
        let dry = smooth(0.04, 0.2, temp) * smooth(0.06, -0.12, moist);
        let wave = 1.0 - noise2(self.salt(115), wx / 24.0, wz / 75.0).abs();
        h += dry * (1.0 - range) * wave * wave * 8.0;

        // The river: a bed below sea level and banks easing up from it.
        if distance < width {
            let deep = 1.0 - (distance / width).powi(2);
            h = h.min(sea - 1.0 - deep * 4.0);
        } else if h > sea + 1.0 {
            h = sea + 1.0 + (h - sea - 1.0) * smooth(width, width + 55.0, distance);
        }

        let shore = smooth(-0.22, 0.05, continent);
        let floor = sea - 24.0 + rolling * 6.0;
        h = floor + (h - floor) * shore;
        let height = (h.round() as i32).clamp(4, HEIGHT - 40);

        // Ragged edges: biomes interleave over a wide band instead of meeting on a line.
        let speckle = |salt: u64| {
            fbm(self.salt(salt), fx / 40.0, fz / 40.0, 2) * 0.08 + (unit(self.salt(salt + 1), x, 0, z) - 0.5) * 0.06
        };
        let (t, m) = (temp + speckle(116), moist + speckle(118));
        let biome = if height < self.sea {
            if distance < width + 2.0 && shore > 0.9 { Biome::River } else { Biome::Ocean }
        } else if range > 0.3 && height > self.sea + 45 {
            Biome::Mountains
        } else if t > 0.1 && m < 0.0 && distance > width + 16.0 + speckle(120) * 120.0 {
            Biome::Desert
        } else if t < -0.05 && m > -0.2 {
            Biome::Pines
        } else if m > 0.15 - self.forest * 0.3 {
            Biome::Forest
        } else {
            Biome::Plains
        };
        Column { height, biome, water: self.sea - 1 }
    }

    /// Where snow starts, lower in cold places.
    pub(super) fn snow_line(&self, x: i32, z: i32) -> i32 {
        let (temp, _) = self.climate(x as f32, z as f32);
        self.sea + 105 + (temp * 90.0) as i32
    }

    /// Dry land by a river with mountains in sight, so a new world opens on a view.
    pub(super) fn scenic_spawn(&self, start: (i32, i32)) -> Option<(i32, i32)> {
        let mut plain = None;
        for i in 0..6000 {
            let (radius, angle) = ((i as f32).sqrt() * 40.0, i as f32 * 2.399_963);
            let x = start.0 + (angle.cos() * radius) as i32;
            let z = start.1 + (angle.sin() * radius) as i32;
            let c = self.land_column(x, z);
            if !matches!(c.biome, Biome::Plains | Biome::Forest) || c.height <= self.sea {
                continue;
            }
            plain = plain.or(Some((x, z)));
            let river = self.river_distance(x as f32, z as f32) < 70.0;
            let peaks = river
                && (0..12).any(|k| {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    let far = self.land_column(x + (a.cos() * 320.0) as i32, z + (a.sin() * 320.0) as i32);
                    far.height > self.sea + 100
                });
            if peaks && c.biome == Biome::Plains {
                return Some((x, z));
            }
        }
        plain
    }
}
