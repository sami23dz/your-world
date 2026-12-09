// One shader for chunks and for the distant horizon.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};
import bevy_pbr::render::mesh_view_bindings::{lights, globals};
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadows::fetch_directional_shadow;
@if(SCREEN_SPACE_AMBIENT_OCCLUSION)
import bevy_pbr::render::mesh_view_bindings::screen_space_ambient_occlusion_texture;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var layers: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var layers_sampler: sampler;
// fog color
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> sky: vec4<f32>;
// x fog start, y fog end, w daylight (1 day, 0 night)
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> range: vec4<f32>;

// xyz toward the sun, w glow
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> sun: vec4<f32>;
// haze color toward the sun, a low morning mist
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var<uniform> warm: vec4<f32>;
// the square of ground the real chunks cover: min x, min z, max x, max z
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var<uniform> cover: vec4<f32>;
// soft light around the player underground: x strength, y reach in blocks
@group(constants::MATERIAL_BIND_GROUP) @binding(8) var<uniform> lamp: vec4<f32>;
// x time for the leaves in the wind
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var<uniform> wind: vec4<f32>;

@if(WATER)
fn speck(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Smooth noise, 0..1.
@if(WATER)
fn grain(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(speck(i), speck(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(speck(i + vec2<f32>(0.0, 1.0)), speck(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let away = mesh.world_position.xyz - view.world_position;
    var color = vec4<f32>(1.0);
    @if(!HORIZON) {
        var uv = mesh.uv;
        // Wind: gusts roll across the treetops, so leaves flutter.
        @if(CUTOUT) {
            let p = mesh.world_position.xyz;
            let gust = sin(wind.x * 1.6 + p.x * 0.35 + p.z * 0.22);
            let flutter = sin(wind.x * 3.1 + p.x * 1.7 + p.y * 1.3 + p.z * 1.1);
            uv = uv + vec2<f32>(gust + 0.4 * flutter, 0.6 * (gust - flutter)) * 0.045;
        }
        color = textureSample(layers, layers_sampler, uv, u32(mesh.uv_b.x + 0.5));
        // Only see-through blocks discard: it slows phone GPUs down.
        @if(CUTOUT) {
            if color.a < 0.5 {
                discard;
            }
        }
    }
    // Each horizon ring is cut to its own band (carried in the uv); the real chunks cover the rest.
    @if(HORIZON) {
        let d = length(away.xz);
        let p = mesh.world_position.xz;
        // Land is cut two chunks inside the real chunks, which also fills chunks still loading
        // (it sits lower, so real ground always wins). Trees are cut exactly at their edge.
        let margin = select(32.0, 0.0, mesh.uv_b.x > 0.5);
        let covered = all(p > cover.xy + margin) && all(p < cover.zw - margin);
        if covered || d < mesh.uv.x || d >= mesh.uv.y {
            discard;
        }
        // Far land wears the real block textures: the layer and how many blocks one picture
        // covers come with the face, and the picture is placed from the world position.
        let code = u32(mesh.uv_b.y + 0.5);
        if code > 0u {
            let q = mesh.world_position.xyz;
            let f = normalize(cross(dpdx(q), dpdy(q)));
            let period = f32(code >> 9u);
            var t = vec2<f32>(q.x, q.z) / period;
            if abs(f.x) > 0.5 {
                t = vec2<f32>(q.z, -q.y) / period;
            } else if abs(f.z) > 0.5 {
                t = vec2<f32>(q.x, -q.y) / period;
            }
            color = textureSampleGrad(layers, layers_sampler, fract(t), (code & 511u) - 1u, dpdx(t), dpdy(t));
        }
    }
    // The face direction, found from the screen, always turned toward the viewer.
    let flat_normal = normalize(cross(dpdx(mesh.world_position.xyz), dpdy(mesh.world_position.xyz)));
    let n = faceForward(flat_normal, away, flat_normal);
    // Water seen from the side is falling: white strands pour down it.
    @if(WATER) {
        if abs(n.y) < 0.5 {
            // In steps of an eighth of a block, to match the pixel textures.
            let q = floor(mesh.world_position.xyz * 8.0) / 8.0;
            let across = select(q.x, q.z, abs(n.x) > 0.5);
            let wide = grain(vec2<f32>(across * 1.3, q.y * 0.16 + wind.x * 1.3));
            let fine = grain(vec2<f32>(across * 3.7 + 9.0, q.y * 0.55 + wind.x * 4.0));
            let foam = smoothstep(0.42, 0.85, wide * 0.65 + fine * 0.55);
            color = mix(color, vec4<f32>(0.82, 0.92, 1.0, 0.95), foam);
        }
    }
    let albedo = color.rgb;
    color = color * mesh.color;
    // Real sun shadows, when the quality level has them on.
    var shadow = 1.0;
    @if(!HORIZON) {
        if lights.n_directional_lights > 0u
            && (lights.directional_lights[0u].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            let view_z = dot(
                vec4<f32>(
                    view.view_from_world[0].z,
                    view.view_from_world[1].z,
                    view.view_from_world[2].z,
                    view.view_from_world[3].z
                ),
                mesh.world_position
            );
            shadow = fetch_directional_shadow(0u, mesh.world_position, n, view_z, mesh.position.xy);
        }
    }
    // Screen-space AO (High quality only) darkens the corners where blocks meet.
    var occlusion = 1.0;
    @if(SCREEN_SPACE_AMBIENT_OCCLUSION) {
        @if(!WATER) {
            occlusion = textureLoad(
                screen_space_ambient_occlusion_texture,
                vec2<i32>(mesh.position.xy - view.viewport.xy),
                0i
            ).r;
        }
    }
    // Sky light from all around, plus the sun by the angle it strikes the face.
    let ambient = (0.52 + 0.12 * n.y) * vec3<f32>(0.96, 0.99, 1.04) * mix(1.0, occlusion, 0.5);
    let sun_color = mix(vec3<f32>(1.0, 0.97, 0.9), warm.rgb, sun.w * 0.7);
    let day_lit = ambient + sun_color * (0.38 * max(dot(n, sun.xyz), 0.0) * shadow);
    // Night makes everything darker and bluer, but never pitch black.
    let lit = mix(vec3<f32>(0.14, 0.18, 0.36), day_lit, range.w);
    color = vec4<f32>(color.rgb * lit, color.a);
    // Soft warm light around the player underground: near walls are readable, far ones fade to dark.
    // It is added on the plain texture colour, so the deep baked darkness does not swallow it.
    let near = 1.0 - smoothstep(0.0, lamp.y, length(away));
    let facing = 0.55 + 0.45 * max(dot(n, -normalize(away)), 0.0);
    let glow = lamp.x * near * near * facing * (0.6 + 0.4 * mesh.color.r);
    color = vec4<f32>(color.rgb + albedo * vec3<f32>(1.0, 0.8, 0.52) * glow, color.a);
    let dist = length(away.xz);
    // Haze glows warm toward the sun, exactly like the sky dome at the horizon.
    let hd = normalize(vec3<f32>(away.x, 0.0, away.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let hs = normalize(vec3<f32>(sun.x, 0.0, sun.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let toward = pow(max(dot(hd, hs), 0.0), 4.0) * sun.w;
    let fog = mix(sky.rgb, warm.rgb, toward * 0.8);
    // Fog thickens quickly at first, like real air, and is fully opaque at the end.
    let t = clamp((dist - range.x) / (range.y - range.x), 0.0, 1.0);
    var haze = mix(1.0 - exp(-4.0 * pow(t, 1.5)), 1.0, smoothstep(0.85, 1.0, t));
    // Low mist pools near sea level and thickens around sunrise and sunset.
    let low = clamp((96.0 - mesh.world_position.y) / 56.0, 0.0, 1.0);
    let mist = warm.a * low * clamp((dist - 6.0) / 110.0, 0.0, 1.0) * 0.55;
    haze = 1.0 - (1.0 - haze) * (1.0 - mist);
    return vec4<f32>(mix(color.rgb, fog, haze), color.a);
}
