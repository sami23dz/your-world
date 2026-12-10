//! 3D clothes and hair. A piece is a few boxes with their own texture, fixed to one body part and
//! optionally swinging in the wind. The game ships a few; mods add more in `outfits/`.
//!
//! A mod piece is `outfits/<id>.toml` plus `outfits/<id>.png` (at most 64x64):
//! ```text
//! name   = "Long hair"
//! slot   = "hair"                # hair, hat, top, legs, shoes or back
//! attach = "head"                # head, body, arm_left, arm_right, leg_left, leg_right
//! hinge  = "0 8 5"               # where it swings from, in pixels from the body part's joint
//! swing  = "0.5"                 # 0 = stiff
//! boxes  = ["-5 7 -5  10 3 10  0 0", "-5 -4 4.5  10 13 2  0 13"]   # x y z  w h d  u v
//! ```
//! Pixels are the body's pixels (the body is 32 tall). Y is up and Z is the back. A box's corner
//! is x y z, its size w h d, and u v is where its unfolded net starts in the png.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::character::{Joint, MeshBuf, PX, Rgba, Sway, faces};

pub const SLOTS: [&str; 6] = ["hair", "hat", "top", "legs", "shoes", "back"];
const MAX_BOXES: usize = 16;
const MAX_TEXTURE: u32 = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attach {
    Head,
    Body,
    ArmLeft,
    ArmRight,
    LegLeft,
    LegRight,
}

impl Attach {
    fn parse(text: &str) -> Option<Attach> {
        Some(match text {
            "head" => Attach::Head,
            "body" => Attach::Body,
            "arm_left" => Attach::ArmLeft,
            "arm_right" => Attach::ArmRight,
            "leg_left" => Attach::LegLeft,
            "leg_right" => Attach::LegRight,
            _ => return None,
        })
    }

