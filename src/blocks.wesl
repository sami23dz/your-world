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

// One painting per face: each block turns and flips it, as chosen when the mesh was built.
// `turn` is 1 + flip * 4 + quarter turns; 0 leaves the picture as it is.
fn turned(uv: vec2<f32>, turn: u32) -> vec2<f32> {
    var t = fract(uv);
    if (((turn - 1u) >> 2u) & 1u) == 1u { t.x = 1.0 - t.x; }
    for (var i = 0u; i < ((turn - 1u) & 3u); i = i + 1u) { t = vec2<f32>(1.0 - t.y, t.x); }
    return t;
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
        let code = u32(mesh.uv_b.x + 0.5);
        if (code >> 10u) != 0u {
            uv = turned(uv, code >> 10u);
        }
        color = textureSample(layers, layers_sampler, uv, code & 1023u);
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
    var n = faceForward(flat_normal, away, flat_normal);
    var glint = vec3<f32>(0.0);
    var mirror = 0.0;
    var sheen = vec3<f32>(0.0);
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
        } else if n.y > 0.5 {
            // The surface: small ripples tilt the normal, in quarter-block steps like the textures.
            let q = floor(mesh.world_position.xz * 4.0) / 4.0;
            let t = wind.x * 0.7;
            let h = grain(q * 0.45 + vec2<f32>(t * 0.6, t * 0.3)) + 0.5 * grain(q * 1.1 - vec2<f32>(t * 0.9, -t * 0.5));
            let hx = grain((q + vec2<f32>(0.25, 0.0)) * 0.45 + vec2<f32>(t * 0.6, t * 0.3))
                + 0.5 * grain((q + vec2<f32>(0.25, 0.0)) * 1.1 - vec2<f32>(t * 0.9, -t * 0.5));
            let hz = grain((q + vec2<f32>(0.0, 0.25)) * 0.45 + vec2<f32>(t * 0.6, t * 0.3))
                + 0.5 * grain((q + vec2<f32>(0.0, 0.25)) * 1.1 - vec2<f32>(t * 0.9, -t * 0.5));
            n = normalize(vec3<f32>((h - hx) * 0.9, 1.0, (h - hz) * 0.9));
            let view_dir = normalize(away);
            // Seen low, water is a mirror of the sky; seen from above, you look into it.
            let fres = pow(1.0 - clamp(dot(n, -view_dir), 0.0, 1.0), 3.0);
            let r = reflect(view_dir, n);
            let high = clamp(r.y, 0.0, 1.0);
            let zenith = vec3<f32>(0.32, 0.52, 0.88);
            sheen = mix(sky.rgb, zenith * (0.35 + 0.65 * range.w), sqrt(high));
            mirror = clamp(0.12 + fres * 0.85, 0.0, 0.9);
            // The sun's glint: a hard bright dot where the ripples face it.
            let spark = pow(max(dot(r, sun.xyz), 0.0), 220.0) + 0.25 * pow(max(dot(r, sun.xyz), 0.0), 24.0);
            glint = mix(vec3<f32>(1.0, 0.97, 0.88), warm.rgb, sun.w * 0.6) * spark * range.w * 1.6;
            // Deeper looking, darker and bluer; the ripples vary the color a little.
            color = vec4<f32>(color.rgb * (0.86 + 0.14 * h), mix(color.a, 0.95, fres));
        }
    }
    let albedo = color.rgb;
    // Grass faces carry their shade in uv_b.y (plus one) and a place tint in the vertex color;
    // only the green parts take the tint, so the dirt under the turf keeps its own color.
    var vertex = mesh.color.rgb;
    @if(!HORIZON) {
        if mesh.uv_b.y > 0.5 {
            let green = clamp((albedo.g - max(albedo.r, albedo.b)) * 6.0, 0.0, 1.0);
            vertex = mix(vec3<f32>(mesh.uv_b.y - 1.0), vertex, green);
        }
    }
    color = color * vec4<f32>(vertex, mesh.color.a);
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
    // Golden hour: the low sun is warmer and stronger, the shade turns cool violet.
    let gold = sun.w;
    let sky_tint = mix(vec3<f32>(0.96, 0.99, 1.04), vec3<f32>(0.84, 0.84, 1.08), gold * 0.5);
    let ambient = (0.52 + 0.12 * n.y) * sky_tint * mix(1.0, occlusion, 0.5);
    let sun_color = mix(vec3<f32>(1.0, 0.97, 0.9), warm.rgb * vec3<f32>(1.1, 1.0, 0.9), gold * 0.85);
    let day_lit = ambient + sun_color * ((0.38 + 0.3 * gold) * max(dot(n, sun.xyz), 0.0) * shadow);
    // Night makes everything darker and bluer, but never pitch black.
    let lit = mix(vec3<f32>(0.14, 0.18, 0.36), day_lit, range.w);
    color = vec4<f32>(color.rgb * lit, color.a);
    @if(WATER) {
        color = vec4<f32>(mix(color.rgb, sheen, mirror) + glint, max(color.a, mirror));
    }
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
    let fog = mix(sky.rgb, warm.rgb, toward * 0.9);
    // Fog thickens quickly at first, like real air, and is fully opaque at the end.
    let t = clamp((dist - range.x) / (range.y - range.x), 0.0, 1.0);
    var haze = mix(1.0 - exp(-4.0 * pow(t, 1.5)), 1.0, smoothstep(0.85, 1.0, t));
    // Low mist pools near sea level and thickens around sunrise and sunset.
    // Valley mist: a layer over low land, drifting in slow patches.
    let low = 1.0 - smoothstep(60.0, 125.0, mesh.world_position.y);
    let wp = mesh.world_position.xz;
    let drift = 0.6 + 0.4 * sin(wp.x * 0.013 + wind.x * 0.03) * sin(wp.y * 0.017 - wind.x * 0.02 + wp.x * 0.004);
    let mist = warm.a * low * drift * clamp((dist - 6.0) / 110.0, 0.0, 1.0) * 0.7;
    haze = 1.0 - (1.0 - haze) * (1.0 - mist);
    // Light scattered toward the sun: far land on the sun's side glows through the haze.
    haze = min(haze * (1.0 + 0.35 * toward), 1.0);
    return vec4<f32>(mix(color.rgb, fog, haze), color.a);
}
