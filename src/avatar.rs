//! Reads a 3D avatar piece from a `.glb` file: real geometry instead of boxes, for pieces made in
//! Blockbench, MagicaVoxel (exported as glTF) or any other modelling tool.
//!
//! How to build one (all sizes in metres, the character is 1.8 tall and faces -Z like Minecraft;
//! `front = "+z"` in the toml for models that face +Z, as most tools export):
//! - Model the piece around a standing character: hair around the head, a hoodie around the body.
//! - Put every mesh in a node (group) whose name starts with the body part it moves with:
//!   `head`, `body`, `arm_left`, `arm_right`, `leg_left` or `leg_right`. Nodes inside such a node
//!   move with it too. A hoodie has a `body` node and two arm nodes.
//! - A model made in Blockbench (16 units = 1 m, so 32 units = 2 m) needs `scale = "0.9"` in its toml.
//! - Optional words after the name: `swing=0.4` (blown back by wind, 0 = stiff) and
//!   `hinge=x,y,z` (where it swings from, in the model's own coordinates; default the joint).
//!   Example node name: `head swing=0.4 hinge=0,1.7,0.1`.
//! - Colours: vertex colours, or one PNG texture inside the .glb. Everything uses one texture.
//! - Limits (the game skips a piece that breaks them): 2 MiB file, 20 000 triangles, a 256x256
//!   texture, and nothing farther than 3 m from the body, so avatars stay cheap and cannot block
//!   other players' view.

use bevy::prelude::*;
use gltf::buffer::Source as BufferSource;
use gltf::image::Source as ImageSource;
use gltf::mesh::Mode;

use crate::character::PX;
use crate::outfit::{Attach, Piece, PiecePart};

pub const MAX_FILE: usize = 2 * 1024 * 1024;
pub const MAX_TRIANGLES: usize = 20_000;
pub const MAX_TEXTURE: u32 = 256;
const MAX_REACH: f32 = 3.0;
/// Pixels per metre of the character (32 pixels tall, 1.8 m).
const PIXELS: f32 = 32.0 / 1.8;

/// The pieces of one avatar part: triangles in pixels, relative to the part's hinge.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Model {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn mesh(&self) -> Mesh {
        use bevy::asset::RenderAssetUsages;
        use bevy::mesh::{Indices, PrimitiveTopology};
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.iter().map(|p| (Vec3::from(*p) * PX).to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone())
            .with_inserted_indices(Indices::U32(self.indices.clone()))
    }
}

/// Where each body part's joint sits in a standing model, in pixels (feet at y = 0, game axes).
fn pivot(attach: Attach) -> Vec3 {
    match attach {
        Attach::Head => Vec3::new(0.0, 24.0, 0.0),
        Attach::Body => Vec3::new(0.0, 12.0, 0.0),
        Attach::ArmRight => Vec3::new(6.0, 22.0, 0.0),
        Attach::ArmLeft => Vec3::new(-6.0, 22.0, 0.0),
        Attach::LegRight => Vec3::new(2.0, 12.0, 0.0),
        Attach::LegLeft => Vec3::new(-2.0, 12.0, 0.0),
    }
}

/// A point in metres in game pixels.
fn to_pixels(p: Vec3) -> Vec3 {
    p * PIXELS
}

struct Settings {
    attach: Attach,
    swing: f32,
    hinge: Option<Vec3>,
}

fn settings(name: &str) -> Option<Settings> {
    let mut words = name.split_whitespace();
    let attach = Attach::parse(&words.next()?.to_lowercase())?;
    let mut s = Settings { attach, swing: 0.0, hinge: None };
    for word in words {
        if let Some(v) = word.strip_prefix("swing=") {
            s.swing = v.parse::<f32>().ok()?.clamp(0.0, 2.0);
        } else if let Some(v) = word.strip_prefix("hinge=") {
            let n: Vec<f32> = v.split(',').map(|t| t.parse().ok()).collect::<Option<_>>()?;
            s.hinge = Some(Vec3::new(*n.first()?, *n.get(1)?, *n.get(2)?));
            if n.len() != 3 {
                return None;
            }
        }
    }
    Some(s)
}

