//! Recipe 2 land: tall mountains, river valleys, and climates that blend gradually.
//! Every shape comes from smooth weights; only the ground cover and trees are dithered.

use super::{Biome, Column, Generator, smooth};
use crate::noise::{fbm, hash, noise2, unit};
use crate::world::HEIGHT;

/// Blocks from the start to the pole (north) and the tropics (south).
const LATITUDE: f32 = 12000.0;
/// Moves the coast: lower means more ocean.
const CONTINENT_SHIFT: f32 = -0.14;
/// How many blocks the middle of a continent stands above its coast.
const INLAND_RISE: f32 = 20.0;
/// Oases: one candidate pond per cell of this many blocks.
const OASIS_CELL: i32 = 260;
/// How many blocks a gentle coast lifts the seabed near the shore, making a shallow shelf and a flat beach.
const BEACH_LIFT: f32 = 19.0;

impl Generator {
    /// Temperature and moisture, roughly -0.6..0.6. North (negative z) is cold and south is
    /// hot, mild around the start; coasts are wetter and continent interiors drier.
    pub(super) fn climate(&self, x: f32, z: f32) -> (f32, f32) {
        let latitude = (z / LATITUDE).clamp(-1.0, 1.0) * 0.55;
        let coast = 1.0 - smooth(0.0, 0.6, self.continent(x, z));
        (
            latitude + fbm(self.salt(101), x / 1700.0, z / 1700.0, 3) * 0.7,
            fbm(self.salt(102), x / 1200.0, z / 1200.0, 3) + coast * 0.15 - 0.05,
        )
    }

    fn warp(&self, fx: f32, fz: f32) -> (f32, f32) {
        (
            fx + fbm(self.salt(104), fx / 240.0, fz / 240.0, 3) * 70.0,
            fz + fbm(self.salt(105), fx / 240.0, fz / 240.0, 3) * 70.0,
        )
    }

    /// The world map: how far inland a spot is. Below -0.22 is deep sea, above 0.05 is land.
    /// Continents are about 6,000 blocks across, with small islands out at sea.
    pub(super) fn continent(&self, x: f32, z: f32) -> f32 {
        let big = fbm(self.salt(106), x / 3200.0, z / 3200.0, 4) * 1.5;
        let isles = smooth(0.28, 0.4, fbm(self.salt(121), x / 380.0, z / 380.0, 3)) * 0.32 - 0.2;
        (big + CONTINENT_SHIFT).max(isles)
    }

    /// The broad shape of the land before water cuts it: height, how mountainous it is,
    /// and how much of it is above the continental shelf.
    fn shape(&self, wx: f32, wz: f32, dunes: f32, detail: f32) -> (f32, f32, f32) {
        let sea = self.sea as f32;
        let continent = self.continent(wx, wz);
        let rolling = fbm(self.salt(107), wx / 170.0, wz / 170.0, 4);
        let hilly = smooth(-0.1, 0.45, fbm(self.salt(108), wx / 450.0, wz / 450.0, 2));
        let mut h = sea + 5.0 + rolling * 4.0 + hilly * (rolling + 0.35).max(0.0) * self.hills * 1.5;
        h -= smooth(0.36, 0.55, fbm(self.salt(109), wx / 130.0, wz / 130.0, 3)) * (1.0 - hilly) * 13.0;

        // Mountains: sharp ridges.
        // Ranges stand inland; coasts and islands are low.
        let range = smooth(0.0, 0.38, fbm(self.salt(111), wx / 900.0, wz / 900.0, 3)) * smooth(0.0, 0.3, continent);
        if range > 0.0 {
            let ridge = (1.0 - fbm(self.salt(112), wx / 260.0, wz / 260.0, 4).abs() * 2.4).max(0.0);
            let mut rise = range * range * (0.2 + ridge * ridge * 0.95) * self.mountains * 1.35;
            let step = 24.0;
            let walled = (rise / step).floor() * step + smooth(0.7, 0.86, (rise / step).fract()) * step;
            rise += (walled - rise) * smooth(0.05, 0.4, noise2(self.salt(113), wx / 160.0, wz / 160.0));
            h += rise + detail * 6.0 * range;
        }
        let wave = 1.0 - noise2(self.salt(115), wx / 24.0, wz / 75.0).abs();
        h += dunes * (1.0 - range) * wave * wave * 8.0;

        // Land rises gently toward the middle of a continent, so water always has a way to the sea.
        h += smooth(0.0, 0.5, continent) * INLAND_RISE;
        let shore = smooth(-0.22, 0.05, continent);
        let floor = sea - 24.0 + rolling * 6.0;
        (self.shoreline(wx, wz, continent, floor + (h - floor) * shore), range, shore)
    }

