// One shader for chunks and for the distant horizon.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var layers: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var layers_sampler: sampler;
// fog color
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> sky: vec4<f32>;
// x fog start, y fog end, z horizon hole radius, w daylight (1 day, 0 night)
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> range: vec4<f32>;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let away = mesh.world_position.xyz - view.world_position;
    var color = vec4<f32>(1.0);
    @if(!HORIZON) {
        color = textureSample(layers, layers_sampler, mesh.uv, u32(mesh.uv_b.x + 0.5));
        // Only see-through blocks discard: it slows phone GPUs down.
        @if(CUTOUT) {
            if color.a < 0.5 {
                discard;
            }
        }
    }
    // Real chunks cover the ground near the player.
    @if(HORIZON) {
        if length(away.xz) < range.z {
            discard;
        }
    }
    color = color * mesh.color;
    // Night makes everything darker and bluer, but never pitch black.
    let lit = mix(vec3<f32>(0.14, 0.18, 0.36), vec3<f32>(1.0), range.w);
    color = vec4<f32>(color.rgb * lit, color.a);
    let haze = clamp((length(away.xz) - range.x) / (range.y - range.x), 0.0, 1.0);
    return vec4<f32>(mix(color.rgb, sky.rgb, haze), color.a);
}
