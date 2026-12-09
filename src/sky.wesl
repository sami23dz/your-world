import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_view_bindings::globals;

// horizon haze away from the sun
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> horizon: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> zenith: vec4<f32>;
// xyz toward the sun, w glow
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> sun: vec4<f32>;
// haze toward the sun
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> warm: vec4<f32>;
// x daylight, y cloud threshold, z sky angle
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> params: vec4<f32>;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += value_noise(q) * amp;
        q = q * 2.03 + vec2<f32>(17.0, 9.0);
        amp *= 0.5;
    }
    return sum / 0.9375;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(mesh.world_position.xyz - view.world_position);
    let day = params.x;
    // Same haze as the terrain fades into, so the horizon has no seam.
    let hd = normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let hs = normalize(vec3<f32>(sun.x, 0.0, sun.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let toward = pow(max(dot(hd, hs), 0.0), 4.0) * sun.w;
    let haze = mix(horizon.rgb, warm.rgb, toward * 0.8);
    let up = max(dir.y, 0.0);
    var col = mix(haze, zenith.rgb, pow(up, 0.5));

    // Nothing celestial shows below the horizon line.
    let above = smoothstep(-0.02, 0.03, dir.y);

    // Stars turn slowly with the night.
    let c = cos(params.z);
    let s = sin(params.z);
    let turned = vec3<f32>(dir.x * c + dir.y * s, -dir.x * s + dir.y * c, dir.z);
    let cell_pos = turned * 80.0;
    let cell = floor(cell_pos);
    let rnd = hash31(cell);
    let off = length(fract(cell_pos) - 0.5);
    let twinkle = 0.65 + 0.35 * sin(globals.time * 2.0 + rnd * 40.0);
    let star = step(0.9965, rnd) * smoothstep(0.4, 0.05, off) * twinkle;
    col += vec3<f32>(0.85, 0.92, 1.0) * star * (1.0 - day) * above * smoothstep(0.02, 0.2, dir.y);

    // Sun: a bright disc and a soft glow.
    let sd = dot(dir, sun.xyz);
    let disc = smoothstep(0.9993, 0.99965, sd);
    let halo = pow(max(sd, 0.0), 48.0) * 0.5 + pow(max(sd, 0.0), 6.0) * 0.16 * (0.4 + sun.w);
    col += (vec3<f32>(1.0, 0.93, 0.78) * disc * 1.6 + warm.rgb * halo) * above;

    // Soft rays fanning out from a low sun.
    let side = normalize(cross(sun.xyz, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(0.0001, 0.0, 0.0));
    let ang = atan2(dot(dir, cross(sun.xyz, side)), dot(dir, side));
    let fan = 0.5 + 0.5 * sin(ang * 9.0 + sin(ang * 23.0) * 1.5 + globals.time * 0.05);
    let rays = pow(max(sd, 0.0), 14.0) * (0.35 + 0.65 * fan) * sun.w * 0.2;
    col += warm.rgb * rays * above;

    // Moon opposite the sun.
    let md = dot(dir, -sun.xyz);
    let moon = smoothstep(0.9994, 0.99968, md);
    let moon_glow = pow(max(md, 0.0), 64.0) * 0.12;
    col += (vec3<f32>(0.86, 0.9, 1.0) * moon + vec3<f32>(0.5, 0.6, 0.9) * moon_glow) * (1.0 - day * 0.9) * above;

    // Clouds drift across a plane high overhead.
    if dir.y > 0.01 {
        let drift = globals.time * 0.012;
        let uv = dir.xz / (dir.y + 0.12) * 0.7 + vec2<f32>(drift, drift * 0.4);
        let n = fbm(uv);
        let shape = smoothstep(params.y, params.y + 0.2, n);
        // Thinner toward the sun means brighter edges.
        let toward_sun = normalize(sun.xz + vec2<f32>(0.0001, 0.0));
        let n2 = fbm(uv + toward_sun * 0.05);
        let lit = clamp(0.55 + (n - n2) * 6.0, 0.0, 1.0);
        var bright = mix(vec3<f32>(0.62, 0.68, 0.8), vec3<f32>(1.0, 0.99, 0.96), lit);
        bright = mix(bright, warm.rgb * 1.05, sun.w * 0.55 * (0.4 + lit * 0.6));
        let cloud = mix(vec3<f32>(0.03, 0.04, 0.08), bright, day);
        let fade = smoothstep(0.0, 0.25, dir.y);
        col = mix(col, mix(cloud, haze, 1.0 - fade), shape * fade * 0.92);
    }
    return vec4<f32>(col, 1.0);
}
