//! The block material: array texture, baked shading and distance haze.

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
    #[uniform(6)]
    pub cover: Vec4,
    pub kind: Kind,
}

impl From<&BlockMaterial> for Kind {
    fn from(material: &BlockMaterial) -> Self {
        material.kind
    }
}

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

    // No depth prepass, but blocks cast sun shadows when the quality level allows.
    fn enable_prepass() -> bool {
        false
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
        if let Some(fragment) = descriptor.fragment.as_mut() {
            for (name, on) in [("CUTOUT", kind == Kind::Cutout), ("HORIZON", kind == Kind::Horizon)] {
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

pub struct BlockMaterialPlugin;

impl Plugin for BlockMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "blocks.wesl");
        let _: Handle<bevy::shader::Shader> = load_embedded_asset!(app, "blocks.wesl");
        app.add_plugins(MaterialPlugin::<BlockMaterial>::default());
    }
}
