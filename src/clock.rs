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
        Clock { time: time.rem_euclid(1.0), day_length: day_length.clamp(10.0, 86_400.0) }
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
    fn a_full_day_takes_the_day_length() {
        let mut clock = Clock::new(0.0, 600.0);
        for _ in 0..6000 {
            clock.advance(0.1);
        }
        assert!(clock.time < 0.001 || clock.time > 0.999, "{}", clock.time);
        clock.advance(300.0);
        assert!((clock.time - 0.5).abs() < 0.001);
    }
}
