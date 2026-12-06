//! The sky: a dome around the camera with sun, moon, stars and clouds.
//! It shares its horizon colour with the distance haze, so the two meet seamlessly.

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

use crate::clock::Clock;

/// Inside the far plane and beyond the distant horizon tiles.
const RADIUS: f32 = 700.0;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyMaterial {
    /// Haze colour at the horizon, away from the sun.
    #[uniform(0)]
    pub horizon: LinearRgba,
    #[uniform(1)]
    pub zenith: LinearRgba,
    /// Direction to the sun and its glow.
    #[uniform(2)]
    pub sun: Vec4,
    /// Haze colour on the sun's side.
    #[uniform(3)]
    pub warm: LinearRgba,
    /// x daylight, y cloud cover threshold, z sky rotation angle.
    #[uniform(4)]
    pub params: Vec4,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from("embedded://yourworld/sky.wesl"))
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The camera sits inside the dome.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "sky.wesl");
        let _: Handle<bevy::shader::Shader> = load_embedded_asset!(app, "sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default());
    }
}

#[derive(Component)]
pub struct SkyDome;

fn material(clock: &Clock) -> SkyMaterial {
    let [h, s, b] = clock.sky();
    let [zr, zg, zb] = clock.zenith();
    SkyMaterial {
        horizon: Color::srgb(h, s, b).to_linear(),
        zenith: Color::srgb(zr, zg, zb).to_linear(),
        sun: clock.sun_uniform(),
        warm: clock.warm_uniform(),
        params: Vec4::new(clock.daylight(), 0.5, (clock.time - 0.25) * std::f32::consts::TAU, 0.0),
    }
}

pub fn spawn(
    mut commands: Commands,
    clock: Res<Clock>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    commands.spawn((
        SkyDome,
        Mesh3d(meshes.add(Sphere::new(RADIUS).mesh().uv(32, 18))),
        MeshMaterial3d(materials.add(material(&clock))),
        Transform::default(),
    ));
}

/// Keeps the dome around the camera and the sky in step with the clock.
pub fn update(
    clock: Res<Clock>,
    camera: Single<&Transform, With<Camera3d>>,
    dome: Single<(&mut Transform, &MeshMaterial3d<SkyMaterial>), (With<SkyDome>, Without<Camera3d>)>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    let (mut transform, handle) = dome.into_inner();
    transform.translation = camera.translation;
    if let Some(mut sky) = materials.get_mut(&handle.0) {
        *sky = material(&clock);
    }
}