/// What the `.toml` next to a `.glb` says.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub name: String,
    pub slot: String,
    pub color: [u8; 3],
    /// 1.0 for metres; 0.9 for a Blockbench model (16 units = 1 m, so 2 m tall).
    pub scale: f32,
    /// The model faces +Z (glTF's usual) instead of -Z (Minecraft and Blockbench).
    pub plus_z_front: bool,
}

/// Reads a piece from the bytes of a `.glb`.
pub fn read(id: &str, meta: &Meta, bytes: &[u8]) -> Result<Piece, String> {
    let Meta { name, slot, color, scale, plus_z_front } = meta;
    let (scale, color) = (*scale, *color);
    // glTF files from Blender and most tools face +Z; Blockbench keeps Minecraft's -Z.
    let flip = if *plus_z_front { Vec3::new(-1.0, 1.0, -1.0) } else { Vec3::ONE };
    if bytes.len() > MAX_FILE {
        return Err(format!("file is {} KiB, the limit is {} KiB", bytes.len() / 1024, MAX_FILE / 1024));
    }
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| format!("not a valid glb: {e}"))?;
    let blob = gltf.blob.as_deref();
    let scene = gltf.document.default_scene().or_else(|| gltf.document.scenes().next()).ok_or("the file has no scene")?;

    let mut texture_source: Option<usize> = None;
    let mut texture: Option<(u32, u32, Vec<u8>)> = None;
    let mut triangles = 0;

    // Walk the node tree; `owner` is the nearest node named after a body part.
    let mut stack: Vec<(gltf::Node, Mat4, Option<usize>)> = scene.nodes().map(|n| (n, Mat4::IDENTITY, None)).collect();
    let mut owners: Vec<(Settings, Vec3, Model)> = Vec::new();
    while let Some((node, parent, owner)) = stack.pop() {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        let owner = match node.name().and_then(settings) {
            Some(s) => {
                let hinge = s.hinge.map_or(pivot(s.attach), |h| to_pixels(h * scale * flip));
                owners.push((s, hinge, Model::default()));
                Some(owners.len() - 1)
            }
            None => owner,
        };
        if let Some(mesh) = node.mesh() {
            let Some(owner) = owner else { return Err(format!("mesh '{}' is not inside a node named head, body, arm_left, arm_right, leg_left or leg_right", node.name().unwrap_or("?"))) };
            for primitive in mesh.primitives() {
                if primitive.mode() != Mode::Triangles {
                    return Err("only triangle meshes are supported".into());
                }
                let reader = primitive.reader(|b| match b.source() {
                    BufferSource::Bin => blob,
                    BufferSource::Uri(_) => None,
                });
                let positions: Vec<[f32; 3]> = reader.read_positions().ok_or("a mesh has no positions (or they are outside the file)")?.collect();
                let count = positions.len();
                let indices: Vec<u32> = match reader.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..count as u32).collect(),
                };
                if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= count) {
                    return Err("a mesh has broken triangle indices".into());
                }
                triangles += indices.len() / 3;
                if triangles > MAX_TRIANGLES {
                    return Err(format!("more than {MAX_TRIANGLES} triangles"));
                }
                let pbr = primitive.material().pbr_metallic_roughness();
                let factor = pbr.base_color_factor();
                let mut uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default();
                match pbr.base_color_texture() {
                    Some(info) => {
                        let source = info.texture().source();
                        match texture_source {
                            None => {
                                let ImageSource::View { view, .. } = source.source() else { return Err("the texture must be inside the .glb".into()) };
                                let data = blob.ok_or("the texture must be inside the .glb")?;
                                let png = data.get(view.offset()..view.offset() + view.length()).ok_or("the texture data is cut off")?;
                                texture = Some(crate::package::decode_png_any(png, MAX_TEXTURE).map_err(|e| format!("texture {e}"))?);
                                texture_source = Some(source.index());
                            }
                            Some(first) if first != source.index() => return Err("a piece can use only one texture".into()),
                            _ => {}
                        }
                    }
                    None => uvs.clear(),
                }
                if uvs.len() != count {
                    uvs = vec![[0.0, 0.0]; count];
                }
                let mut colors: Vec<[f32; 4]> = reader.read_colors(0).map(|c| c.into_rgba_f32().collect()).unwrap_or_default();
                if colors.len() != count {
                    colors = vec![[1.0; 4]; count];
                }
                let normals: Vec<[f32; 3]> = reader.read_normals().map(|n| n.collect()).unwrap_or_default();
                let world_normal = world.inverse().transpose();
                let hinge = owners[owner].1;
                let mut local = Model { indices, ..Default::default() };
                for (i, p) in positions.iter().enumerate() {
                    let at = world.transform_point3(Vec3::from(*p)) * scale;
                    if !at.is_finite() || at.x.abs() > MAX_REACH || at.z.abs() > MAX_REACH || !(-1.0..=MAX_REACH + 1.0).contains(&at.y) {
                        return Err(format!("a point is at {at:.1} m, the limit is {MAX_REACH} m around the body"));
                    }
                    local.positions.push((to_pixels(at * flip) - hinge).to_array());
                    let n = normals.get(i).map_or(Vec3::Y, |n| world_normal.transform_vector3(Vec3::from(*n)).normalize_or_zero());
                    local.normals.push((n * flip).to_array());
                    local.uvs.push(uvs[i]);
                    local.colors.push(colors[i].zip_with_factor(factor));
                }
                if normals.len() != count {
                    local = flatten(&local);
                }
                let model = &mut owners[owner].2;
                let base = model.positions.len() as u32;
                model.positions.extend(local.positions);
                model.normals.extend(local.normals);
                model.uvs.extend(local.uvs);
                model.colors.extend(local.colors);
                model.indices.extend(local.indices.iter().map(|i| i + base));
            }
        }
        for child in node.children() {
            stack.push((child, world, owner));
        }
    }

    let mut parts: Vec<PiecePart> = Vec::new();
    for (s, hinge, model) in owners {
        if model.triangles() > 0 {
            // The game's hinge is relative to the joint, in pixels.
            parts.push(PiecePart { attach: s.attach, hinge: (hinge - pivot(s.attach)).to_array(), swing: s.swing, boxes: Vec::new(), model: Some(model) });
        }
    }
    if parts.is_empty() {
        return Err("the file has no meshes".into());
    }
    let (tw, th, pixels) = texture.unwrap_or((1, 1, vec![255; 4]));
    Ok(Piece { id: id.into(), name: name.into(), slot: slot.into(), color, parts, texture: [tw as usize, th as usize], pixels })
}

