//! Resolution scale: below 100% the 3D world is drawn into a smaller image that a full-screen
//! UI image stretches over the screen, so the phone shades fewer pixels. The HUD is drawn
//! on top at full sharpness. At 100% nothing extra exists.

use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    window::PrimaryWindow,
};

use crate::settings::{RENDER_SCALES, Settings};

pub struct Upscaler {
    image: Handle<Image>,
    camera: Entity,
    node: Entity,
}

/// The size of the picture for a window of `physical` pixels at `scale`.
pub fn scaled_size(physical: UVec2, scale: f32) -> UVec2 {
    UVec2::new((physical.x as f32 * scale).round().max(1.0) as u32, (physical.y as f32 * scale).round().max(1.0) as u32)
}

pub fn apply_scale(
    mut commands: Commands,
    settings: Res<Settings>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut world_camera: Single<(Entity, &mut Camera), With<Camera3d>>,
    mut images: ResMut<Assets<Image>>,
    mut state: Local<Option<Upscaler>>,
) {
    let scale = RENDER_SCALES[settings.scale.min(RENDER_SCALES.len() - 1)];
    let physical = UVec2::new(window.physical_width(), window.physical_height());
    let (entity, camera) = &mut *world_camera;
    if scale >= 0.999 || physical.x == 0 || physical.y == 0 {
        if let Some(up) = state.take() {
            commands.entity(up.camera).despawn();
            commands.entity(up.node).despawn();
            commands.entity(*entity).insert(RenderTarget::default());
            camera.order = 0;
            images.remove(&up.image);
        }
        return;
    }
    let size = scaled_size(physical, scale);
    let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    if let Some(up) = state.as_ref() {
        if let Some(image) = images.get(&up.image)
            && image.texture_descriptor.size != extent
        {
            if let Some(mut image) = images.get_mut(&up.image) {
                image.resize(extent);
            }
        }
        return;
    }
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    // Smooth, not blocky, when stretched.
    image.sampler = ImageSampler::linear();
    let handle = images.add(image);
    commands.entity(*entity).insert(RenderTarget::Image(ImageRenderTarget { handle: handle.clone(), scale_factor: 1.0 }));
    // The world first, then the screen with the HUD on it.
    camera.order = -1;
    let ui_camera = commands.spawn((Camera2d, Camera { order: 0, ..default() }, IsDefaultUiCamera)).id();
    let node = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            ImageNode::new(handle.clone()),
            GlobalZIndex(-1000),
        ))
        .id();
    *state = Some(Upscaler { image: handle, camera: ui_camera, node });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_sizes_round_and_never_reach_zero() {
        assert_eq!(scaled_size(UVec2::new(2400, 1080), 0.75), UVec2::new(1800, 810));
        assert_eq!(scaled_size(UVec2::new(1, 1), 0.5), UVec2::new(1, 1));
    }
}
