//! The block material: array texture, baked shading and distance haze.

use std::sync::OnceLock;

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::{ShaderDefVal, ShaderRef},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Opaque,
    Cutout,
    Water,
    Horizon,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Kind)]
pub struct BlockMaterial {
    #[texture(0, dimension = "2d_array")]
    #[sampler(1)]
    pub layers: Handle<Image>,
    #[uniform(2)]
    pub sky: LinearRgba,
    #[uniform(3)]
    pub range: Vec4,
    /// Direction to the sun and how strongly haze glows toward it.
    #[uniform(4)]
    pub sun: Vec4,
    /// Haze colour on the sun's side, and the amount of low mist in alpha.
    #[uniform(5)]
    pub warm: LinearRgba,
    /// The square the real chunks cover: min x, min z, max x, max z. The horizon is cut out of it.
    #[uniform(7)]
    pub cover: Vec4,
    /// Soft light around the player underground: x strength, y reach in blocks.
    #[uniform(8)]
    pub lamp: Vec4,
    /// x is the time that moves the leaves. Both the picture and the AO pass read it.
    #[uniform(6)]
    pub wind: Vec4,
    pub kind: Kind,
}

impl From<&BlockMaterial> for Kind {
    fn from(material: &BlockMaterial) -> Self {
        material.kind
    }
}

/// The vertex shader for chunk meshes, kept here because `specialize` has no way to load it.
static CHUNK_VERTEX: OnceLock<Handle<bevy::shader::Shader>> = OnceLock::new();

impl Material for BlockMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            bevy::asset::AssetPath::from("embedded://yourworld/blocks.wesl"),
        )
    }

    fn alpha_mode(&self) -> AlphaMode {
        match self.kind {
            Kind::Water => AlphaMode::Blend,
            Kind::Cutout | Kind::Horizon => AlphaMode::Mask(0.5),
            Kind::Opaque => AlphaMode::Opaque,
        }
    }

    // Blocks cast sun shadows and, on High, are drawn into a depth and normal pass for AO.
    fn prepass_fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from("embedded://yourworld/prepass.wesl"))
    }

    fn enable_shadows() -> bool {
        true
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let kind = key.bind_group_data;
        // Chunk meshes are packed (see `render::PACKED`): they have our own vertex shader, and the
        // shaders are told which of the usual vertex outputs it makes. The horizon is standard.
        if kind != Kind::Horizon
            && let Some(shader) = CHUNK_VERTEX.get()
        {
            descriptor.vertex.shader = shader.clone();
            let outputs = ["VERTEX_UVS", "VERTEX_UVS_A", "VERTEX_UVS_B", "VERTEX_COLORS"].map(|n| ShaderDefVal::Bool(n.into(), true));
            descriptor.vertex.shader_defs.extend(outputs.clone());
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader_defs.extend(outputs);
            }
        }
        if let Some(fragment) = descriptor.fragment.as_mut() {
            for (name, on) in [
                ("CUTOUT", kind == Kind::Cutout),
                ("HORIZON", kind == Kind::Horizon),
                ("WATER", kind == Kind::Water),
            ] {
                fragment.shader_defs.push(ShaderDefVal::Bool(name.into(), on));
            }
        }
        // Water is seen from above and below.
        if kind == Kind::Water {
            descriptor.primitive.cull_mode = None;
        }
        Ok(())
    }
}

/// Keeps the leaves blowing.
pub fn blow(time: Res<Time>, mut materials: ResMut<Assets<BlockMaterial>>) {
    let now = time.elapsed_secs() % 3600.0;
    for (_, material) in materials.iter_mut() {
        material.wind.x = now;
    }
}

pub struct BlockMaterialPlugin;

impl Plugin for BlockMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "blocks.wesl");
        embedded_asset!(app, "prepass.wesl");
        embedded_asset!(app, "chunk.wesl");
        let _ = CHUNK_VERTEX.set(load_embedded_asset!(app, "chunk.wesl"));
        let _: Handle<bevy::shader::Shader> = load_embedded_asset!(app, "blocks.wesl");
        app.add_plugins(MaterialPlugin::<BlockMaterial>::default());
    }
}
