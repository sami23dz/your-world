// Vertex shader for chunk meshes. A vertex is three packed words (see `pack` in render.rs);
// this makes the same things the standard vertex shader would, so blocks.wesl and prepass.wesl
// read them as before. The horizon keeps the standard vertex shader.
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::VertexOutput;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

struct ChunkVertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) packed: vec3<u32>,
}

// The same as Color::srgb(..).to_linear().
fn srgb_to_linear(s: f32) -> f32 {
    return select(pow((s + 0.055) / 1.055, 2.4), s / 12.92, s <= 0.04045);
}

@vertex
fn vertex(in: ChunkVertex) -> VertexOutput {
    var out: VertexOutput;
    let a = in.packed.x;
    let b = in.packed.y;
    let c = in.packed.z;
    var local = vec3<f32>(f32(a & 255u), f32((a >> 16u) & 4095u), f32((a >> 8u) & 255u)) * 0.125;

    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(local, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}

    // The picture repeats once per block: its coordinate is the position along the chosen axes.
    let selector = (b >> 22u) & 63u;
    let across = select(1.0, -1.0, ((selector >> 2u) & 1u) == 1u);
    let up = select(1.0, -1.0, ((selector >> 5u) & 1u) == 1u);
    out.uv = vec2<f32>(across * local[selector & 3u], up * local[(selector >> 3u) & 3u]);

    let shade = srgb_to_linear(f32((b >> 13u) & 255u) / 255.0);
    let grass = ((b >> 21u) & 1u) == 1u;
    out.uv_b = vec2<f32>(f32((b & 511u) + ((b >> 9u) & 15u) * 1024u), select(0.0, 1.0 + shade, grass));
    let tint = vec3<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u)) * (3.0 / 255.0);
    out.color = vec4<f32>(shade * tint, 1.0);

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}