    fn joint(self) -> Joint {
        match self {
            Attach::Head => Joint::Head,
            Attach::Body => Joint::Torso,
            Attach::ArmLeft => Joint::ArmLeft,
            Attach::ArmRight => Joint::ArmRight,
            Attach::LegLeft => Joint::LegLeft,
            Attach::LegRight => Joint::LegRight,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PieceBox {
    pub corner: [f32; 3],
    pub size: [usize; 3],
    pub uv: [usize; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: String,
    pub name: String,
    pub slot: String,
    pub attach: Attach,
    pub hinge: [f32; 3],
    pub swing: f32,
    pub boxes: Vec<PieceBox>,
    /// Texture size and RGBA pixels.
    pub texture: [usize; 2],
    pub pixels: Vec<u8>,
}

fn numbers<const N: usize>(text: &str, what: &str) -> Result<[f32; N], String> {
    let values: Vec<f32> = text.split_whitespace().map(|t| t.parse::<f32>().map_err(|_| format!("{what}: '{t}' is not a number"))).collect::<Result<_, _>>()?;
    let count = values.len();
    values.try_into().map_err(|_| format!("{what}: needs {N} numbers, has {count}"))
}

/// Reads a piece from its `.toml` text and `.png` bytes.
pub fn parse(id: &str, text: &str, png: &[u8]) -> Result<Piece, String> {
    use crate::package::{parse_list, parse_string, strip_comment};
    let (w, h, pixels) = crate::package::decode_png_any(png, MAX_TEXTURE).map_err(|e| format!("texture {e}"))?;
    let mut piece = Piece {
        id: id.into(),
        name: id.into(),
        slot: String::new(),
        attach: Attach::Head,
        hinge: [0.0; 3],
        swing: 0.0,
        boxes: Vec::new(),
        texture: [w as usize, h as usize],
        pixels,
    };
    let mut attached = false;
    for (n, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let at = n + 1;
        let Some((key, value)) = line.split_once('=') else { return Err(format!("line {at}: expected key = value")) };
        let (key, value) = (key.trim(), value.trim());
        let string = || parse_string(value).ok_or(format!("line {at}: {key} must be text in quotes"));
        match key {
            "name" => piece.name = string()?,
            "slot" => piece.slot = string()?,
            "attach" => {
                let name = string()?;
                piece.attach = Attach::parse(&name).ok_or(format!("line {at}: attach '{name}' is not a body part"))?;
                attached = true;
            }
            "hinge" => piece.hinge = numbers(&string()?, &format!("line {at}: hinge"))?,
            "swing" => piece.swing = numbers::<1>(&string()?, &format!("line {at}: swing"))?[0].clamp(0.0, 2.0),
            "boxes" => {
                let list = parse_list(value).ok_or(format!("line {at}: boxes must be a list of texts"))?;
                for item in list {
                    let v: [f32; 8] = numbers(&item, &format!("line {at}: box"))?;
                    let size = [v[3], v[4], v[5]];
                    if size.iter().any(|s| s.fract() != 0.0 || !(1.0..=32.0).contains(s)) || v[6].fract() != 0.0 || v[7].fract() != 0.0 || v[6] < 0.0 || v[7] < 0.0 {
                        return Err(format!("line {at}: box sizes must be whole numbers from 1 to 32, u and v whole and not negative"));
                    }
                    piece.boxes.push(PieceBox { corner: [v[0], v[1], v[2]], size: size.map(|s| s as usize), uv: [v[6] as usize, v[7] as usize] });
                }
            }
            _ => {}
        }
    }
    if !SLOTS.contains(&piece.slot.as_str()) {
        return Err(format!("slot '{}' must be one of {}", piece.slot, SLOTS.join(", ")));
    }
    if !attached {
        return Err("attach is missing".into());
    }
    if piece.boxes.is_empty() || piece.boxes.len() > MAX_BOXES {
        return Err(format!("needs 1 to {MAX_BOXES} boxes"));
    }
    for b in &piece.boxes {
        let [w, h, d] = b.size;
        if b.uv[0] + 2 * (w + d) > piece.texture[0] || b.uv[1] + h + d > piece.texture[1] {
            return Err(format!("a box's unfolded net does not fit in the {}x{} texture", piece.texture[0], piece.texture[1]));
        }
    }
    Ok(piece)
}

/// Reads every `outfits/<id>.toml` of a package. Problems become notes; the piece is skipped.
pub fn read_folder(dir: &Path, out: &mut Vec<Piece>, notes: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir.join("outfits")) else { return };
    let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
    files.sort();
    for path in files {
        let id = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let result = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| Ok((t, std::fs::read(path.with_extension("png")).map_err(|e| format!("{id}.png: {e}"))?)))
            .and_then(|(t, png)| parse(&id, &t, &png));
        match result {
            Ok(piece) => out.push(piece),
            Err(why) => notes.push(format!("outfit {id} ignored: {why}")),
        }
    }
}

// ---- the pieces the game ships ----

fn noise(x: usize, y: usize, salt: usize) -> u32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ (salt as u32).wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^ (n >> 16)
}

struct Sheet {
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}

impl Sheet {
    fn new(w: usize, h: usize, base: impl Fn(usize, usize) -> Rgba) -> Sheet {
        let mut pixels = vec![0; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                pixels[(y * w + x) * 4..][..4].copy_from_slice(&base(x, y));
            }
        }
        Sheet { w, h, pixels }
    }

    /// Repaints some pixels of one face of a box: `paint` gets (x, y, width, height) inside the face.
    fn face(&mut self, at: [usize; 2], size: [usize; 3], index: usize, paint: impl Fn(usize, usize, usize, usize) -> Option<Rgba>) {
        let [u, v, w, h] = faces(size)[index].region;
        for y in 0..h {
            for x in 0..w {
                if let Some(c) = paint(x, y, w, h) {
                    self.pixels[((at[1] + v + y) * self.w + at[0] + u + x) * 4..][..4].copy_from_slice(&c);
                }
            }
        }
    }
}

fn piece(id: &str, name: &str, slot: &str, attach: Attach, hinge: [f32; 3], swing: f32, boxes: &[([f32; 3], [usize; 3], [usize; 2])], sheet: Sheet) -> Piece {
    Piece {
        id: id.into(),
        name: name.into(),
        slot: slot.into(),
        attach,
        hinge,
        swing,
        boxes: boxes.iter().map(|&(corner, size, uv)| PieceBox { corner, size, uv }).collect(),
        texture: [sheet.w, sheet.h],
        pixels: sheet.pixels,
    }
}

