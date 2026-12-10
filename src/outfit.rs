//! 3D clothes and hair. A piece is a few boxes with their own texture, grouped into parts that are
//! each fixed to one body part and optionally swing in the wind. The game ships some; mods add
//! more in `outfits/`.
//!
//! A mod piece is `outfits/<id>.toml` plus `outfits/<id>.png` (at most 64x64):
//! ```text
//! name   = "Messy hair"
//! slot   = "hair"                # hair, hat, top, legs, shoes, back or neck
//! color  = "90 70 60"            # normal colour, multiplies the png (optional, default white)
//! attach = "head"                # starts a part: head, body, arm_left, arm_right, leg_left, leg_right
//! hinge  = "0 8 5"               # where this part swings from, in pixels from the body part's joint
//! swing  = "0.5"                 # 0 = stiff
//! boxes  = ["-5 7 -5  10 3 10  0 0", "-5 -4 4.5  10 13 2  0 13"]   # x y z  w h d  u v
//! attach = "arm_left"            # the next part (a piece can have several)
//! boxes  = [...]
//! ```
//! `hinge`, `swing` and `boxes` belong to the part started by the `attach` line above them.
//! Pixels are the body's pixels (the body is 32 tall). Y is up and Z is the back. A box's corner is
//! x y z, its size w h d, and u v is where its unfolded net starts in the png. Transparent pixels
//! are holes.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::character::{Joint, Looks, MeshBuf, PX, Rgba, Sway, ViewArm, faces};

pub const SLOTS: [&str; 7] = ["hair", "hat", "top", "legs", "shoes", "back", "neck"];
const MAX_BOXES: usize = 32;
const MAX_PARTS: usize = 8;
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

/// Boxes fixed to one body part that swing together.
#[derive(Clone, Debug, PartialEq)]
pub struct PiecePart {
    pub attach: Attach,
    pub hinge: [f32; 3],
    pub swing: f32,
    pub boxes: Vec<PieceBox>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: String,
    pub name: String,
    pub slot: String,
    /// The normal colour; the png is multiplied by it (and by the player's choice instead, if set).
    pub color: [u8; 3],
    pub parts: Vec<PiecePart>,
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
    let mut piece = Piece { id: id.into(), name: id.into(), slot: String::new(), color: [255; 3], parts: Vec::new(), texture: [w as usize, h as usize], pixels };
    // Lines before the first `attach` belong to the first part.
    let mut part = PiecePart { attach: Attach::Head, hinge: [0.0; 3], swing: 0.0, boxes: Vec::new() };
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
            "color" => piece.color = numbers::<3>(&string()?, &format!("line {at}: color"))?.map(|c| c.clamp(0.0, 255.0) as u8),
            "attach" => {
                let name = string()?;
                let attach = Attach::parse(&name).ok_or(format!("line {at}: attach '{name}' is not a body part"))?;
                if attached {
                    piece.parts.push(std::mem::replace(&mut part, PiecePart { attach, hinge: [0.0; 3], swing: 0.0, boxes: Vec::new() }));
                } else {
                    part.attach = attach;
                }
                attached = true;
            }
            "hinge" => part.hinge = numbers(&string()?, &format!("line {at}: hinge"))?,
            "swing" => part.swing = numbers::<1>(&string()?, &format!("line {at}: swing"))?[0].clamp(0.0, 2.0),
            "boxes" => {
                let list = parse_list(value).ok_or(format!("line {at}: boxes must be a list of texts"))?;
                for item in list {
                    let v: [f32; 8] = numbers(&item, &format!("line {at}: box"))?;
                    let size = [v[3], v[4], v[5]];
                    if size.iter().any(|s| s.fract() != 0.0 || !(1.0..=32.0).contains(s)) || v[6].fract() != 0.0 || v[7].fract() != 0.0 || v[6] < 0.0 || v[7] < 0.0 {
                        return Err(format!("line {at}: box sizes must be whole numbers from 1 to 32, u and v whole and not negative"));
                    }
                    part.boxes.push(PieceBox { corner: [v[0], v[1], v[2]], size: size.map(|s| s as usize), uv: [v[6] as usize, v[7] as usize] });
                }
            }
            _ => {}
        }
    }
    piece.parts.push(part);
    if !SLOTS.contains(&piece.slot.as_str()) {
        return Err(format!("slot '{}' must be one of {}", piece.slot, SLOTS.join(", ")));
    }
    if !attached {
        return Err("attach is missing".into());
    }
    let boxes: usize = piece.parts.iter().map(|p| p.boxes.len()).sum();
    if boxes == 0 || boxes > MAX_BOXES || piece.parts.len() > MAX_PARTS || piece.parts.iter().any(|p| p.boxes.is_empty()) {
        return Err(format!("needs 1 to {MAX_BOXES} boxes in at most {MAX_PARTS} parts, none empty"));
    }
    for b in piece.parts.iter().flat_map(|p| &p.boxes) {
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

/// A colour from a name (`black`, `teal`...) or `#rrggbb`.
pub fn parse_colour(text: &str) -> Option<[u8; 3]> {
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    }
    Some(match text {
        "black" => [34, 34, 40],
        "white" => [240, 240, 240],
        "grey" | "gray" => [128, 128, 134],
        "red" => [190, 48, 52],
        "orange" => [226, 130, 48],
        "yellow" => [236, 200, 70],
        "green" => [70, 150, 80],
        "teal" => [46, 120, 130],
        "blue" => [60, 100, 190],
        "navy" => [34, 46, 100],
        "purple" => [120, 70, 160],
        "pink" => [230, 130, 170],
        "brown" => [110, 74, 48],
        "tan" => [200, 160, 110],
        "blonde" => [220, 184, 110],
        "ginger" => [190, 96, 50],
        "pale" => [246, 214, 190],
        "light" => [236, 190, 154],
        "medium" => [198, 146, 104],
        "dark" => [120, 78, 54],
        "deep" => [76, 48, 36],
        _ => return None,
    })
}