/// Gives every triangle its own vertices and a flat normal.
fn flatten(m: &Model) -> Model {
    let mut out = Model::default();
    for t in m.indices.chunks(3) {
        let p = [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        for &i in t {
            let i = i as usize;
            out.indices.push(out.positions.len() as u32);
            out.positions.push(m.positions[i]);
            out.normals.push(n.to_array());
            out.uvs.push(m.uvs[i]);
            out.colors.push(m.colors[i]);
        }
    }
    out
}

trait Tint {
    fn zip_with_factor(self, factor: [f32; 4]) -> [f32; 4];
}

impl Tint for [f32; 4] {
    fn zip_with_factor(self, f: [f32; 4]) -> [f32; 4] {
        [self[0] * f[0], self[1] * f[1], self[2] * f[2], self[3] * f[3]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        json.resize(json.len().div_ceil(4) * 4, b' ');
        let mut bin = bin.to_vec();
        bin.resize(bin.len().div_ceil(4) * 4, 0);
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = Vec::new();
        out.extend(0x4654_6C67u32.to_le_bytes());
        out.extend(2u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(0x4E4F_534Au32.to_le_bytes());
        out.extend(&json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(0x004E_4942u32.to_le_bytes());
        out.extend(&bin);
        out
    }

    /// One mesh node with a triangle (repeated `triangles` times), no normals, no texture.
    fn triangle(name: &str, pts: [[f32; 3]; 3], triangles: usize) -> Vec<u8> {
        let mut bin: Vec<u8> = pts.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        for _ in 0..triangles {
            for i in 0..3u32 {
                bin.extend(i.to_le_bytes());
            }
        }
        let min: Vec<f32> = (0..3).map(|a| pts.iter().map(|p| p[a]).fold(f32::MAX, f32::min)).collect();
        let max: Vec<f32> = (0..3).map(|a| pts.iter().map(|p| p[a]).fold(f32::MIN, f32::max)).collect();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":"{name}","mesh":0}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":{min:?},"max":{max:?}}},
{{"bufferView":1,"componentType":5125,"count":{},"type":"SCALAR"}}],
"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":{}}}],
"buffers":[{{"byteLength":{}}}]}}"#,
            triangles * 3,
            triangles * 12,
            36 + triangles * 12
        );
        glb(&json, &bin)
    }

    const TRI: [[f32; 3]; 3] = [[0.0, 1.5, 0.0], [0.1, 1.5, 0.0], [0.0, 1.6, 0.1]];

    fn read_one(bytes: &[u8]) -> Result<Piece, String> {
        read("t", &Meta { name: "Test".into(), slot: "hair".into(), color: [255; 3], scale: 1.0, plus_z_front: true }, bytes)
    }

    #[test]
    fn a_piece_in_a_head_node_becomes_a_head_part() {
        let p = read_one(&triangle("Head", TRI, 1)).unwrap();
        assert_eq!((p.parts.len(), p.parts[0].attach, p.parts[0].swing), (1, Attach::Head, 0.0));
        let m = p.parts[0].model.as_ref().unwrap();
        assert_eq!(m.triangles(), 1);
        assert_eq!((m.positions.len(), m.normals.len(), m.uvs.len(), m.colors.len()), (3, 3, 3, 3), "flat normals were made");
        // glTF's +Z is the front, which is -Z in the game: the third point is 0.1 m forward.
        let front = m.positions[2][2] - m.positions[0][2];
        assert!((front + 0.1 * PIXELS).abs() < 1e-3, "{front}");
        // glTF's +X is the character's left, which is -X in the game.
        assert!(m.positions[1][0] < m.positions[0][0]);
        // Positions are relative to the joint (head pivot 24 px up): 1.5 m is 26.7 px.
        assert!((m.positions[0][1] - (1.5 * PIXELS - 24.0)).abs() < 1e-3);
        assert_eq!(p.parts[0].hinge, [0.0; 3]);
    }

    #[test]
    fn swing_and_hinge_come_from_the_node_name() {
        let p = read_one(&triangle("arm_left swing=0.5 hinge=0,1.5,0", TRI, 1)).unwrap();
        assert_eq!((p.parts[0].attach, p.parts[0].swing), (Attach::ArmLeft, 0.5));
        // The hinge is 1.5 m up = 26.7 px; the left arm joint is at 22 px.
        assert!((p.parts[0].hinge[1] - (1.5 * PIXELS - 22.0)).abs() < 1e-3);
        assert!(read_one(&triangle("head swing=fast", TRI, 1)).is_err());
        assert!(read_one(&triangle("head hinge=1,2", TRI, 1)).is_err());
    }

    #[test]
    fn bad_files_are_refused_with_a_reason() {
        assert!(read_one(b"not a model").unwrap_err().contains("valid glb"));
        assert!(read_one(&triangle("hat", TRI, 1)).unwrap_err().contains("named head"));
        assert!(read_one(&triangle("head", TRI, MAX_TRIANGLES + 1)).unwrap_err().contains("triangles"));
        let far = [[0.0, 1.5, 0.0], [5.0, 1.5, 0.0], [0.0, 1.6, 0.1]];
        assert!(read_one(&triangle("head", far, 1)).unwrap_err().contains("limit"));
        assert!(read_one(&vec![0u8; MAX_FILE + 1]).unwrap_err().contains("KiB"));
    }

    #[test]
    fn the_sample_voxel_hair_loads_within_the_limits() {
        let bytes = include_bytes!("../mods/examples/sample-avatar/outfits/voxel_hair.glb");
        let p = read("voxel_hair", &Meta { name: "Voxel hair".into(), slot: "hair".into(), color: [255; 3], scale: 1.0, plus_z_front: true }, bytes).unwrap();
        assert_eq!(p.parts.len(), 2);
        assert!(p.parts.iter().all(|q| q.attach == Attach::Head));
        assert_eq!(p.parts.iter().map(|q| q.swing).fold(0.0, f32::max), 0.4);
        let triangles: usize = p.parts.iter().map(|q| q.model.as_ref().unwrap().triangles()).sum();
        assert!((1000..=MAX_TRIANGLES).contains(&triangles), "{triangles}");
        for m in p.parts.iter().filter_map(|q| q.model.as_ref()) {
            assert_eq!(m.indices.iter().max().map(|&i| i as usize + 1), Some(m.positions.len()).filter(|n| n > &0).map(|n| n.min(m.positions.len())));
            assert!(m.normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 1e-3));
        }
    }
}