fn long_hair() -> Piece {
    let strand = |x: usize, y: usize| -> Rgba {
        let n = noise(x, y / 3, 1) % 7;
        let tone = [[96, 58, 34], [110, 68, 40], [124, 78, 46], [84, 50, 30]][((x * 3 + n as usize) % 4).min(3)];
        let shine = if noise(x, y, 2) % 23 == 0 { 22 } else { 0 };
        [tone[0] + shine, tone[1] + shine, tone[2] + shine, 255]
    };
    let boxes = [
        ([-5.0, 6.5, -5.0], [10, 3, 10], [0, 0]),
        ([-5.0, -4.0, 4.5], [10, 13, 2], [0, 13]),
        ([-5.5, 1.0, -2.0], [1, 8, 4], [40, 0]),
        ([4.5, 1.0, -2.0], [1, 8, 4], [40, 13]),
    ];
    piece("long_hair", "Long hair", "hair", Attach::Head, [0.0, 8.0, 5.0], 0.5, &boxes, Sheet::new(64, 32, strand))
}

fn cape() -> Piece {
    const RED: Rgba = [150, 40, 52, 255];
    const GOLD: Rgba = [232, 190, 92, 255];
    let mut sheet = Sheet::new(32, 32, |x, y| {
        let c = if (x + y) % 2 == 0 { 0 } else { 10 };
        let k = (noise(x, y, 3) % 9) as u8;
        [RED[0] - c - k, RED[1] - c / 2, RED[2] - c / 2, 255]
    });
    let (at, size) = ([0, 0], [9, 15, 1]);
    for index in 0..4 {
        sheet.face(at, size, index, |_, y, _, h| (y + 2 >= h).then_some(GOLD));
    }
    // A small gold diamond on the back.
    sheet.face(at, size, 1, |x, y, w, _| {
        let (dx, dy) = (x.abs_diff(w / 2), y.abs_diff(6));
        (dx + dy <= 2 && dx + dy != 1).then_some(GOLD)
    });
    piece("cape", "Short cape", "back", Attach::Body, [0.0, 12.0, 5.0], 0.45, &[([-4.5, -3.0, 5.0], size, at)], sheet)
}

fn straw_hat() -> Piece {
    const STRAW: Rgba = [226, 190, 104, 255];
    let weave = |x: usize, y: usize| -> Rgba {
        let d = if (x / 2 + y) % 2 == 0 { 0 } else { 22 };
        let k = (noise(x, y, 4) % 11) as u8;
        [STRAW[0] - d - k, STRAW[1] - d - k, STRAW[2] - d - k / 2, 255]
    };
    let mut sheet = Sheet::new(64, 32, weave);
    for index in 0..4 {
        sheet.face([0, 0], [8, 4, 8], index, |_, y, _, h| (y + 1 == h).then_some([150, 48, 48, 255]));
    }
    let boxes = [([-4.0, 10.0, -4.0], [8, 4, 8], [0, 0]), ([-7.0, 9.0, -7.0], [14, 1, 14], [0, 12])];
    piece("straw_hat", "Straw hat", "hat", Attach::Head, [0.0, 9.0, 0.0], 0.0, &boxes, sheet)
}

pub fn builtin() -> Vec<Piece> {
    vec![long_hair(), cape(), straw_hat()]
}

// ---- wearing them ----

/// What the player wears: slot -> piece id. `listing` is what can be worn in this world.
#[derive(Resource, Default)]
pub struct Outfit {
    pub worn: HashMap<String, String>,
    pub listing: Vec<(String, String, String)>,
}