// ---- the pieces the game ships ----

fn noise(x: usize, y: usize, salt: usize) -> u32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ (salt as u32).wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^ (n >> 16)
}

fn grey(v: u8) -> Rgba {
    [v, v, v, 255]
}

/// Plain cloth in greys (the piece's colour multiplies it), a little uneven.
fn cloth(x: usize, y: usize, salt: usize) -> Rgba {
    grey([226, 216, 206, 232][(noise(x, y, salt) % 4) as usize])
}

/// Packs the unfolded nets of boxes into a 64x64 texture, row by row.
struct Shelf {
    x: usize,
    y: usize,
    row: usize,
}

impl Shelf {
    fn new() -> Shelf {
        Shelf { x: 0, y: 0, row: 0 }
    }

    fn boxed(&mut self, corner: [f32; 3], size: [usize; 3]) -> PieceBox {
        let (w, h) = (2 * (size[0] + size[2]), size[1] + size[2]);
        if self.x + w > 64 {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }
        let uv = [self.x, self.y];
        self.x += w;
        self.row = self.row.max(h);
        PieceBox { corner, size, uv }
    }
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

    /// Repaints some pixels of a box; `paint` gets (face, x, y, width, height) and returns the new colour, if any.
    /// Faces are front, back, right, left, top, bottom.
    fn paint(&mut self, b: &PieceBox, paint: impl Fn(usize, usize, usize, usize, usize) -> Option<Rgba>) {
        for (index, face) in faces(b.size).iter().enumerate() {
            let [u, v, w, h] = face.region;
            for y in 0..h {
                for x in 0..w {
                    if let Some(c) = paint(index, x, y, w, h) {
                        self.pixels[((b.uv[1] + v + y) * self.w + b.uv[0] + u + x) * 4..][..4].copy_from_slice(&c);
                    }
                }
            }
        }
    }
}

fn part(attach: Attach, hinge: [f32; 3], swing: f32, boxes: Vec<PieceBox>) -> PiecePart {
    PiecePart { attach, hinge, swing, boxes }
}

fn finish(id: &str, name: &str, slot: &str, color: [u8; 3], parts: Vec<PiecePart>, sheet: Sheet) -> Piece {
    Piece { id: id.into(), name: name.into(), slot: slot.into(), color, parts, texture: [sheet.w, sheet.h], pixels: sheet.pixels }
}

