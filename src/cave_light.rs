//! Soft light in caves: a warm glow around the player that fades in as they go
//! underground and falls off with distance, so nearby walls can be read and the dark
//! farther away still gives depth. The light itself is in `blocks.wesl`; this only says
//! how strong it is.

use bevy::prelude::*;

use crate::material::BlockMaterial;
use crate::player::Player;
use crate::stream::Terrain;

/// How far the glow reaches, in blocks.
pub const REACH: f32 = 14.0;
/// How bright it is when fully underground.
pub const STRENGTH: f32 = 0.9;
/// Where the glow starts and where it is complete, in blocks below the surface.
const FADE_IN: (f32, f32) = (3.0, 12.0);

/// The `lamp` uniform for a glow of `amount`, 0 (none) to 1 (fully underground).
pub fn lamp(amount: f32) -> Vec4 {
    Vec4::new(STRENGTH * amount, REACH, 0.0, 0.0)
}

/// 0 at the surface, 1 well underground.
pub fn underground(depth: f32) -> f32 {
    let t = ((depth - FADE_IN.0) / (FADE_IN.1 - FADE_IN.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Moves `shown` toward `target`, so walking into a cave fades the glow in over a moment.
pub fn ease(shown: f32, target: f32, dt: f32) -> f32 {
    shown + (target - shown) * (1.0 - (-dt * 2.5).exp())
}

pub fn update_glow(
    time: Res<Time>,
    terrain: Res<Terrain>,
    player: Single<&Player>,
    mut materials: ResMut<Assets<BlockMaterial>>,
    mut shown: Local<f32>,
) {
    let eye = player.feet() + Vec3::Y * 1.6;
    let surface = terrain.generator.column(eye.x.floor() as i32, eye.z.floor() as i32).height as f32;
    *shown = ease(*shown, underground(surface - eye.y), time.delta_secs().min(0.1));
    let want = lamp(*shown);
    if materials.iter().all(|(_, m)| (m.lamp.x - want.x).abs() < 0.005) {
        return;
    }
    for (_, material) in materials.iter_mut() {
        material.lamp = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_comes_in_with_depth() {
        assert_eq!(underground(-5.0), 0.0, "above the ground there is none");
        assert_eq!(underground(0.0), 0.0);
        assert_eq!(underground(FADE_IN.1), 1.0);
        assert_eq!(underground(80.0), 1.0);
        let mut last = 0.0;
        for d in 0..14 {
            let now = underground(d as f32);
            assert!(now >= last, "depth {d}");
            last = now;
        }
    }

    #[test]
    fn the_glow_fades_in_rather_than_jumping() {
        let mut shown = 0.0;
        let mut steps = 0;
        while shown < 0.9 {
            shown = ease(shown, 1.0, 1.0 / 60.0);
            steps += 1;
            assert!(steps < 600);
        }
        assert!(steps > 30, "takes about a second, took {steps} frames");
        assert!(ease(1.0, 1.0, 0.016) == 1.0);
    }

    #[test]
    fn no_glow_means_the_old_look() {
        assert_eq!(lamp(0.0).x, 0.0);
        assert_eq!(lamp(1.0).x, STRENGTH);
        assert_eq!(lamp(1.0).y, REACH);
    }
}