impl Outfit {
    pub fn describe(&self) -> String {
        let mut lines = Vec::new();
        for slot in SLOTS {
            let options: Vec<&str> = self.listing.iter().filter(|(s, ..)| s == slot).map(|(_, id, _)| id.as_str()).collect();
            let on = self.worn.get(slot).map_or("nothing", String::as_str);
            let options = if options.is_empty() { "no pieces".to_string() } else { options.join(", ") };
            lines.push(format!("{slot}: {on}  (can wear: {options})"));
        }
        lines.join("\n")
    }

    pub fn wear(&mut self, slot: &str, id: &str) -> Result<String, String> {
        if !SLOTS.contains(&slot) {
            return Err(format!("Slot must be one of {}.", SLOTS.join(", ")));
        }
        if id == "none" {
            self.worn.remove(slot);
            return Ok(format!("Took off the {slot}."));
        }
        match self.listing.iter().find(|(s, i, _)| s == slot && i == id) {
            Some((_, _, name)) => {
                let name = name.clone();
                self.worn.insert(slot.into(), id.into());
                Ok(format!("Now wearing: {name}."))
            }
            None => Err(format!("No {slot} piece called {id}. Try /wear to see them.")),
        }
    }

    /// Reads `YW_OUTFIT=hair=long_hair,back=cape`, or the default look.
    fn from_env() -> Outfit {
        let text = std::env::var("YW_OUTFIT").unwrap_or_else(|_| "hair=long_hair,back=cape".into());
        let worn = text.split(',').filter_map(|p| p.split_once('=')).map(|(s, i)| (s.trim().to_string(), i.trim().to_string())).collect();
        Outfit { worn, listing: Vec::new() }
    }
}

/// A shape put on the body by `apply`; removed and rebuilt when the outfit changes.
#[derive(Component)]
struct Worn;

/// Blown back by `Sway`, around its own pivot.
#[derive(Component)]
struct Swing(f32);

#[allow(clippy::too_many_arguments)]
fn apply(
    mut commands: Commands,
    mut outfit: ResMut<Outfit>,
    rules: Option<Res<crate::Rules>>,
    joints: Query<(Entity, &Joint)>,
    worn: Query<Entity, With<Worn>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ready: Local<bool>,
) {
    let changed = outfit.is_changed() || rules.as_ref().is_some_and(|r| r.is_changed());
    if joints.is_empty() || (*ready && !changed) {
        return;
    }
    *ready = true;
    let mut pieces = builtin();
    if let Some(rules) = &rules {
        for p in &rules.0.outfits {
            pieces.retain(|q| !(q.id == p.id && q.slot == p.slot));
            pieces.push(p.clone());
        }
    }
    let outfit = outfit.bypass_change_detection();
    outfit.listing = pieces.iter().map(|p| (p.slot.clone(), p.id.clone(), p.name.clone())).collect();
    for entity in &worn {
        commands.entity(entity).despawn();
    }
    for (slot, id) in &outfit.worn {
        let Some(piece) = pieces.iter().find(|p| &p.slot == slot && &p.id == id) else { continue };
        let Some((parent, _)) = joints.iter().find(|(_, j)| **j == piece.attach.joint()) else { continue };
        let hinge = Vec3::from(piece.hinge);
        let mut buf = MeshBuf::default();
        for b in &piece.boxes {
            let center = Vec3::from(b.corner) + Vec3::new(b.size[0] as f32, b.size[1] as f32, b.size[2] as f32) * 0.5 - hinge;
            buf.add_box(b.size, b.uv, piece.texture, center);
        }
        let mut image = Image::new(
            Extent3d { width: piece.texture[0] as u32, height: piece.texture[1] as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            piece.pixels.clone(),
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
            alpha_mode: AlphaMode::Mask(0.5),
            ..default()
        });
        let shape = commands.spawn((Mesh3d(meshes.add(buf.build())), MeshMaterial3d(material), Transform::default(), Visibility::Inherited)).id();
        let pivot = commands.spawn((Worn, Swing(piece.swing), Transform::from_translation(hinge * PX), Visibility::Inherited)).id();
        commands.entity(pivot).add_child(shape);
        commands.entity(parent).add_child(pivot);
    }
}

fn swing(sway: Res<Sway>, mut pieces: Query<(&Swing, &mut Transform)>) {
    for (swing, mut t) in &mut pieces {
        t.rotation = Quat::from_rotation_x(-swing.0 * sway.0);
    }
}