fn messy_hair() -> Piece {
    let mut a = Shelf::new();
    let strand = |x: usize, y: usize| -> Rgba {
        let column = [150u8, 126, 168, 138][(x + y / 5) % 4];
        let n = (noise(x, y / 2, 1) % 5) as u8 * 6;
        grey(column.saturating_sub(n))
    };
    // The shape that stays put: a cap, the back, the sides and a ragged fringe.
    let still = vec![
        a.boxed([-5.0, 8.0, -5.0], [10, 2, 10]),
        a.boxed([-5.0, 1.5, 3.5], [10, 7, 2]),
        a.boxed([-5.0, 3.5, -1.5], [1, 5, 6]),
        a.boxed([4.0, 3.5, -1.5], [1, 5, 6]),
        a.boxed([-5.0, 7.0, -5.5], [10, 2, 1]),
        a.boxed([-3.0, 5.5, -5.5], [2, 2, 1]),
        a.boxed([0.0, 6.0, -5.5], [3, 1, 1]),
        a.boxed([3.0, 5.5, -5.5], [2, 2, 1]),
    ];
    // Locks that hang and swing.
    let locks = vec![
        a.boxed([-4.5, -3.5, 6.0], [3, 6, 1]),
        a.boxed([-1.5, -4.5, 6.0], [3, 7, 1]),
        a.boxed([1.5, -3.5, 6.0], [3, 6, 1]),
        a.boxed([-5.5, -1.0, 0.0], [1, 4, 2]),
        a.boxed([4.5, -1.0, 0.0], [1, 4, 2]),
        a.boxed([-5.0, 0.5, -3.5], [1, 5, 1]),
        a.boxed([4.0, 0.5, -3.5], [1, 5, 1]),
    ];
    let bun = vec![a.boxed([-1.5, 10.0, 0.5], [3, 3, 3]), a.boxed([-0.5, 13.0, 1.5], [1, 2, 1]), a.boxed([-2.0, 12.5, 0.5], [1, 2, 1]), a.boxed([1.0, 12.0, 2.5], [1, 2, 1])];
    let parts = vec![
        part(Attach::Head, [0.0, 8.0, 4.0], 0.0, still),
        part(Attach::Head, [0.0, 8.0, 4.5], 0.4, locks),
        part(Attach::Head, [0.0, 10.0, 2.0], 0.12, bun),
    ];
    finish("messy_hair", "Messy hair with a bun", "hair", [96, 74, 66], parts, Sheet::new(64, 64, strand))
}

fn hoodie() -> Piece {
    let mut a = Shelf::new();
    let main = a.boxed([-5.0, -1.0, -3.0], [10, 13, 6]);
    let bump = a.boxed([-3.0, 9.5, 2.5], [6, 3, 3]);
    let sleeve = a.boxed([-2.5, -7.5, -2.5], [5, 9, 5]);
    let cuff = a.boxed([-3.0, -8.5, -3.0], [6, 2, 6]);
    let mut sheet = Sheet::new(64, 64, |x, y| cloth(x, y, 5));
    // Front: a round neckline (a hole to the shirt), drawstrings, a pocket, a ribbed hem.
    sheet.paint(&main, |face, x, y, w, h| {
        let ribbed = y + 2 >= h && face < 4;
        if face == 0 && y < 2 && (3..w - 3).contains(&x) {
            return Some([0, 0, 0, 0]);
        }
        if face == 0 && (x == 3 || x == w - 4) && (2..6).contains(&y) {
            return Some(grey(120));
        }
        if face == 0 && y == 8 && (2..w - 2).contains(&x) || face == 0 && y > 8 && y + 2 < h && (x == 2 || x == w - 3) {
            return Some(grey(168));
        }
        ribbed.then(|| grey(if x % 2 == 0 { 170 } else { 190 }))
    });
    sheet.paint(&cuff, |face, x, _, _, _| (face < 4 || face == 5).then(|| grey(if x % 2 == 0 { 160 } else { 186 })));
    let parts = vec![
        part(Attach::Body, [0.0; 3], 0.0, vec![main]),
        part(Attach::Body, [0.0, 12.0, 4.0], 0.15, vec![bump]),
        part(Attach::ArmRight, [0.0; 3], 0.0, vec![sleeve.clone(), cuff.clone()]),
        part(Attach::ArmLeft, [0.0; 3], 0.0, vec![sleeve, cuff]),
    ];
    finish("hoodie", "Oversized hoodie", "top", [40, 40, 46], parts, sheet)
}

