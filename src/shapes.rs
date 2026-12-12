//! The shape kit: building blocks for objects that are not cubes. Each function adds triangles to a
//! `Geo`, in blocks (1.0 = one grid cell), with vertex colours and no texture. Boxes, wedges, cylinders,
//! cones, blobs (rounded, slightly uneven, for leaves and rocks) and tapered curved tubes (trunks, branches).
//! No Bevy types except in `Geo::mesh`, so the shapes can be tested and later reused by the mod API.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;

/// Colour as sRGB 0..1.
pub type Rgb = [f32; 3];

/// Triangles collected from shapes.
#[derive(Default, Clone, Debug)]
pub struct Geo {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    /// Texture coordinates (zero for shapes without a texture).
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

fn linear(c: Rgb) -> [f32; 4] {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

/// A small cube for `Geo::add_voxels`: its colour tint and which tile of the texture strip it shows on
/// its sides and on its top and bottom.
#[derive(Clone, Copy, Debug)]
pub struct Cube {
    pub colour: Rgb,
    pub side: u8,
    pub end: u8,
}

/// Mixes two colours, `t` 0 gives `a`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

impl Geo {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn vertex(&mut self, p: Vec3, n: Vec3, c: Rgb) -> u32 {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.colors.push(linear(c));
        self.uvs.push([0.0, 0.0]);
        (self.positions.len() - 1) as u32
    }

    /// One flat triangle, counter-clockwise seen from outside.
    fn flat(&mut self, a: Vec3, b: Vec3, c: Vec3, colour: Rgb) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let (i, j, k) = (self.vertex(a, n, colour), self.vertex(b, n, colour), self.vertex(c, n, colour));
        self.indices.extend([i, j, k]);
    }

    /// A flat quad `a b c d`, counter-clockwise seen from outside.
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, colour: Rgb) {
        self.flat(a, b, c, colour);
        self.flat(a, c, d, colour);
    }

    /// Moves everything: `turn` about the Y axis (radians), then `by`.
    pub fn place(&mut self, turn: f32, by: Vec3) {
        let q = Quat::from_rotation_y(turn);
        for p in &mut self.positions {
            *p = (q * Vec3::from(*p) + by).to_array();
        }
        for n in &mut self.normals {
            *n = (q * Vec3::from(*n)).to_array();
        }
    }

    /// Bakes simple light into the colours: faces turned towards `sun` stay bright, the others darken.
    /// For unlit materials, so the shape keeps its form without a light.
    pub fn bake_light(&mut self, sun: Vec3) {
        let sun = sun.normalize();
        for (c, n) in self.colors.iter_mut().zip(&self.normals) {
            let lit = Vec3::from(*n).dot(sun).max(0.0);
            let up = Vec3::from(*n).y * 0.5 + 0.5;
            let k = 0.42 + 0.38 * lit + 0.2 * up;
            c[0] *= k;
            c[1] *= k;
            c[2] *= k;
        }
    }

