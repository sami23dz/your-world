// Depth and normal pass for screen-space AO, also used for shadows. It must agree
// with blocks.wesl on which pixels exist, or the holes in leaves would count as solid.
import bevy_pbr::prepass::io::VertexOutput;
@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_render::globals::Globals;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var layers: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var layers_sampler: sampler;
// The prepass view group has the globals at binding 1 (mesh_view_bindings puts them at 11).
@group(0) @binding(1) var<uniform> globals: Globals;

fn drop_holes(in: VertexOutput) {
    @if(CUTOUT) {
        let p = in.world_position.xyz;
        let gust = sin(globals.time * 1.6 + p.x * 0.35 + p.z * 0.22);
        let flutter = sin(globals.time * 3.1 + p.x * 1.7 + p.y * 1.3 + p.z * 1.1);
        let uv = in.uv + vec2<f32>(gust + 0.4 * flutter, 0.6 * (gust - flutter)) * 0.045;
        let code = u32(in.uv_b.x + 0.5);
        var at = uv;
        if (code >> 10u) != 0u {
            // The same turn and flip as the lit pass, so leaf shadows have the same holes.
            let turn = code >> 10u;
            at = fract(uv);
            if (((turn - 1u) >> 2u) & 1u) == 1u { at.x = 1.0 - at.x; }
            for (var i = 0u; i < ((turn - 1u) & 3u); i = i + 1u) { at = vec2<f32>(1.0 - at.y, at.x); }
        }
        let color = textureSample(layers, layers_sampler, at, code & 1023u);
        if color.a < 0.5 {
            discard;
        }
    }
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;
    drop_holes(in);
    @if(NORMAL_PREPASS) {
        let away = in.world_position.xyz - view.world_position;
        let flat_normal = normalize(cross(dpdx(in.world_position.xyz), dpdy(in.world_position.xyz)));
        let n = faceForward(flat_normal, away, flat_normal);
        out.normal = vec4<f32>(n * 0.5 + 0.5, 0.0);
    }
    return out;
}

@if(!PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
    drop_holes(in);
}
