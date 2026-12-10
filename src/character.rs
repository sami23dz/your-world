//! The player's body: a blocky hooded wanderer with a flapping scarf and a backpack.
//! Painted in code (no image files), built from boxes, animated from how the player moves.
//! First person shows only the right arm; the View button flips to third person.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::controls::{Action, Intent};
use crate::player::Player;
use crate::stream::Terrain;

/// Blocks per pixel of the body: 32 pixels tall are a little under two blocks.
pub(crate) const PX: f32 = 1.8 / 32.0;
const ATLAS: usize = 64;

/// Whether the camera floats behind the player (set by the View button or the V key).
#[derive(Resource, Default)]
pub struct View {
    pub third: bool,
    /// Only for screenshots (`YW_THIRD=front`): the camera looks at the player's face.
    pub front: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Head,
    Hood,
    Body,
    Arm,
    Leg,
    Pack,
    Neck,
    Tail,
}

/// Size in pixels (width, height, depth) and where the part's six faces sit in the atlas.
fn layout(part: Part) -> ([usize; 3], [usize; 2]) {
    match part {
        Part::Head => ([9, 9, 9], [0, 0]),
        Part::Body => ([8, 12, 4], [0, 18]),
        Part::Arm => ([4, 12, 4], [36, 0]),
        Part::Leg => ([4, 11, 4], [0, 34]),
        Part::Pack => ([7, 9, 3], [32, 34]),
        Part::Neck => ([10, 3, 6], [0, 50]),
        Part::Tail => ([3, 5, 1], [32, 48]),
        Part::Hood => ([4, 4, 4], [44, 46]),
    }
}

/// Pixels the net of a part takes: (width, height).
#[cfg(test)]
fn net(size: [usize; 3]) -> [usize; 2] {
    [2 * (size[0] + size[2]), size[1] + size[2]]
}

/// One face of a box: its top-left corner, the direction to the right, the direction down
/// (both unit), its outward direction, and the region of the net it uses (u, v, width, height).
pub(crate) struct Face {
    pub(crate) corner: Vec3,
    pub(crate) right: Vec3,
    pub(crate) down: Vec3,
    pub(crate) outward: Vec3,
    pub(crate) region: [usize; 4],
}

pub(crate) fn faces(size: [usize; 3]) -> [Face; 6] {
    let [w, h, d] = size;
    let half = Vec3::new(w as f32, h as f32, d as f32) * 0.5;
    let face = |corner: Vec3, right: Vec3, down: Vec3, region: [usize; 4]| Face { corner, right, down, outward: down.cross(right), region };
    [
        face(Vec3::new(half.x, half.y, -half.z), Vec3::NEG_X, Vec3::NEG_Y, [d, d, w, h]),
        face(Vec3::new(-half.x, half.y, half.z), Vec3::X, Vec3::NEG_Y, [2 * d + w, d, w, h]),
        face(Vec3::new(half.x, half.y, half.z), Vec3::NEG_Z, Vec3::NEG_Y, [0, d, d, h]),
        face(Vec3::new(-half.x, half.y, -half.z), Vec3::Z, Vec3::NEG_Y, [d + w, d, d, h]),
        face(Vec3::new(half.x, half.y, half.z), Vec3::NEG_X, Vec3::NEG_Z, [d, 0, w, d]),
        face(Vec3::new(half.x, -half.y, -half.z), Vec3::NEG_X, Vec3::Z, [d + w, 0, w, d]),
    ]
}

/// Triangles collected from boxes, ready to become one mesh.
#[derive(Default)]
pub(crate) struct MeshBuf {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl MeshBuf {
    /// Adds a box (size in pixels) around `center` (pixels), textured from `at` in an atlas of `atlas` pixels.
    pub(crate) fn add_box(&mut self, size: [usize; 3], at: [usize; 2], atlas: [usize; 2], center: Vec3) {
        for face in faces(size) {
            let base = self.positions.len() as u32;
            let [u, v, w, h] = face.region;
            let (rw, rh) = (w as f32, h as f32);
            for (along, down, tu, tv) in [(0.0, 0.0, 0, 0), (rw, 0.0, w, 0), (rw, rh, w, h), (0.0, rh, 0, h)] {
                self.positions.push(((center + face.corner + face.right * along + face.down * down) * PX).to_array());
                self.normals.push(face.outward.to_array());
                self.uvs.push([(at[0] + u + tu) as f32 / atlas[0] as f32, (at[1] + v + tv) as f32 / atlas[1] as f32]);
            }
            self.indices.extend([base, base + 3, base + 2, base, base + 2, base + 1]);
        }
    }