pub struct OutfitPlugin;

impl Plugin for OutfitPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Outfit::from_env()).add_systems(Update, (apply, swing).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut enc = png::Encoder::new(&mut bytes, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&vec![255; (w * h * 4) as usize]).unwrap();
        bytes
    }

    const GOOD: &str = "name = \"Scarf\"\nslot = \"back\"\nattach = \"body\"\nhinge = \"0 12 2\"\nswing = \"0.3\"\nboxes = [\"-4 0 2  8 10 1  0 0\"]\n";

    #[test]
    fn a_good_piece_parses() {
        let p = parse("scarf", GOOD, &png(32, 32)).unwrap();
        assert_eq!((p.name.as_str(), p.slot.as_str(), p.attach), ("Scarf", "back", Attach::Body));
        assert_eq!(p.boxes, vec![PieceBox { corner: [-4.0, 0.0, 2.0], size: [8, 10, 1], uv: [0, 0] }]);
        assert_eq!((p.hinge, p.swing), ([0.0, 12.0, 2.0], 0.3));
    }

    #[test]
    fn bad_pieces_say_why() {
        let tex = png(32, 32);
        assert!(parse("a", &GOOD.replace("back", "feet"), &tex).unwrap_err().contains("slot"));
        assert!(parse("a", &GOOD.replace("body", "tail"), &tex).unwrap_err().contains("attach"));
        assert!(parse("a", &GOOD.replace("8 10 1", "8 10 1.5"), &tex).unwrap_err().contains("whole numbers"));
        assert!(parse("a", &GOOD.replace("0 0\"", "30 0\""), &tex).unwrap_err().contains("fit"));
        assert!(parse("a", GOOD, &png(128, 128)).unwrap_err().contains("texture"));
        assert!(parse("a", "slot = \"back\"\nboxes = [\"0 0 0 1 1 1 0 0\"]\n", &tex).unwrap_err().contains("attach"));
    }

    #[test]
    fn built_in_pieces_are_valid_and_fit_their_textures() {
        for p in builtin() {
            assert!(SLOTS.contains(&p.slot.as_str()), "{}", p.id);
            assert_eq!(p.pixels.len(), p.texture[0] * p.texture[1] * 4, "{}", p.id);
            for b in &p.boxes {
                let [w, h, d] = b.size;
                assert!(b.uv[0] + 2 * (w + d) <= p.texture[0] && b.uv[1] + h + d <= p.texture[1], "{} net does not fit", p.id);
            }
            assert!(p.pixels.chunks(4).all(|c| c[3] == 255), "{} has holes", p.id);
        }
    }

    #[test]
    fn wearing_checks_slot_and_piece() {
        let mut o = Outfit { worn: Default::default(), listing: builtin().iter().map(|p| (p.slot.clone(), p.id.clone(), p.name.clone())).collect() };
        assert!(o.wear("hat", "straw_hat").is_ok());
        assert_eq!(o.worn.get("hat").map(String::as_str), Some("straw_hat"));
        assert!(o.wear("hair", "straw_hat").is_err());
        assert!(o.wear("feet", "none").is_err());
        assert!(o.wear("hat", "none").is_ok() && o.worn.is_empty());
        assert!(o.describe().contains("hair: nothing"));
    }

    #[test]
    fn a_mod_folder_adds_a_piece() {
        let dir = std::env::temp_dir().join(format!("yw-outfit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("outfits")).unwrap();
        std::fs::write(dir.join("outfits/scarf.toml"), GOOD).unwrap();
        std::fs::write(dir.join("outfits/scarf.png"), png(32, 32)).unwrap();
        std::fs::write(dir.join("outfits/broken.toml"), "slot = \"nope\"").unwrap();
        std::fs::write(dir.join("outfits/broken.png"), png(8, 8)).unwrap();
        let (mut out, mut notes) = (Vec::new(), Vec::new());
        read_folder(&dir, &mut out, &mut notes);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "scarf");
        assert_eq!(notes.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
