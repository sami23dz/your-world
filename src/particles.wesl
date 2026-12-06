import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_view_bindings::globals;

// x daylight, y visible, z share of particles shown
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: vec4<f32>;

struct Vertex {
    @location(0) corner: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // random xyz, rank 0..1
    @location(2) seed: vec4<f32>,
}

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Varying {
    var out: Varying;
    let t = globals.time;
    let cam = view.world_position;
    let s = v.seed;
    let day = params.x;

    // A box of air around the camera. Particles keep their place in the world
    // and wrap around the box, so moving never makes them jump.
    let box = vec3<f32>(32.0, 14.0, 32.0);
    let wind = vec3<f32>(0.4, 0.04, 0.25);
    let sway = vec3<f32>(sin(t * 0.6 + s.x * 40.0), sin(t * 0.5 + s.y * 30.0) * 0.6, cos(t * 0.55 + s.z * 50.0));
    let cell = fract(s.xyz - cam / box + wind * t / box);
    let rel = (cell - 0.5) * box;

    // A third of them are fireflies that only come out at night.
    let firefly = fract(s.w * 97.0) < 0.36;
    let night = 1.0 - smoothstep(0.1, 0.5, day);
    var vis = select(day * day, night, firefly);
    vis *= select(1.0, 0.0, s.w > params.z);
    // The edge of the box fades out, so the wrap is never seen.
    let edge = max(max(abs(rel.x) / 16.0, abs(rel.y) / 7.0), abs(rel.z) / 16.0);
    vis *= 1.0 - smoothstep(0.7, 1.0, edge);
    vis *= params.y;

    let flicker = pow(0.5 + 0.5 * sin(t * (1.2 + s.x * 2.0) + s.y * 40.0), 2.0);
    var size = select(0.05, 0.16, firefly);
    var alpha = select(1.0, 0.45 + 1.1 * flicker, firefly);
    // Fireflies wander in wide, slow loops; pollen just drifts.
    let wander = select(sway * 0.5, sway * 2.2, firefly);
    let center = cam + rel + wander;

    // Keep far particles from shrinking to nothing.
    let dist = length(center - cam);
    size = max(size, dist * 0.0016) * select(1.0, 0.0, vis < 0.001);
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let world = center + (right * v.corner.x + up * v.corner.y) * size;

    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.uv = v.uv;
    let pollen_color = vec3<f32>(1.0, 0.93, 0.68);
    let firefly_color = vec3<f32>(0.72, 1.0, 0.28);
    out.tint = vec4<f32>(select(pollen_color, firefly_color, firefly), alpha * vis);
    return out;
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    // A soft round glow.
    let d = length(in.uv - vec2<f32>(0.5)) * 2.0;
    let edge = clamp(1.0 - d, 0.0, 1.0);
    let glow = pow(edge, 1.6) * 0.7 + pow(edge, 6.0);
    // Added to the picture, so the colour carries the brightness.
    let strength = glow * in.tint.a;
    return vec4<f32>(in.tint.rgb * strength, strength);
}