    pub(crate) fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// A box with its center at the origin, textured from the atlas.
fn part_mesh(part: Part) -> Mesh {
    let (size, at) = layout(part);
    let mut buf = MeshBuf::default();
    buf.add_box(size, at, [ATLAS, ATLAS], Vec3::ZERO);
    buf.build()
}

// ---- the skin ----

pub(crate) type Rgba = [u8; 4];

const CLOAK: Rgba = [46, 98, 110, 255];
const CLOAK_DARK: Rgba = [33, 72, 84, 255];
const CLOAK_LIGHT: Rgba = [72, 130, 140, 255];
const SKIN: Rgba = [226, 182, 146, 255];
const SKIN_SHADE: Rgba = [196, 148, 116, 255];
const EYE: Rgba = [34, 28, 46, 255];
const MOUTH: Rgba = [160, 92, 84, 255];
const SCARF: Rgba = [214, 150, 70, 255];
const SCARF_STRIPE: Rgba = [244, 206, 126, 255];
const SCARF_DARK: Rgba = [164, 102, 46, 255];
const LEATHER: Rgba = [132, 88, 54, 255];
const LEATHER_DARK: Rgba = [94, 60, 38, 255];
const BUCKLE: Rgba = [232, 196, 96, 255];
const PANTS: Rgba = [62, 72, 96, 255];
const PANTS_DARK: Rgba = [48, 56, 78, 255];
const BOOT: Rgba = [64, 48, 42, 255];

/// A little deterministic speckle so cloth is not flat.
fn speckle(x: usize, y: usize, salt: usize, base: Rgba, dark: Rgba, light: Rgba) -> Rgba {
    let h = (x * 73856093) ^ (y * 19349663) ^ (salt * 83492791);
    match (h >> 4) % 11 {
        0 | 1 => dark,
        2 => light,
        _ => base,
    }
}

struct Skin {
    pixels: Vec<u8>,
}

impl Skin {
    fn put(&mut self, x: usize, y: usize, color: Rgba) {
        let i = (y * ATLAS + x) * 4;
        self.pixels[i..i + 4].copy_from_slice(&color);
    }

    /// Paints every pixel of a face region; `paint` gets the position inside the face.
    fn face(&mut self, part: Part, index: usize, paint: impl Fn(usize, usize, usize, usize) -> Rgba) {
        let (size, at) = layout(part);
        let [u, v, w, h] = faces(size)[index].region;
        for y in 0..h {
            for x in 0..w {
                let color = paint(x, y, w, h);
                self.put(at[0] + u + x, at[1] + v + y, color);
            }
        }
    }

