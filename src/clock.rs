//! The time of day: sun, sky color and how bright the world is.

use bevy::prelude::*;

use crate::material::BlockMaterial;

const DAY: [f32; 3] = [0.55, 0.77, 0.97];
const NIGHT: [f32; 3] = [0.02, 0.03, 0.09];
const DUSK: [f32; 3] = [0.95, 0.52, 0.32];

/// Where the sun is in its daily loop: 0 is midnight, 0.25 sunrise, 0.5 noon, 0.75 sunset.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub time: f32,
    /// Seconds from one sunrise to the next.
    pub day_length: f32,
}

pub const START_TIME: f32 = 0.3;

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Clock {
    pub fn new(time: f32, day_length: f32) -> Self {
        // A damaged save or a bad value must not leave the sky stuck on NaN for good.
        let time = if time.is_finite() { time.rem_euclid(1.0) } else { START_TIME };
        let day_length = if day_length.is_finite() { day_length.clamp(10.0, 86_400.0) } else { 600.0 };
        Clock { time, day_length }
    }

    pub fn advance(&mut self, seconds: f32) {
        self.time = (self.time + seconds / self.day_length).rem_euclid(1.0);
    }

    /// Height of the sun: 1 at noon, -1 at midnight.
    pub fn sun(&self) -> f32 {
        ((self.time - 0.25) * std::f32::consts::TAU).sin()
    }

    /// 0 in the dark of night, 1 in full day.
    pub fn daylight(&self) -> f32 {
        smooth(-0.12, 0.28, self.sun())
    }

    /// Sky and distance haze, with a warm tint around sunrise and sunset.
    pub fn sky(&self) -> [f32; 3] {
        let day = self.daylight();
        let low = (1.0 - (self.sun() / 0.25).abs().min(1.0)).powi(2) * 0.45;
        std::array::from_fn(|i| {
            let base = NIGHT[i] + (DAY[i] - NIGHT[i]) * day;
            base + (DUSK[i] - base) * low
        })
    }
}

impl Clock {
    /// Unit vector to the sun (x east, y up). The moon is on the opposite side.
    pub fn sun_dir(&self) -> Vec3 {
        let a = (self.time - 0.25) * std::f32::consts::TAU;
        Vec3::new(a.cos(), a.sin(), 0.3).normalize()
    }

    /// How strongly haze glows toward the sun: strongest at sunrise and sunset.
    pub fn glow(&self) -> f32 {
        let s = self.sun();
        smooth(-0.15, 0.02, s) * (1.0 - smooth(0.0, 0.7, s))
    }

    /// Colour of the haze on the sun's side of the sky.
    pub fn warm(&self) -> [f32; 3] {
        let h = smooth(0.0, 0.6, self.sun());
        [1.0, 0.62 + 0.33 * h, 0.38 + 0.47 * h]
    }

    /// Low morning and evening mist, thickest when the sun is near the horizon.
    pub fn mist(&self) -> f32 {
        let s = self.sun();
        0.1 + 0.5 * smooth(-0.05, 0.05, s) * (1.0 - smooth(0.05, 0.45, s))
    }

    /// Colour of the sky straight overhead.
    pub fn zenith(&self) -> [f32; 3] {
        const DAY: [f32; 3] = [0.16, 0.40, 0.84];
        const NIGHT: [f32; 3] = [0.004, 0.008, 0.03];
        const DUSK: [f32; 3] = [0.30, 0.28, 0.52];
        let day = self.daylight();
        let low = (1.0 - (self.sun() / 0.25).abs().min(1.0)).powi(2) * 0.5;
        std::array::from_fn(|i| {
            let base = NIGHT[i] + (DAY[i] - NIGHT[i]) * day;
            base + (DUSK[i] - base) * low
        })
    }

    /// `sun` uniform of the shaders: direction and glow.
    pub fn sun_uniform(&self) -> Vec4 {
        self.sun_dir().extend(self.glow())
    }

    /// `warm` uniform of the shaders: sun-side haze colour and mist amount.
    pub fn warm_uniform(&self) -> LinearRgba {
        let [r, g, b] = self.warm();
        LinearRgba::new(r, g, b, self.mist())
    }
}

/// Moves the clock and repaints the sky and the blocks when it has changed enough to see.
pub fn tick_clock(
    time: Res<Time>,
    mut clock: ResMut<Clock>,
    mut clear: ResMut<ClearColor>,
    mut materials: ResMut<Assets<BlockMaterial>>,
    mut painted: Local<Option<Clock>>,
) {
    clock.advance(time.delta_secs().min(0.1));
    // A tenth of a second of day change is far below what the eye can tell apart.
    let stale = painted.is_none_or(|p| p.day_length != clock.day_length || {
        let moved = (clock.time - p.time).rem_euclid(1.0);
        moved.min(1.0 - moved) * clock.day_length >= 0.25
    });
    if !stale {
        return;
    }
    *painted = Some(*clock);
    let [r, g, b] = clock.sky();
    clear.0 = Color::srgb(r, g, b);
    let sky = Color::srgb(r, g, b).to_linear();
    let daylight = clock.daylight();
    for (_, material) in materials.iter_mut() {
        material.sky = sky;
        material.sun = clock.sun_uniform();
        material.warm = clock.warm_uniform();
        material.range.w = daylight;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: f32) -> Clock {
        Clock::new(time, 600.0)
    }

    #[test]
    fn noon_is_bright_and_midnight_is_dark() {
        assert!(at(0.5).daylight() > 0.99);
        assert!(at(0.0).daylight() < 0.01);
        assert!(at(0.5).sky()[2] > 0.9);
        assert!(at(0.0).sky()[2] < 0.15);
        assert!(at(START_TIME).daylight() > 0.2, "the world starts in the morning");
    }

    #[test]
    fn sunrise_and_sunset_are_warm() {
        for t in [0.25, 0.75] {
            let [r, _, b] = at(t).sky();
            assert!(r > b, "dusk should be reddish at {t}: {r} {b}");
        }
    }

    #[test]
    fn sun_rises_in_the_east_and_glows_at_the_horizon() {
        assert!(at(0.5).sun_dir().y > 0.9);
        assert!(at(0.0).sun_dir().y < -0.9);
        assert!(at(0.27).sun_dir().x > 0.5, "sunrise is in the east");
        assert!(at(0.73).sun_dir().x < -0.5, "sunset is in the west");
        assert!(at(0.27).glow() > 0.5);
        assert!(at(0.5).glow() < 0.05);
        assert!(at(0.0).glow() < 0.05);
        assert!(at(0.27).mist() > at(0.5).mist());
    }

    #[test]
    fn a_full_day_takes_the_day_length() {
        let mut clock = Clock::new(0.0, 600.0);
        for _ in 0..6000 {
            clock.advance(0.1);
        }
        assert!(clock.time < 0.001 || clock.time > 0.999, "{}", clock.time);
        clock.advance(300.0);
        assert!((clock.time - 0.5).abs() < 0.001);
    }

    #[test]
    fn nonsense_values_give_a_normal_clock() {
        let mut clock = Clock::new(f32::NAN, f32::INFINITY);
        clock.advance(10.0);
        assert!(clock.time.is_finite() && clock.sun().is_finite() && clock.day_length == 600.0);
        assert!(Clock::new(f32::NEG_INFINITY, 600.0).time.is_finite());
    }
}