fn wide_pants() -> Piece {
    let mut a = Shelf::new();
    let leg = a.boxed([-3.0, -9.0, -3.0], [6, 9, 6]);
    let cuff = a.boxed([-3.5, -9.0, -3.5], [7, 2, 7]);
    let mut sheet = Sheet::new(64, 64, |x, y| cloth(x, y, 6));
    // A crease down the front of each leg, and a ribbed cuff.
    sheet.paint(&leg, |face, x, _, w, _| (face == 0 && x == w / 2).then(|| grey(196)));
    sheet.paint(&cuff, |face, x, y, _, _| (face < 4 && y == 0).then(|| grey(if x % 2 == 0 { 160 } else { 184 })));
    let parts = vec![part(Attach::LegRight, [0.0; 3], 0.0, vec![leg.clone(), cuff.clone()]), part(Attach::LegLeft, [0.0; 3], 0.0, vec![leg, cuff])];
    finish("wide_pants", "Wide pants", "legs", [40, 40, 46], parts, sheet)
}

fn boots() -> Piece {
    let mut a = Shelf::new();
    let boot = a.boxed([-2.5, -11.0, -3.5], [5, 4, 6]);
    let mut sheet = Sheet::new(64, 64, |x, y| grey([200, 190, 210, 196][(noise(x, y, 7) % 4) as usize]));
    sheet.paint(&boot, |face, _, y, _, h| (face < 4 && y + 1 == h).then(|| grey(90)));
    let parts = vec![part(Attach::LegRight, [0.0; 3], 0.0, vec![boot.clone()]), part(Attach::LegLeft, [0.0; 3], 0.0, vec![boot])];
    finish("boots", "Boots", "shoes", [36, 34, 38], parts, sheet)
}

fn hood() -> Piece {
    let mut a = Shelf::new();
    let shell = a.boxed([-5.5, -0.5, -5.5], [11, 10, 11]);
    let mut sheet = Sheet::new(64, 64, |x, y| cloth(x, y, 8));
    // The face looks out of a window in the front; the edge is a darker band.
    sheet.paint(&shell, |face, x, y, w, _| {
        if face != 0 {
            return None;
        }
        let inside = (2..w - 2).contains(&x) && (2..9).contains(&y);
        let edge = (1..w - 1).contains(&x) && (1..10).contains(&y);
        if inside {
            Some([0, 0, 0, 0])
        } else {
            edge.then(|| grey(170))
        }
    });
    finish("hood", "Hood", "hat", [46, 110, 122], vec![part(Attach::Head, [0.0; 3], 0.0, vec![shell])], sheet)
}

fn scarf() -> Piece {
    let mut a = Shelf::new();
    let ring = a.boxed([-5.5, 10.0, -3.5], [11, 3, 7]);
    let tail = a.boxed([3.5, 1.0, 3.5], [2, 10, 1]);
    let mut sheet = Sheet::new(64, 64, |x, y| cloth(x, y, 9));
    let stripes = |_: usize, _: usize, y: usize, _: usize, _: usize| (y % 4 == 3).then(|| grey(255));
    sheet.paint(&ring, stripes);
    sheet.paint(&tail, stripes);
    let parts = vec![part(Attach::Body, [0.0; 3], 0.0, vec![ring]), part(Attach::Body, [4.5, 11.0, 4.0], 1.0, vec![tail])];
    finish("scarf", "Scarf", "neck", [214, 150, 70], parts, sheet)
}

fn backpack() -> Piece {
    let mut a = Shelf::new();
    let pack = a.boxed([-4.0, 1.0, 3.5], [8, 10, 4]);
    let strap_l = a.boxed([-3.5, 1.0, -3.5], [1, 10, 1]);
    let strap_r = a.boxed([2.5, 1.0, -3.5], [1, 10, 1]);
    let mut sheet = Sheet::new(64, 64, |x, y| grey([190, 176, 204, 184][(noise(x, y, 10) % 4) as usize]));
    sheet.paint(&pack, |face, x, y, w, _| (face == 1 && (y == 3 || (y == 4 && x == w / 2))).then(|| grey(if y == 3 { 120 } else { 255 })));
    finish("backpack", "Backpack", "back", [132, 88, 54], vec![part(Attach::Body, [0.0; 3], 0.0, vec![pack, strap_l, strap_r])], sheet)
}