    fn all(&mut self, part: Part, paint: impl Fn(usize, usize, usize, usize, usize) -> Rgba) {
        for index in 0..6 {
            self.face(part, index, |x, y, w, h| paint(index, x, y, w, h));
        }
    }
}

/// The whole atlas as RGBA bytes. Faces are numbered front, back, right, left, top, bottom.
pub fn skin_pixels() -> Vec<u8> {
    let mut skin = Skin { pixels: vec![0; ATLAS * ATLAS * 4] };

    // Head: a hood with the face looking out of the front.
    skin.all(Part::Head, |face, x, y, w, _| {
        let cloth = speckle(x, y, face, CLOAK, CLOAK_DARK, CLOAK_LIGHT);
        if face != 0 {
            // The hood's inside edge shows on the sides near the front.
            return if face == 2 && x < 2 && y > 2 { SKIN_SHADE } else if face == 3 && x >= w - 2 && y > 2 { SKIN_SHADE } else { cloth };
        }
        let face_area = x >= 1 && x < w - 1 && y >= 2;
        match (face_area, x, y) {
            (false, ..) if y == 1 && x > 0 && x < w - 1 => CLOAK_DARK,
            (false, ..) => cloth,
            (_, 2 | 6, 4 | 5) => EYE,
            (_, 3..=5, 7) => MOUTH,
            (_, _, 2) => SKIN_SHADE,
            _ => SKIN,
        }
    });

    // The point of the hood sticking out behind.
    skin.all(Part::Hood, |face, x, y, _, _| speckle(x, y, 10 + face, CLOAK_DARK, [26, 56, 66, 255], CLOAK));

    // Body: cloak, a belt with a buckle, and backpack straps over the shoulders.
    skin.all(Part::Body, |face, x, y, w, h| {
        let cloth = speckle(x, y, 20 + face, CLOAK, CLOAK_DARK, CLOAK_LIGHT);
        if face >= 4 {
            return cloth;
        }
        if y == h - 4 || y == h - 3 {
            return if face == 0 && (x == w / 2 || x == w / 2 - 1) && y == h - 4 { BUCKLE } else { LEATHER_DARK };
        }
        if face == 0 && (x == 1 || x == w - 2) && y < h - 4 {
            return LEATHER;
        }
        if face == 0 && y < 2 {
            return SCARF_DARK;
        }
        cloth
    });

    // Arms: a cloak sleeve with a leather glove.
    skin.all(Part::Arm, |face, x, y, _, h| {
        if face == 5 || (face < 4 && y >= h - 3) {
            return if face < 4 && y == h - 3 { LEATHER_DARK } else { LEATHER };
        }
        if face == 4 {
            return CLOAK_DARK;
        }
        speckle(x, y, 30 + face, CLOAK, CLOAK_DARK, CLOAK_LIGHT)
    });

    // Legs: dark trousers and boots.
    skin.all(Part::Leg, |face, x, y, _, h| {
        if face == 4 {
            return PANTS_DARK;
        }
        if face == 5 || y >= h - 3 {
            return if y == h - 3 && face < 4 { LEATHER_DARK } else { BOOT };
        }
        speckle(x, y, 40 + face, PANTS, PANTS_DARK, [78, 90, 118, 255])
    });

    // Backpack: leather with a flap and a buckle.
    skin.all(Part::Pack, |face, x, y, w, _| {
        if face == 1 && y == 3 {
            return LEATHER_DARK;
        }
        if face == 1 && y == 4 && x == w / 2 {
            return BUCKLE;
        }
        speckle(x, y, 50 + face, LEATHER, LEATHER_DARK, [150, 104, 66, 255])
    });

    // Scarf: orange with a lighter stripe.
    skin.all(Part::Neck, |face, x, y, _, _| {
        if face == 4 || face == 5 {
            return SCARF_DARK;
        }
        if y == 1 {
            SCARF_STRIPE
        } else {
            speckle(x, y, 60 + face, SCARF, SCARF_DARK, SCARF_STRIPE)
        }
    });
    skin.all(Part::Tail, |face, x, y, _, h| if y == h / 2 && face < 4 { SCARF_STRIPE } else { speckle(x, y, 70 + face, SCARF, SCARF_DARK, SCARF_STRIPE) });

    skin.pixels
}

// ---- the pose ----

/// Everything the animation depends on.
#[derive(Clone, Copy, Default, Debug)]
pub struct Motion {
    /// Blocks per second on the ground plane.
    pub speed: f32,
    /// Walk cycle in radians.
    pub phase: f32,
    /// 0 standing, 1 crouching.
    pub crouch: f32,
    /// 0 on the ground, up to 1 jumping or falling.
    pub air: f32,
    pub flying: bool,
    /// Progress of the arm swing, 0 to 1, or None when not swinging.
    pub swing: Option<f32>,
    pub time: f32,
}

/// Rotations (around X, in radians; positive swings the front of the part up and forward).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Pose {
    pub arm_left: f32,
    pub arm_right: f32,
    pub arm_right_out: f32,
    pub leg_left: f32,
    pub leg_right: f32,
    pub lean: f32,
    pub bob: f32,
    pub scarf: f32,
    pub scarf_tip: f32,
}

pub fn pose(m: Motion) -> Pose {
    let amount = (m.speed / 4.0).clamp(0.0, 1.0);
    let step = m.phase.sin() * amount;
    let breathe = (m.time * 1.8).sin() * 0.03 * (1.0 - amount);
    let mut p = Pose {
        arm_left: step * 0.9 + breathe,
        arm_right: -step * 0.9 - breathe,
        arm_right_out: 0.0,
        leg_left: -step * 0.8,
        leg_right: step * 0.8,
        lean: amount * 0.08 + m.crouch * 0.3,
        bob: (m.phase * 2.0).cos().abs() * 0.04 * amount - m.crouch * 0.1,
        scarf: 0.25 + amount * 0.9 + (m.time * 5.0).sin() * 0.12 * (0.3 + amount),
        scarf_tip: 0.2 + (m.time * 6.5 + 1.0).sin() * 0.25 * (0.3 + amount),
    };
    if m.air > 0.0 {
        let a = m.air.clamp(0.0, 1.0);
        p.arm_left = p.arm_left * (1.0 - a) + 0.9 * a;
        p.arm_right = p.arm_right * (1.0 - a) + 0.9 * a;
        p.leg_left = p.leg_left * (1.0 - a) + 0.3 * a;
        p.leg_right = p.leg_right * (1.0 - a) - 0.2 * a;
        p.scarf += 0.5 * a;
    }
    if m.flying {
        p.lean += 0.35;
        p.arm_left = 0.2;
        p.arm_right = 0.2;
    }
    if let Some(t) = m.swing {
        // Up and over: a quick chop forward that comes back.
        let hit = (t * std::f32::consts::PI).sin();
        p.arm_right = 1.5 * hit + 0.3 * (1.0 - t);
        p.arm_right_out = 0.25 * hit;
    }
    p
}

// ---- the entities ----

#[derive(Component)]
struct Body;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Joint {
    Head,
    Torso,
    ArmLeft,
    ArmRight,
    LegLeft,
    LegRight,
    Scarf,
    ScarfTip,
}

/// How hard loose things (scarf, hair, capes) are blown back right now.
#[derive(Resource, Default)]
pub(crate) struct Sway(pub f32);

/// The arm shown in first person, on the camera.
#[derive(Component)]
struct ViewArm;

/// Animation memory.
#[derive(Component)]
struct Walker {
    last: Vec3,
    phase: f32,
    speed: f32,
    crouch: f32,
    air: f32,
    body_yaw: f32,
    swing: f32,
    held: bool,
    time: f32,
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Single<Entity, With<Player>>,
) {
    let mut image = Image::new(
        Extent3d { width: ATLAS as u32, height: ATLAS as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        skin_pixels(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::nearest());
    let skin = images.add(image);
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(skin.clone()),
        emissive: LinearRgba::gray(0.55),
        emissive_texture: Some(skin),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    });
    let mut mesh = |part| Mesh3d(meshes.add(part_mesh(part)));
    let m = || MeshMaterial3d(material.clone());
    let at = |x: f32, y: f32, z: f32| Transform::from_translation(Vec3::new(x, y, z) * PX);

    // The pivots sit at the joints; the boxes hang off them.
    let root = commands.spawn((Body, Walker::default(), Transform::default(), Visibility::Hidden)).id();
    let torso = commands.spawn((Joint::Torso, at(0.0, 11.0, 0.0), Visibility::Inherited)).id();
    commands.entity(root).add_child(torso);
    let spawn = |commands: &mut Commands, parent: Entity, joint: Joint, pivot: Vec3, offset: Vec3, mesh: Mesh3d| {
        let pivot = commands.spawn((joint, Transform::from_translation(pivot * PX), Visibility::Inherited)).id();
        let shape = commands.spawn((mesh, m(), Transform::from_translation(offset * PX), Visibility::Inherited)).id();
        commands.entity(pivot).add_child(shape);
        commands.entity(parent).add_child(pivot);
        pivot
    };
    // Pivot positions are relative to the parent: the torso pivot is at the hips (y = 11).
    commands.entity(torso).with_children(|c| {
        c.spawn((mesh(Part::Body), m(), at(0.0, 6.0, 0.0)));
        c.spawn((mesh(Part::Pack), m(), at(0.0, 7.5, 3.5)));
        c.spawn((mesh(Part::Neck), m(), at(0.0, 11.5, 0.0)));
    });
    let head = spawn(&mut commands, torso, Joint::Head, Vec3::new(0.0, 12.0, 0.0), Vec3::new(0.0, 4.5, 0.0), mesh(Part::Head));
    commands.entity(head).with_children(|c| {
        c.spawn((mesh(Part::Hood), m(), at(0.0, 7.0, 5.5)));
    });
    spawn(&mut commands, torso, Joint::ArmRight, Vec3::new(6.0, 11.0, 0.0), Vec3::new(0.0, -5.0, 0.0), mesh(Part::Arm));
    spawn(&mut commands, torso, Joint::ArmLeft, Vec3::new(-6.0, 11.0, 0.0), Vec3::new(0.0, -5.0, 0.0), mesh(Part::Arm));
    let scarf = spawn(&mut commands, torso, Joint::Scarf, Vec3::new(0.0, 11.5, 3.5), Vec3::new(0.0, -2.5, 0.5), mesh(Part::Tail));
    spawn(&mut commands, scarf, Joint::ScarfTip, Vec3::new(0.0, -5.0, 0.0), Vec3::new(0.0, -2.5, 0.0), mesh(Part::Tail));
    // The legs hang from the hips of the root, not the torso, so leaning does not tilt them.
    for (joint, x) in [(Joint::LegRight, 2.0), (Joint::LegLeft, -2.0)] {
        spawn(&mut commands, root, joint, Vec3::new(x, 11.0, 0.0), Vec3::new(0.0, -5.5, 0.0), mesh(Part::Leg));
    }

    // First person: just the right arm, low on the right of the view.
    let arm = commands
        .spawn((
            ViewArm,
            Mesh3d(meshes.add(part_mesh(Part::Arm))),
            m(),
            Transform::from_translation(Vec3::new(0.42, -0.42, -0.6)).with_scale(Vec3::splat(1.0)),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(*camera).add_child(arm);
}

impl Default for Walker {
    fn default() -> Self {
        Walker { last: Vec3::NAN, phase: 0.0, speed: 0.0, crouch: 0.0, air: 0.0, body_yaw: 0.0, swing: 1.0, held: false, time: 0.0 }
    }
}

/// Moves the body to the player, turns it, and poses the joints.
#[allow(clippy::too_many_arguments)]
fn animate(
    time: Res<Time>,
    view: Res<View>,
    mut sway: ResMut<Sway>,
    intent: Res<Intent>,
    player: Single<&Player>,
    body: Single<(&mut Transform, &mut Walker, &mut Visibility), With<Body>>,
    mut joints: Query<(&Joint, &mut Transform), (Without<Body>, Without<ViewArm>)>,
    view_arm: Single<(&mut Transform, &mut Visibility), (With<ViewArm>, Without<Body>, Without<Joint>)>,
) {
    let dt = time.delta_secs().max(1e-4);
    let (mut transform, mut walker, mut visibility) = body.into_inner();
    let feet = player.feet();
    if !walker.last.is_finite() {
        walker.last = feet;
        walker.body_yaw = player.yaw();
    }
    let velocity = (feet - walker.last) / dt;
    walker.last = feet;
    let flat = Vec2::new(velocity.x, velocity.z);
    let speed = flat.length().min(20.0);
    walker.speed += (speed - walker.speed) * (dt * 10.0).min(1.0);
    walker.phase += walker.speed * dt * 2.2;
    walker.time += dt;
    let crouching = player.height() < crate::world::STAND_HEIGHT - 0.1;
    walker.crouch += (crouching as i32 as f32 - walker.crouch) * (dt * 12.0).min(1.0);
    let airborne = !player.grounded() && !player.flying() && velocity.y.abs() > 0.5;
    walker.air += (airborne as i32 as f32 - walker.air) * (dt * 10.0).min(1.0);

    // The body turns toward where you walk, and follows the head when it turns too far.
    let look = player.yaw();
    if flat.length() > 0.5 && !player.flying() {
        let heading = (-flat.x).atan2(-flat.y);
        walker.body_yaw = turn_toward(walker.body_yaw, heading, dt * 9.0);
    }
    let gap = wrap(look - walker.body_yaw);
    if gap.abs() > 1.2 {
        walker.body_yaw = look - gap.signum() * 1.2;
    }

    // Swing the arm when Break is held (over and over) or Place is tapped (once).
    let breaking = intent.held[Action::Break as usize];
    if intent.pressed[Action::Place as usize] || (breaking && walker.swing >= 1.0) || (breaking && !walker.held) {
        walker.swing = 0.0;
    }
    walker.held = breaking;
    walker.swing = (walker.swing + dt * 3.2).min(1.0);
    let swing = (walker.swing < 1.0).then_some(walker.swing);

    let motion = Motion {
        speed: walker.speed,
        phase: walker.phase,
        crouch: walker.crouch,
        air: walker.air,
        flying: player.flying(),
        swing,
        time: walker.time,
    };
    let p = pose(motion);
    sway.0 = p.scarf;

    transform.translation = feet;
    transform.rotation = Quat::from_rotation_y(walker.body_yaw);
    *visibility = if view.third { Visibility::Inherited } else { Visibility::Hidden };
    let head_turn = wrap(look - walker.body_yaw);
    for (joint, mut t) in &mut joints {
        t.rotation = match joint {
            Joint::Torso => Quat::from_rotation_x(-p.lean),
            Joint::Head => Quat::from_rotation_y(head_turn) * Quat::from_rotation_x(player.pitch().clamp(-1.2, 1.2) + p.lean),
            Joint::ArmLeft => Quat::from_rotation_x(p.arm_left),
            Joint::ArmRight => Quat::from_rotation_z(p.arm_right_out) * Quat::from_rotation_x(p.arm_right),
            Joint::LegLeft => Quat::from_rotation_x(p.leg_left),
            Joint::LegRight => Quat::from_rotation_x(p.leg_right),
            Joint::Scarf => Quat::from_rotation_x(-p.scarf),
            Joint::ScarfTip => Quat::from_rotation_x(-p.scarf_tip),
        };
        if *joint == Joint::Torso {
            t.translation = Vec3::new(0.0, 11.0 + p.bob / PX, 0.0) * PX - Vec3::Y * walker.crouch * 2.0 * PX;
        }
    }

    // The arm in first person: bobs with the steps and swings like the real one.
    let (mut arm, mut arm_visible) = view_arm.into_inner();
    *arm_visible = if view.third { Visibility::Hidden } else { Visibility::Inherited };
    let bob = (walker.phase * 2.0).sin() * 0.012 * (walker.speed / 4.0).clamp(0.0, 1.0);
    let hit = p.arm_right.abs() / 1.5;
    arm.translation = Vec3::new(0.34, -0.5 + bob + hit * 0.1, -0.5 - hit * 0.12);
    arm.rotation = Quat::from_rotation_x(1.25 - hit * 0.9) * Quat::from_rotation_y(0.18) * Quat::from_rotation_z(-0.12);
}

fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn turn_toward(from: f32, to: f32, amount: f32) -> f32 {
    from + wrap(to - from) * amount.min(1.0)
}

/// Floats the camera behind the player in third person, stopping short of walls.
fn third_person(view: Res<View>, terrain: Res<Terrain>, camera: Single<&mut Transform, With<Player>>) {
    if !view.third {
        return;
    }
    let mut transform = camera.into_inner();
    let eye = transform.translation;
    let back = *transform.back() + Vec3::Y * 0.12;
    let back = if view.front { -back } else { back }.normalize();
    let mut reach = 0.0;
    while reach < THIRD_DISTANCE {
        let next = reach + 0.15;
        let point = eye + back * next;
        if terrain.world.solid(point.floor().as_ivec3()) {
            break;
        }
        reach = next;
    }
    transform.translation = eye + back * (reach - 0.1).max(0.0);
    if view.front {
        transform.look_at(eye - Vec3::Y * 0.2, Vec3::Y);
    }
}

const THIRD_DISTANCE: f32 = 3.6;

fn toggle(intent: Res<Intent>, mut view: ResMut<View>) {
    if intent.pressed[Action::View as usize] {
        view.third = !view.third;
    }
}

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        let third = std::env::var("YW_THIRD").ok();
        app.init_resource::<Sway>().insert_resource(View { third: third.is_some(), front: third.as_deref() == Some("front") })
            .add_systems(PostStartup, setup)
            .add_systems(Update, (toggle, animate.after(crate::player::move_player)).chain())
            .add_systems(Update, third_person.after(crate::player::edit_blocks).after(animate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_net_regions_never_overlap_or_leave_the_atlas() {
        let parts = [Part::Head, Part::Hood, Part::Body, Part::Arm, Part::Leg, Part::Pack, Part::Neck, Part::Tail];
        let mut owner = vec![None; ATLAS * ATLAS];
        for part in parts {
            let (size, at) = layout(part);
            let [nw, nh] = net(size);
            assert!(at[0] + nw <= ATLAS && at[1] + nh <= ATLAS, "{part:?} leaves the atlas");
            for f in faces(size) {
                let [u, v, w, h] = f.region;
                for y in v..v + h {
                    for x in u..u + w {
                        let cell = &mut owner[(at[1] + y) * ATLAS + at[0] + x];
                        assert!(cell.is_none(), "{part:?} overlaps {:?} at {x},{y}", cell);
                        *cell = Some(part);
                    }
                }
            }
        }
    }

    #[test]
    fn faces_point_outward() {
        for f in faces([4, 12, 4]) {
            assert!((f.outward.length() - 1.0).abs() < 1e-5);
            // The face's center is on the side its normal points to.
            let center = f.corner + f.right * f.region[2] as f32 * 0.5 + f.down * f.region[3] as f32 * 0.5;
            assert!(center.dot(f.outward) > 0.0, "{:?}", f.outward);
        }
        let outward: Vec<Vec3> = faces([4, 12, 4]).iter().map(|f| f.outward).collect();
        for axis in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            assert_eq!(outward.iter().filter(|o| o.abs_diff_eq(axis, 1e-5)).count(), 1, "{axis}");
        }
    }

    #[test]
    fn the_skin_has_no_holes() {
        let pixels = skin_pixels();
        assert_eq!(pixels.len(), ATLAS * ATLAS * 4);
        let parts = [Part::Head, Part::Hood, Part::Body, Part::Arm, Part::Leg, Part::Pack, Part::Neck, Part::Tail];
        for part in parts {
            let (size, at) = layout(part);
            for f in faces(size) {
                let [u, v, w, h] = f.region;
                for y in v..v + h {
                    for x in u..u + w {
                        assert_eq!(pixels[((at[1] + y) * ATLAS + at[0] + x) * 4 + 3], 255, "{part:?} {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_body_is_about_as_tall_as_the_player() {
        let height = 11.0 + 12.0 + 9.0;
        assert!((height * PX - crate::world::STAND_HEIGHT).abs() < 1e-4);
    }

    #[test]
    fn walking_swings_opposite_limbs() {
        let walk = pose(Motion { speed: 4.5, phase: 1.0, ..default() });
        assert!(walk.arm_left * walk.leg_right > 0.0, "an arm swings with the opposite leg: {walk:?}");
        assert!(walk.arm_left * walk.arm_right < 0.0);
        assert!(walk.leg_left * walk.leg_right < 0.0);
        let still = pose(Motion::default());
        assert!(still.arm_left.abs() < 0.05 && still.leg_left == 0.0);
    }

    #[test]
    fn the_arm_swing_goes_out_and_comes_back() {
        let at = |t| pose(Motion { swing: Some(t), ..default() }).arm_right;
        assert!(at(0.5) > at(0.05) && at(0.5) > at(0.95), "{} {} {}", at(0.05), at(0.5), at(0.95));
        assert!(at(0.5) > 1.0);
    }

    #[test]
    fn crouching_leans_and_lowers() {
        let up = pose(Motion::default());
        let down = pose(Motion { crouch: 1.0, ..default() });
        assert!(down.lean > up.lean && down.bob < up.bob);
    }

    #[test]
    fn turning_takes_the_short_way() {
        assert!((wrap(3.5) - (3.5 - std::f32::consts::TAU)).abs() < 1e-5);
        let t = turn_toward(3.0, -3.0, 0.5);
        assert!(t > 3.0, "{t}");
    }

    #[test]
    fn meshes_have_matching_buffers() {
        for part in [Part::Head, Part::Body, Part::Arm, Part::Tail] {
            let mesh = part_mesh(part);
            assert_eq!(mesh.count_vertices(), 24);
            assert_eq!(mesh.indices().unwrap().len(), 36);
        }
    }
}
