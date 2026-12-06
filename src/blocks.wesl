// One shader for chunks and for the distant horizon.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var layers: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var layers_sampler: sampler;
// fog color
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> sky: vec4<f32>;
// x fog start, y fog end, z horizon hole radius, w daylight (1 day, 0 night)
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> range: vec4<f32>;

// xyz toward the sun, w glow
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> sun: vec4<f32>;
// haze color toward the sun, a low morning mist
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var<uniform> warm: vec4<f32>;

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
    let dist = length(away.xz);
    // Haze glows warm toward the sun, exactly like the sky dome at the horizon.
    let hd = normalize(vec3<f32>(away.x, 0.0, away.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let hs = normalize(vec3<f32>(sun.x, 0.0, sun.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let toward = pow(max(dot(hd, hs), 0.0), 4.0) * sun.w;
    let fog = mix(sky.rgb, warm.rgb, toward * 0.8);
    var haze = clamp((dist - range.x) / (range.y - range.x), 0.0, 1.0);
    // Low mist pools near sea level and thickens around sunrise and sunset.
    let low = clamp((96.0 - mesh.world_position.y) / 56.0, 0.0, 1.0);
    let mist = warm.a * low * clamp((dist - 6.0) / 110.0, 0.0, 1.0) * 0.55;
    haze = 1.0 - (1.0 - haze) * (1.0 - mist);
    return vec4<f32>(mix(color.rgb, fog, haze), color.a);
}
