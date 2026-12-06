//! Drifting pollen by day and fireflies by night.
//! All motion is worked out in the vertex shader from the time, so it costs the CPU nothing.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

use crate::{clock::Clock, lighting::Quality, player::Player, stream::Terrain};

/// Most particles that can exist; the quality level shows a share of them.
const COUNT: usize = 480;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ParticleMaterial {
    /// x daylight, y how visible (0 underground), z share of particles shown.
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for ParticleMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from("embedded://yourworld/particles.wesl"))
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from("embedded://yourworld/particles.wesl"))
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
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
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
        ])?];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct ParticlePlugin;

impl Plugin for ParticlePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "particles.wesl");
        let _: Handle<bevy::shader::Shader> = load_embedded_asset!(app, "particles.wesl");
        app.add_plugins(MaterialPlugin::<ParticleMaterial>::default());
    }
}

#[derive(Component)]
pub struct Particles;

/// Every particle is a quad that remembers a random seed and its rank.
fn mesh() -> Mesh {
    let mut state = 0x9e37_79b9_u32;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1u32 << 24) as f32
    };
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let mut positions = Vec::with_capacity(COUNT * 4);
    let mut uvs = Vec::with_capacity(COUNT * 4);
    let mut seeds = Vec::with_capacity(COUNT * 4);
    let mut indices = Vec::with_capacity(COUNT * 6);
    for i in 0..COUNT {
        let seed = [random(), random(), random(), i as f32 / COUNT as f32];
        for [x, y] in corners {
            positions.push([x, y, 0.0]);
            uvs.push([x * 0.5 + 0.5, y * 0.5 + 0.5]);
            seeds.push(seed);
        }
        let base = (i * 4) as u32;
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, seeds)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ParticleMaterial>>,
) {
    commands.spawn((
        Particles,
        Mesh3d(meshes.add(mesh())),
        MeshMaterial3d(materials.add(ParticleMaterial { params: Vec4::new(1.0, 1.0, 1.0, 0.0) })),
        Transform::default(),
        // The quads are placed by the shader, far from where the mesh says they are.
        NoFrustumCulling,
    ));
}

/// How many particles each quality level shows.
fn share(quality: &Quality) -> f32 {
    [0.4, 0.7, 1.0][quality.shadows as usize]
}

pub fn update(
    time: Res<Time>,
    clock: Res<Clock>,
    quality: Res<Quality>,
    terrain: Res<Terrain>,
    player: Single<&Player>,
    material: Single<&MeshMaterial3d<ParticleMaterial>, With<Particles>>,
    mut materials: ResMut<Assets<ParticleMaterial>>,
    mut visible: Local<f32>,
) {
    // Nothing floats around inside a mountain.
    let feet = player.feet().floor().as_ivec3();
    let underground = feet.y + 4 < terrain.generator.column(feet.x, feet.z).height;
    let target = if underground { 0.0 } else { 1.0 };
    *visible += (target - *visible) * (time.delta_secs() * 2.0).min(1.0);
    if let Some(mut material) = materials.get_mut(&material.0) {
        material.params = Vec4::new(clock.daylight(), *visible, share(&quality), 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_particle_has_a_quad_and_a_rank() {
        let mesh = mesh();
        assert_eq!(mesh.count_vertices(), COUNT * 4);
        assert_eq!(mesh.indices().unwrap().len(), COUNT * 6);
    }
}