fn cape() -> Piece {
    const RED: Rgba = [150, 40, 52, 255];
    const GOLD: Rgba = [232, 190, 92, 255];
    let mut a = Shelf::new();
    let body = a.boxed([-4.5, -3.0, 5.6], [9, 15, 1]);
    let mut sheet = Sheet::new(64, 64, |x, y| {
        let c = if (x + y) % 2 == 0 { 0 } else { 10 };
        let k = (noise(x, y, 3) % 9) as u8;
        [RED[0] - c - k, RED[1] - c / 2, RED[2] - c / 2, 255]
    });
    sheet.paint(&body, |face, x, y, w, h| {
        if face < 4 && y + 2 >= h {
            return Some(GOLD);
        }
        let (dx, dy) = (x.abs_diff(w / 2), y.abs_diff(6));
        (face == 1 && dx + dy <= 2 && dx + dy != 1).then_some(GOLD)
    });
    finish("cape", "Short cape", "back", [255; 3], vec![part(Attach::Body, [0.0, 12.0, 5.6], 0.45, vec![body])], sheet)
}

fn straw_hat() -> Piece {
    const STRAW: Rgba = [226, 190, 104, 255];
    let mut a = Shelf::new();
    let crown = a.boxed([-4.0, 10.0, -4.0], [8, 4, 8]);
    let brim = a.boxed([-7.0, 9.5, -7.0], [14, 1, 14]);
    let mut sheet = Sheet::new(64, 64, |x, y| {
        let d = if (x / 2 + y) % 2 == 0 { 0 } else { 22 };
        let k = (noise(x, y, 4) % 11) as u8;
        [STRAW[0] - d - k, STRAW[1] - d - k, STRAW[2] - d - k / 2, 255]
    });
    sheet.paint(&crown, |face, _, y, _, h| (face < 4 && y + 1 == h).then_some([150, 48, 48, 255]));
    finish("straw_hat", "Straw hat", "hat", [255; 3], vec![part(Attach::Head, [0.0; 3], 0.0, vec![crown, brim])], sheet)
}

pub fn builtin() -> Vec<Piece> {
    vec![messy_hair(), hoodie(), wide_pants(), boots(), hood(), scarf(), backpack(), cape(), straw_hat()]
}

// ---- wearing them ----

/// One worn piece: its id and the player's colour for it, if they chose one.
#[derive(Clone, Debug, PartialEq)]
pub struct Wearing {
    pub id: String,
    pub color: Option<[u8; 3]>,
}

/// What the player wears and looks like. `listing` is what can be worn in this world.
#[derive(Resource, Default)]
pub struct Outfit {
    pub worn: HashMap<String, Wearing>,
    pub looks: Looks,
    pub listing: Vec<(String, String, String)>,
}

