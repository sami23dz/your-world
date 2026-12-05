//! Small deterministic noise, so a seed gives the same world on every device.

pub fn hash(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    for v in [x, y, z] {
        h = (h ^ v as u32 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 29;
    }
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 32)
}

/// 0..1
pub fn unit(seed: u64, x: i32, y: i32, z: i32) -> f32 {
    (hash(seed, x, y, z) >> 40) as f32 / (1u64 << 24) as f32
}

fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth value noise, -1..1.
pub fn noise2(seed: u64, x: f32, z: f32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (tx, tz) = (fade(x - ix), fade(z - iz));
    let (ix, iz) = (ix as i32, iz as i32);
    let v = |dx, dz| unit(seed, ix + dx, 0, iz + dz);
    lerp(lerp(v(0, 0), v(1, 0), tx), lerp(v(0, 1), v(1, 1), tx), tz) * 2.0 - 1.0
}

pub fn noise3(seed: u64, x: f32, y: f32, z: f32) -> f32 {
    let (ix, iy, iz) = (x.floor(), y.floor(), z.floor());
    let (tx, ty, tz) = (fade(x - ix), fade(y - iy), fade(z - iz));
    let (ix, iy, iz) = (ix as i32, iy as i32, iz as i32);
    let v = |dx, dy, dz| unit(seed, ix + dx, iy + dy, iz + dz);
    let layer = |dz| {
        lerp(lerp(v(0, 0, dz), v(1, 0, dz), tx), lerp(v(0, 1, dz), v(1, 1, dz), tx), ty)
    };
    lerp(layer(0), layer(1), tz) * 2.0 - 1.0
}

/// Several octaves of detail, roughly -1..1.
pub fn fbm(seed: u64, x: f32, z: f32, octaves: u32) -> f32 {
    let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..octaves {
        // Offset each octave so their grids never line up.
        let shift = i as f32 * 37.7;
        sum += noise2(seed.wrapping_add(i as u64), x * frequency + shift, z * frequency - shift) * amplitude;
        total += amplitude;
        amplitude *= 0.5;
        frequency *= 2.03;
    }
    sum / total
}
