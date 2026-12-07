//! The sun as a light, and how much of the lighting the device can afford.

use bevy::{
    core_pipeline::prepass::{DepthPrepass, NormalPrepass},
    pbr::ScreenSpaceAmbientOcclusion,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    prelude::*,
};

use crate::clock::Clock;

/// How good the lighting is. Phones that cannot keep up are stepped down automatically.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quality {
    /// 0 no real-time shadows, 1 shadows near the player, 2 farther and sharper.
    pub shadows: u8,
}

pub const MAX_SHADOWS: u8 = 2;

/// Flip to true to try screen-space AO on the High level.
const SSAO_READY: bool = false;

impl Default for Quality {
    fn default() -> Self {
        // Phones start without shadows and are given them when they run smoothly.
        Quality { shadows: if cfg!(target_os = "android") { 0 } else { 1 } }
    }
}

impl Quality {
    pub fn name(&self) -> &'static str {
        ["off", "medium", "high"][self.shadows as usize]
    }

    /// Screen-space AO, the costliest effect, would only be on the top level.
    /// It stays off until its depth pass stops leaving sky-coloured slivers along
    /// the edges of leaf blocks (seen on a software renderer; unchecked on a real GPU).
    pub fn ssao(&self) -> bool {
        SSAO_READY && self.shadows >= 2
    }

    fn map_size(&self) -> usize {
        if self.shadows >= 2 { 2048 } else { 1024 }
    }

    fn cascades(&self) -> bevy::light::CascadeShadowConfig {
        let (count, far, first) = if self.shadows >= 2 { (3, 150.0, 24.0) } else { (2, 56.0, 16.0) };
        CascadeShadowConfigBuilder {
            num_cascades: count,
            minimum_distance: 0.1,
            maximum_distance: far,
            first_cascade_far_bound: first,
            overlap_proportion: 0.2,
        }
        .build()
    }
}

#[derive(Component)]
pub struct Sun;

pub fn spawn(mut commands: Commands, clock: Res<Clock>, quality: Res<Quality>) {
    commands.spawn((
        Sun,
        DirectionalLight { illuminance: 1000.0, shadow_maps_enabled: false, ..default() },
        quality.cascades(),
        Transform::default().looking_to(-clock.sun_dir(), Vec3::Y),
    ));
}

/// Points the sun light where the sun is and applies the quality level.
pub fn update(
    clock: Res<Clock>,
    quality: Res<Quality>,
    mut applied: Local<Option<Quality>>,
    mut size: ResMut<DirectionalLightShadowMap>,
    mut sun: Single<(&mut Transform, &mut DirectionalLight, &mut bevy::light::CascadeShadowConfig), With<Sun>>,
) {
    let (transform, light, cascades) = &mut *sun;
    let dir = clock.sun_dir();
    transform.look_to(-dir, Vec3::Y);
    // No shadows from a sun that is at or below the horizon.
    let on = quality.shadows > 0 && dir.y > 0.12;
    if light.shadow_maps_enabled != on {
        light.shadow_maps_enabled = on;
    }
    if *applied != Some(*quality) {
        **cascades = quality.cascades();
        if size.size != quality.map_size() {
            size.size = quality.map_size();
        }
        *applied = Some(*quality);
    }
}

/// Screen-space AO needs a depth and normal pass, so the camera only gets them on High.
pub fn apply_ssao(
    mut commands: Commands,
    quality: Res<Quality>,
    camera: Single<(Entity, Has<ScreenSpaceAmbientOcclusion>), With<Camera3d>>,
) {
    let (entity, has) = *camera;
    let ssao_on = quality.ssao();
    if ssao_on && !has {
        // AO cannot work with MSAA.
        commands.entity(entity).insert((
            DepthPrepass,
            NormalPrepass,
            ScreenSpaceAmbientOcclusion { radius: 0.5, ..default() },
            Msaa::Off,
        ));
    } else if !ssao_on && has {
        commands.entity(entity).remove::<(DepthPrepass, NormalPrepass, ScreenSpaceAmbientOcclusion)>();
        #[cfg(not(target_os = "android"))]
        commands.entity(entity).insert(Msaa::Sample4);
    }
}