fn rgb(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl Outfit {
    pub fn describe(&self) -> String {
        let mut lines = vec![format!("skin {}, eyes {}", rgb(self.looks.skin), rgb(self.looks.eyes))];
        for slot in SLOTS {
            let options: Vec<&str> = self.listing.iter().filter(|(s, ..)| s == slot).map(|(_, id, _)| id.as_str()).collect();
            let on = self.worn.get(slot).map_or("nothing".to_string(), |w| w.color.map_or(w.id.clone(), |c| format!("{} {}", w.id, rgb(c))));
            let options = if options.is_empty() { "no pieces".to_string() } else { options.join(", ") };
            lines.push(format!("{slot}: {on}  (can wear: {options})"));
        }
        lines.join("\n")
    }

    pub fn wear(&mut self, slot: &str, id: &str, color: Option<&str>) -> Result<String, String> {
        if !SLOTS.contains(&slot) {
            return Err(format!("Slot must be one of {}.", SLOTS.join(", ")));
        }
        if id == "none" {
            self.worn.remove(slot);
            return Ok(format!("Took off the {slot}."));
        }
        let color = color.map(|c| parse_colour(c).ok_or(format!("'{c}' is not a colour. Use a name like teal or #rrggbb."))).transpose()?;
        match self.listing.iter().find(|(s, i, _)| s == slot && i == id) {
            Some((_, _, name)) => {
                let name = name.clone();
                self.worn.insert(slot.into(), Wearing { id: id.into(), color });
                Ok(format!("Now wearing: {name}."))
            }
            None => Err(format!("No {slot} piece called {id}. Try /wear to see them.")),
        }
    }

    /// Recolours what is worn in a slot.
    pub fn paint(&mut self, slot: &str, color: &str) -> Result<String, String> {
        let c = parse_colour(color).ok_or(format!("'{color}' is not a colour. Use a name like teal or #rrggbb."))?;
        match self.worn.get_mut(slot) {
            Some(w) => {
                w.color = Some(c);
                Ok(format!("Painted the {slot} {}.", rgb(c)))
            }
            None => Err(format!("You are not wearing anything in {slot}.")),
        }
    }

    pub fn set_skin(&mut self, color: &str) -> Result<String, String> {
        self.looks.skin = parse_colour(color).ok_or(format!("'{color}' is not a colour. Try pale, light, medium, tan, dark, deep or #rrggbb."))?;
        Ok("Skin changed.".into())
    }

    pub fn set_eyes(&mut self, color: &str) -> Result<String, String> {
        self.looks.eyes = parse_colour(color).ok_or(format!("'{color}' is not a colour. Use a name like green or #rrggbb."))?;
        Ok("Eyes changed.".into())
    }

    /// Reads `YW_OUTFIT=hair=messy_hair,top=hoodie`, or the default look from the reference picture.
    fn from_env() -> Outfit {
        let text = std::env::var("YW_OUTFIT").unwrap_or_else(|_| "hair=messy_hair,top=hoodie,legs=wide_pants,shoes=boots".into());
        let worn = text
            .split(',')
            .filter_map(|p| p.split_once('='))
            .map(|(s, i)| (s.trim().to_string(), Wearing { id: i.trim().to_string(), color: None }))
            .collect();
        Outfit { worn, ..Default::default() }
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
    first_person: Query<Entity, With<ViewArm>>,
    worn: Query<Entity, With<Worn>>,
    skin: Option<Res<crate::character::SkinImage>>,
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
    if let Some(mut image) = skin.and_then(|s| images.get_mut(&s.0)) {
        image.data = Some(crate::character::skin_pixels(outfit.looks));
    }
    for entity in &worn {
        commands.entity(entity).despawn();
    }
    for (slot, wearing) in &outfit.worn {
        let Some(piece) = pieces.iter().find(|p| &p.slot == slot && p.id == wearing.id) else { continue };
        let color = wearing.color.unwrap_or(piece.color);
        let tint = Color::srgb_u8(color[0], color[1], color[2]);
        let mut image = Image::new(
            Extent3d { width: piece.texture[0] as u32, height: piece.texture[1] as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            piece.pixels.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::nearest());
        let texture = images.add(image);
        let material = materials.add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(texture.clone()),
            emissive: LinearRgba::from(tint) * 0.55,
            emissive_texture: Some(texture),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            alpha_mode: AlphaMode::Mask(0.5),
            ..default()
        });
        for p in &piece.parts {
            let hinge = Vec3::from(p.hinge);
            let mut buf = MeshBuf::default();
            for b in &p.boxes {
                let center = Vec3::from(b.corner) + Vec3::new(b.size[0] as f32, b.size[1] as f32, b.size[2] as f32) * 0.5 - hinge;
                buf.add_box(b.size, b.uv, piece.texture, center);
            }
            let mesh = meshes.add(buf.build());
            let mut put = |parent: Entity, offset: Vec3| {
                let shape = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Inherited)).id();
                let pivot = commands.spawn((Worn, Swing(p.swing), Transform::from_translation((hinge + offset) * PX), Visibility::Inherited)).id();
                commands.entity(pivot).add_child(shape);
                commands.entity(parent).add_child(pivot);
            };
            if let Some((parent, _)) = joints.iter().find(|(_, j)| **j == p.attach.joint()) {
                put(parent, Vec3::ZERO);
            }
            // The arm you see in first person wears the right sleeve too (its middle is 5 pixels below the shoulder).
            if p.attach == Attach::ArmRight {
                if let Ok(arm) = first_person.single() {
                    put(arm, Vec3::Y * 5.0);
                }
            }
        }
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

    fn listing() -> Vec<(String, String, String)> {
        builtin().iter().map(|p| (p.slot.clone(), p.id.clone(), p.name.clone())).collect()
    }

    #[test]
    fn a_good_piece_parses() {
        let p = parse("scarf", GOOD, &png(32, 32)).unwrap();
        assert_eq!((p.name.as_str(), p.slot.as_str(), p.color), ("Scarf", "back", [255; 3]));
        assert_eq!(p.parts.len(), 1);
        let part = &p.parts[0];
        assert_eq!((part.attach, part.hinge, part.swing), (Attach::Body, [0.0, 12.0, 2.0], 0.3));
        assert_eq!(part.boxes, vec![PieceBox { corner: [-4.0, 0.0, 2.0], size: [8, 10, 1], uv: [0, 0] }]);
    }

    #[test]
    fn a_piece_can_have_several_parts_and_a_colour() {
        let text = format!("{GOOD}color = \"10 20 30\"\nattach = \"head\"\nswing = \"0.1\"\nboxes = [\"0 0 0 1 1 1 0 0\"]\n");
        let p = parse("two", &text, &png(32, 32)).unwrap();
        assert_eq!(p.color, [10, 20, 30]);
        assert_eq!(p.parts.len(), 2);
        assert_eq!((p.parts[1].attach, p.parts[1].swing), (Attach::Head, 0.1));
        assert_eq!(p.parts[0].swing, 0.3);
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
        assert!(parse("a", &format!("{GOOD}attach = \"head\"\n"), &tex).unwrap_err().contains("none empty"));
    }

    #[test]
    fn built_in_pieces_are_valid_and_fit_their_textures() {
        for p in builtin() {
            assert!(SLOTS.contains(&p.slot.as_str()), "{}", p.id);
            assert_eq!(p.pixels.len(), p.texture[0] * p.texture[1] * 4, "{}", p.id);
            for b in p.parts.iter().flat_map(|q| &q.boxes) {
                let [w, h, d] = b.size;
                assert!(b.uv[0] + 2 * (w + d) <= p.texture[0] && b.uv[1] + h + d <= p.texture[1], "{} net does not fit", p.id);
                // Every pixel of the box's faces is painted (transparent holes are painted on purpose).
                for f in faces(b.size) {
                    let [u, v, fw, fh] = f.region;
                    let seen = (0..fw * fh).filter(|i| p.pixels[((b.uv[1] + v + i / fw) * p.texture[0] + b.uv[0] + u + i % fw) * 4 + 3] != 0).count();
                    assert!(seen * 2 >= fw * fh, "{} has a mostly empty face", p.id);
                }
            }
        }
    }

    #[test]
    fn built_in_nets_do_not_overlap() {
        for p in builtin() {
            let mut owner = vec![None; p.texture[0] * p.texture[1]];
            let mut seen: Vec<(usize, [usize; 2])> = Vec::new();
            for (n, b) in p.parts.iter().flat_map(|q| &q.boxes).enumerate() {
                // Mirrored parts share their texture on purpose.
                if seen.iter().any(|(_, uv)| *uv == b.uv) {
                    continue;
                }
                seen.push((n, b.uv));
                for f in faces(b.size) {
                    let [u, v, w, h] = f.region;
                    for y in v..v + h {
                        for x in u..u + w {
                            let cell = &mut owner[(b.uv[1] + y) * p.texture[0] + b.uv[0] + x];
                            assert!(cell.is_none(), "{}: box {n} overlaps another at {x},{y}", p.id);
                            *cell = Some(n);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn colours_parse() {
        assert_eq!(parse_colour("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_colour("teal"), Some([46, 120, 130]));
        assert_eq!(parse_colour("#12345"), None);
        assert_eq!(parse_colour("plaid"), None);
    }

    #[test]
    fn wearing_and_painting_check_their_input() {
        let mut o = Outfit { listing: listing(), ..Default::default() };
        assert!(o.wear("hat", "straw_hat", None).is_ok());
        assert!(o.wear("hair", "straw_hat", None).is_err());
        assert!(o.wear("feet", "none", None).is_err());
        assert!(o.wear("top", "hoodie", Some("plaid")).is_err());
        assert!(o.wear("top", "hoodie", Some("red")).is_ok());
        assert_eq!(o.worn["top"].color, Some([190, 48, 52]));
        assert!(o.paint("top", "#102030").is_ok() && o.worn["top"].color == Some([16, 32, 48]));
        assert!(o.paint("legs", "red").is_err());
        assert!(o.set_skin("deep").is_ok() && o.looks.skin == [76, 48, 36]);
        assert!(o.set_eyes("nope").is_err());
        assert!(o.wear("hat", "none", None).is_ok() && !o.worn.contains_key("hat"));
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