    pub fn append(&mut self, other: &Geo) {
        let base = self.positions.len() as u32;
        self.positions.extend(&other.positions);
        self.normals.extend(&other.normals);
        self.colors.extend(&other.colors);
        self.uvs.extend(&other.uvs);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// The lowest and highest corner of everything added.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in &self.positions {
            lo = lo.min(Vec3::from(*p));
            hi = hi.max(Vec3::from(*p));
        }
        (lo, hi)
    }

    pub fn mesh(&self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone())
            .with_inserted_indices(Indices::U32(self.indices.clone()))
    }

    // ---- the kit ----

    /// A box around `center` with half sizes `half`, turned about Y by `turn`.
    pub fn add_box(&mut self, center: Vec3, half: Vec3, turn: f32, colour: Rgb) {
        let q = Quat::from_rotation_y(turn);
        let c = |x: f32, y: f32, z: f32| center + q * Vec3::new(x * half.x, y * half.y, z * half.z);
        self.quad(c(1.0, -1.0, -1.0), c(1.0, 1.0, -1.0), c(1.0, 1.0, 1.0), c(1.0, -1.0, 1.0), colour);
        self.quad(c(-1.0, -1.0, 1.0), c(-1.0, 1.0, 1.0), c(-1.0, 1.0, -1.0), c(-1.0, -1.0, -1.0), colour);
        self.quad(c(-1.0, 1.0, -1.0), c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, 1.0, -1.0), mix(colour, [1.0; 3], 0.08));
        self.quad(c(-1.0, -1.0, 1.0), c(-1.0, -1.0, -1.0), c(1.0, -1.0, -1.0), c(1.0, -1.0, 1.0), mix(colour, [0.0; 3], 0.3));
        self.quad(c(-1.0, -1.0, 1.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0), colour);
        self.quad(c(1.0, -1.0, -1.0), c(-1.0, -1.0, -1.0), c(-1.0, 1.0, -1.0), c(1.0, 1.0, -1.0), colour);
    }

    /// Small cubes on a fine grid: `voxels` maps a cell of the fine grid to its cube; each cube is
    /// `size` blocks wide and the cell (0,0,0) starts at `origin`. Faces hidden by a neighbour are left
    /// out. The texture is a strip of `tiles` square tiles side by side; a tile is 16 pixels per block,
    /// so a cube shows the patch of the tile that belongs to where it stands (cubes line up with the
    /// grid, so a patch never crosses the tile edge).
    pub fn add_voxels(&mut self, origin: Vec3, size: f32, voxels: &HashMap<IVec3, Cube>, tiles: u32) {
        let mut cells: Vec<_> = voxels.iter().collect();
        cells.sort_by_key(|(p, _)| (p.y, p.x, p.z));
        for (&p, cube) in cells {
            let lo = origin + p.as_vec3() * size;
            let hi = lo + Vec3::splat(size);
            let c = |x: f32, y: f32, z: f32| Vec3::new(if x > 0.0 { hi.x } else { lo.x }, if y > 0.0 { hi.y } else { lo.y }, if z > 0.0 { hi.z } else { lo.z });
            let faces: [(IVec3, [Vec3; 4]); 6] = [
                (IVec3::X, [c(1.0, -1.0, -1.0), c(1.0, 1.0, -1.0), c(1.0, 1.0, 1.0), c(1.0, -1.0, 1.0)]),
                (IVec3::NEG_X, [c(-1.0, -1.0, 1.0), c(-1.0, 1.0, 1.0), c(-1.0, 1.0, -1.0), c(-1.0, -1.0, -1.0)]),
                (IVec3::Y, [c(-1.0, 1.0, -1.0), c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, 1.0, -1.0)]),
                (IVec3::NEG_Y, [c(-1.0, -1.0, 1.0), c(-1.0, -1.0, -1.0), c(1.0, -1.0, -1.0), c(1.0, -1.0, 1.0)]),
                (IVec3::Z, [c(-1.0, -1.0, 1.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0)]),
                (IVec3::NEG_Z, [c(1.0, -1.0, -1.0), c(-1.0, -1.0, -1.0), c(-1.0, 1.0, -1.0), c(1.0, 1.0, -1.0)]),
            ];
            for (n, q) in faces {
                if voxels.contains_key(&(p + n)) {
                    continue;
                }
                let tile = if n.y != 0 { cube.end } else { cube.side } as f32;
                // Pixels (16 to a block) of each corner, along the face's two directions.
                let px = |w: f32, lo_w: f32, hi_w: f32| -> f32 {
                    let base = lo_w.rem_euclid(1.0) * 16.0;
                    if (w - hi_w).abs() < 1e-6 { base + size * 16.0 } else { base }
                };
                let uv = |v: Vec3| -> [f32; 2] {
                    let (u, w) = if n.x != 0 {
                        (px(v.z, lo.z, hi.z), 16.0 - px(v.y, lo.y, hi.y))
                    } else if n.z != 0 {
                        (px(v.x, lo.x, hi.x), 16.0 - px(v.y, lo.y, hi.y))
                    } else {
                        (px(v.x, lo.x, hi.x), px(v.z, lo.z, hi.z))
                    };
                    [(tile * 16.0 + u) / (tiles as f32 * 16.0), w / 16.0]
                };
                let first = self.positions.len();
                self.quad(q[0], q[1], q[2], q[3], cube.colour);
                // `quad` wrote two triangles of three vertices each: a b c, then a c d.
                let corner = [0usize, 1, 2, 3, 4, 5];
                let of = [q[0], q[1], q[2], q[0], q[2], q[3]];
                for (i, k) in corner.iter().enumerate() {
                    self.uvs[first + k] = uv(of[i]);
                }
            }
        }
    }

    /// A wedge (a ramp): a box whose top slopes down towards -Z. Base centre `base`, size `size`.
    pub fn add_wedge(&mut self, base: Vec3, size: Vec3, turn: f32, colour: Rgb) {
        let q = Quat::from_rotation_y(turn);
        let h = size / 2.0;
        let c = |x: f32, y: f32, z: f32| base + q * Vec3::new(x * h.x, y * size.y, z * h.z);
        // corners: low edge at z -1 (height 0), high edge at z +1 (full height)
        self.quad(c(-1.0, 0.0, 1.0), c(1.0, 0.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0), colour); // back
        self.quad(c(1.0, 0.0, -1.0), c(1.0, 0.0, 1.0), c(-1.0, 0.0, 1.0), c(-1.0, 0.0, -1.0), mix(colour, [0.0; 3], 0.3)); // bottom
        self.quad(c(-1.0, 0.0, -1.0), c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, 0.0, -1.0), mix(colour, [1.0; 3], 0.08)); // slope
        self.flat(c(1.0, 0.0, -1.0), c(1.0, 1.0, 1.0), c(1.0, 0.0, 1.0), colour); // right
        self.flat(c(-1.0, 0.0, -1.0), c(-1.0, 0.0, 1.0), c(-1.0, 1.0, 1.0), colour); // left
    }

    /// A cylinder standing on `base`, `sides` round.
    pub fn add_cylinder(&mut self, base: Vec3, radius: f32, height: f32, sides: usize, colour: Rgb) {
        self.add_tube(&[base, base + Vec3::Y * height], &[radius, radius], sides, colour, colour, true);
    }

    /// A cone standing on `base`.
    pub fn add_cone(&mut self, base: Vec3, radius: f32, height: f32, sides: usize, colour: Rgb) {
        self.add_tube(&[base, base + Vec3::Y * height], &[radius, 0.0], sides, colour, colour, true);
    }

    /// A rounded lump: an ellipsoid with a slightly uneven surface and flat faces, good for leaves,
    /// bushes and rocks. `wobble` 0 gives a smooth ellipsoid, about 0.2 an uneven one. `seed` picks the unevenness.
    pub fn add_blob(&mut self, center: Vec3, radii: Vec3, rings: usize, segs: usize, wobble: f32, seed: u32, colour: Rgb, shade: Rgb) {
        let (rings, segs) = (rings.max(2), segs.max(3));
        let point = |r: usize, s: usize| -> Vec3 {
            if r == 0 {
                return center + Vec3::Y * radii.y;
            }
            if r == rings {
                return center - Vec3::Y * radii.y;
            }
            let a = std::f32::consts::PI * r as f32 / rings as f32;
            let b = std::f32::consts::TAU * (s % segs) as f32 / segs as f32;
            let bump = 1.0 + wobble * (hash(seed, r as u32 * 97 + (s % segs) as u32) - 0.5) * 2.0;
            center + Vec3::new(a.sin() * b.cos() * radii.x, a.cos() * radii.y, a.sin() * b.sin() * radii.z) * bump
        };
        for r in 0..rings {
            for s in 0..segs {
                let (a, b, c, d) = (point(r, s), point(r, s + 1), point(r + 1, s + 1), point(r + 1, s));
                let tone = |p: Vec3| mix(shade, colour, ((p.y - center.y) / radii.y * 0.5 + 0.5).clamp(0.0, 1.0));
                let mid = (a + b + c + d) / 4.0;
                let col = tone(mid);
                if r == 0 {
                    self.flat(a, c, d, col);
                } else if r == rings - 1 {
                    self.flat(a, b, c, col);
                } else {
                    self.flat(a, b, c, col);
                    self.flat(a, c, d, col);
                }
            }
        }
    }

    /// A tapered tube along a curve: `path` points with a `radius` at each. Smooth round shading.
    /// The colour runs from `from` at the first point to `to` at the last. `cap` closes the far end.
    pub fn add_tube(&mut self, path: &[Vec3], radius: &[f32], sides: usize, from: Rgb, to: Rgb, cap: bool) {
        let n = path.len().min(radius.len());
        if n < 2 || sides < 3 {
            return;
        }
        let tangent = |i: usize| -> Vec3 {
            let a = path[i.saturating_sub(1)];
            let b = path[(i + 1).min(n - 1)];
            (b - a).normalize_or_zero()
        };
        let t0 = tangent(0);
        let mut side = if t0.y.abs() > 0.95 { Vec3::X } else { Vec3::Y.cross(t0).normalize() };
        let first = self.positions.len() as u32;
        for i in 0..n {
            let t = tangent(i);
            // Carry the ring's orientation along the curve so it does not twist.
            side = (side - t * side.dot(t)).normalize_or_zero();
            if side == Vec3::ZERO {
                side = t.any_orthonormal_vector();
            }
            let up = t.cross(side);
            let colour = mix(from, to, i as f32 / (n - 1) as f32);
            for j in 0..sides {
                let a = std::f32::consts::TAU * j as f32 / sides as f32;
                let dir = side * a.cos() + up * a.sin();
                self.vertex(path[i] + dir * radius[i], dir, colour);
            }
        }
        let s = sides as u32;
        for i in 0..(n as u32 - 1) {
            for j in 0..s {
                let (a, b) = (first + i * s + j, first + i * s + (j + 1) % s);
                let (c, d) = (a + s, b + s);
                self.indices.extend([a, b, c, b, d, c]);
            }
        }
        if cap && radius[n - 1] > 0.0 {
            let end = n - 1;
            let t = tangent(end);
            let centre = self.vertex(path[end], t, to);
            for j in 0..s {
                let (a, b) = (first + end as u32 * s + j, first + end as u32 * s + (j + 1) % s);
                self.indices.extend([centre, a, b]);
            }
        }
    }
}