    /// Shapes the coast. Left alone, the ground drops 25 blocks within about 50 blocks of the
    /// coast, so the sand is 3 blocks wide. Near the coast, everything below about 6 above
    /// the sea is lifted, the lowest most: that makes a shallow shelf offshore and stretches
    /// the band around sea level into a long gentle beach. Some coasts stay steep cliffs.
    fn shoreline(&self, wx: f32, wz: f32, continent: f32, height: f32) -> f32 {
        let near = smooth(-0.19, -0.10, continent) * (1.0 - smooth(0.10, 0.35, continent));
        if near <= 0.0 {
            return height;
        }
        let cliffs = smooth(0.4, 0.62, fbm(self.salt(180), wx / 800.0, wz / 800.0, 2));
        let lift = BEACH_LIFT * near * (1.0 - cliffs * 0.9);
        let above = smooth(-24.0, 6.0, height - self.sea as f32);
        height + lift * (1.0 - above)
    }

    /// The oasis pond reaching a block: the water surface height, the distance from the pond's
    /// middle and the pond's radius. Ponds only sit in deep desert, a few per hundred thousand blocks.
    fn oasis_near(&self, x: i32, z: i32) -> Option<(i32, f32, f32)> {
        let (cx, cz) = (x.div_euclid(OASIS_CELL), z.div_euclid(OASIS_CELL));
        for gz in cz - 1..=cz + 1 {
            for gx in cx - 1..=cx + 1 {
                let h = hash(self.salt(170), gx, 0, gz);
                if unit(h, 1, 0, 0) > 0.6 {
                    continue;
                }
                let px = gx * OASIS_CELL + (unit(h, 2, 0, 0) * OASIS_CELL as f32) as i32;
                let pz = gz * OASIS_CELL + (unit(h, 3, 0, 0) * OASIS_CELL as f32) as i32;
                let d = (((x - px) as f32).powi(2) + ((z - pz) as f32).powi(2)).sqrt();
                let pond = 6.5 + unit(h, 4, 0, 0) * 3.5;
                if d > pond + 12.0 {
                    continue;
                }
                let (wx, wz) = self.warp(px as f32, pz as f32);
                let (t, m) = self.climate(wx, wz);
                let level = self.ground(px as f32, pz as f32).round() as i32;
                if t > 0.14 && m < -0.06 && level >= self.sea + 3 {
                    return Some((level, d, pond));
                }
            }
        }
        None
    }

    /// The broad height at a block, which rivers follow downhill.
    pub(super) fn ground(&self, x: f32, z: f32) -> f32 {
        let (wx, wz) = self.warp(x, z);
        self.shape(wx, wz, 0.0, 0.0).0
    }

    pub(super) fn land_column(&self, x: i32, z: i32) -> Column {
        let (fx, fz) = (x as f32, z as f32);
        let (wx, wz) = self.warp(fx, fz);
        let (temp, moist) = self.climate(wx, wz);
        // Dunes grow in as the desert does.
        let dunes = smooth(0.04, 0.2, temp) * smooth(0.06, -0.12, moist);
        let (h, range, shore) = self.shape(wx, wz, dunes, fbm(self.salt(114), fx / 23.0, fz / 23.0, 3));
        let river = self.river(x, z, h);
        let height = (river.height.round() as i32).clamp(4, HEIGHT - 40);
        let water = river.level.unwrap_or(self.sea - 1).max(self.sea - 1);
        // An oasis: a bowl of water, a level shore, then the dunes again.
        let oasis = self.oasis_near(x, z);
        let (height, water) = match oasis {
            Some((level, d, pond)) if d < pond => (level - 3 + ((d / pond).powi(3) * 3.0).round() as i32, level - 1),
            Some((level, d, pond)) => {
                let flat = height.clamp(level, (level as f32 + 1.0 + (d - pond) * 0.5).ceil() as i32) as f32;
                let back = smooth(pond + 6.0, pond + 12.0, d);
                ((flat + (height as f32 - flat) * back).round() as i32, water)
            }
            None => (height, water),
        };

        // Ragged edges: biomes interleave over a wide band instead of meeting on a line.
        let speckle = |salt: u64| {
            fbm(self.salt(salt), fx / 40.0, fz / 40.0, 2) * 0.08 + (unit(self.salt(salt + 1), x, 0, z) - 0.5) * 0.06
        };
        let (t, m) = (temp + speckle(116), moist + speckle(118));
        let biome = if river.wet && height < water && (height >= self.sea || shore > 0.9) {
            Biome::River
        } else if height < self.sea {
            Biome::Ocean
        } else if range > 0.3 && height > self.sea + 45 {
            Biome::Mountains
        } else if t > 0.1 && m < 0.0 && river.away > 16.0 + speckle(120) * 120.0 {
            Biome::Desert
        } else if t > 0.18 && m > 0.2 {
            Biome::Jungle
        } else if t > 0.18 && m > -0.08 {
            Biome::Savanna
        } else if t < -0.05 && m > -0.2 {
            Biome::Pines
        } else if m > 0.15 - self.forest * 0.3 {
            Biome::Forest
        } else {
            Biome::Plains
        };
        let biome = match oasis {
            Some((_, d, pond)) if biome == Biome::Desert && d < pond + 9.0 => Biome::Oasis,
            _ => biome,
        };
        Column { height, biome, water }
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
            let river = self.river(x, z, self.ground(x as f32, z as f32)).away < 60.0;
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