/// A repeatable number from 0 to 1 for a seed and a counter.
pub fn hash(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E3779B1) ^ i.wrapping_mul(0x85EBCA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every triangle must face away from `inside`, or lighting turns inside out.
    fn faces_outward(g: &Geo, inside: Vec3) -> bool {
        g.indices.chunks(3).all(|t| {
            let p: Vec<Vec3> = t.iter().map(|&i| Vec3::from(g.positions[i as usize])).collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            n.length() < 1e-6 || n.dot((p[0] + p[1] + p[2]) / 3.0 - inside) > 0.0
        })
    }

    #[test]
    fn a_box_has_twelve_triangles_and_faces_outward() {
        let mut g = Geo::default();
        g.add_box(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.5, 1.0, 0.25), 0.7, [0.5; 3]);
        assert_eq!(g.triangles(), 12);
        assert!(faces_outward(&g, Vec3::new(1.0, 2.0, 3.0)));
        let (lo, hi) = g.bounds();
        assert!(lo.y > 0.99 && hi.y < 3.01);
    }

    #[test]
    fn voxels_hide_shared_faces_and_face_outward() {
        let mut v = HashMap::new();
        let cube = Cube { colour: [0.5; 3], side: 0, end: 1 };
        v.insert(IVec3::new(0, 0, 0), cube);
        v.insert(IVec3::new(1, 0, 0), cube);
        let mut g = Geo::default();
        g.add_voxels(Vec3::ZERO, 0.25, &v, 3);
        assert_eq!(g.uvs.len(), g.positions.len());
        assert!(g.uvs.iter().all(|t| (0.0..=1.0).contains(&t[0]) && (0.0..=1.0).contains(&t[1])));
        // A 0.25 cube shows a 4 pixel patch of a 16 pixel tile (one third of the strip is one tile).
        let tile_w = 1.0 / 3.0;
        let (lo_u, hi_u) = g.uvs.iter().fold((9.0f32, -9.0f32), |a, t| (a.0.min(t[0]), a.1.max(t[0])));
        assert!(hi_u - lo_u <= tile_w * 2.0 && lo_u >= 0.0);
        assert_eq!(g.triangles(), 10 * 2, "two cubes side by side show 10 faces");
        assert!(faces_outward(&g, Vec3::new(0.25, 0.125, 0.125)));
        let (lo, hi) = g.bounds();
        assert!((hi.x - lo.x - 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_wedge_faces_outward() {
        let mut g = Geo::default();
        g.add_wedge(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0), 0.0, [0.5; 3]);
        assert_eq!(g.triangles(), 8);
        assert!(faces_outward(&g, Vec3::new(0.0, 0.3, 0.2)));
    }

    #[test]
    fn a_cylinder_and_a_cone_face_outward() {
        let mut g = Geo::default();
        g.add_cylinder(Vec3::ZERO, 0.5, 2.0, 8, [0.5; 3]);
        assert!(faces_outward(&g, Vec3::new(0.0, 1.0, 0.0)));
        let mut c = Geo::default();
        c.add_cone(Vec3::ZERO, 0.5, 2.0, 8, [0.5; 3]);
        assert!(faces_outward(&c, Vec3::new(0.0, 0.5, 0.0)));
    }

    #[test]
    fn a_blob_is_round_and_repeatable() {
        let (mut a, mut b) = (Geo::default(), Geo::default());
        for g in [&mut a, &mut b] {
            g.add_blob(Vec3::new(0.0, 5.0, 0.0), Vec3::new(2.0, 1.5, 2.0), 6, 8, 0.15, 9, [0.3, 0.6, 0.2], [0.1, 0.3, 0.1]);
        }
        assert_eq!(a.positions, b.positions);
        assert!(faces_outward(&a, Vec3::new(0.0, 5.0, 0.0)));
        let (lo, hi) = a.bounds();
        assert!(lo.y < 4.0 && hi.y > 6.0 && lo.x < -1.5);
    }

    #[test]
    fn a_tube_follows_its_path_and_tapers() {
        let path: Vec<Vec3> = (0..6).map(|i| Vec3::new((i as f32 * 0.8).sin() * 0.5, i as f32, 0.0)).collect();
        let radius = [0.5, 0.4, 0.3, 0.25, 0.2, 0.1];
        let mut g = Geo::default();
        g.add_tube(&path, &radius, 8, [0.4, 0.3, 0.2], [0.3, 0.2, 0.1], true);
        assert!(g.triangles() >= 5 * 8 * 2);
        for n in &g.normals {
            assert!((Vec3::from(*n).length() - 1.0).abs() < 1e-3);
        }
        // Every triangle faces away from the path.
        for t in g.indices.chunks(3) {
            let p: Vec<Vec3> = t.iter().map(|&i| Vec3::from(g.positions[i as usize])).collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.length() < 1e-6 {
                continue;
            }
            let mid = (p[0] + p[1] + p[2]) / 3.0;
            let near = path.iter().min_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid))).unwrap();
            assert!(n.dot(mid - *near) > -1e-4, "inside-out triangle near {near}");
        }
        let (lo, hi) = g.bounds();
        assert!(lo.y > -0.6 && hi.y < 5.6);
    }

    #[test]
    fn place_moves_and_turns() {
        let mut g = Geo::default();
        g.add_box(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(0.1), 0.0, [0.5; 3]);
        g.place(std::f32::consts::FRAC_PI_2, Vec3::new(10.0, 0.0, 0.0));
        let (lo, hi) = g.bounds();
        let mid = (lo + hi) / 2.0;
        assert!((mid - Vec3::new(10.0, 0.0, -1.0)).length() < 1e-4);
    }
}
