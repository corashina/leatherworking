//! Calculates all meshes of the character from a `Look`. This module does not draw.

use std::collections::HashMap;

use bevy::math::{Vec2, Vec3};

use crate::clothes::{BASE, Cloth, Piece, pieces};
use crate::data::BodyData;
use crate::look::{Look, Shoes};
use crate::shape::shape;
use crate::surface::{Surface, normals};

/// What a part is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Head,
    Skin,
    Eye,
    Lashes,
    Mouth,
    Cloth(Piece),
    Sole,
}

/// One mesh. The points are in the start pose, in cm.
pub struct Part {
    pub material: Material,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub joints: Vec<([u16; 4], [f32; 4])>,
    pub triangles: Vec<u32>,
}

impl Part {
    fn empty(material: Material) -> Self {
        Self {
            material,
            positions: vec![],
            normals: vec![],
            uvs: vec![],
            joints: vec![],
            triangles: vec![],
        }
    }
}

/// The full character in the start pose.
pub struct Figure {
    pub parts: Vec<Part>,
    /// The head of each bone.
    pub bones: Vec<Vec3>,
    /// Height without shoes.
    pub height_cm: f32,
    /// The distance from the middle to the outside of the clothes, at the hips.
    pub hip_half_width: f32,
    /// All points of the body, for places where items are worn.
    pub points: Vec<Vec3>,
}

/// Data that is the same for each `Look`. Make it once.
pub struct Maker {
    pub data: BodyData,
    body: Surface,
    /// The left corner, the middle and the right corner of the mouth, in `BodyData::points`.
    mouth: [usize; 3],
    head: Vec<bool>,
    eyes: [Eye; 2],
    lashes: [Surface; 2],
    lash_uvs: [Vec<[Vec2; 4]>; 2],
    /// Points of `BodyData` on the hips and legs. A skirt must stay outside them.
    below_skirt: Vec<u16>,
    cloths: HashMap<&'static str, (Cloth, Vec<[Vec2; 4]>)>,
}

struct Eye {
    surface: Surface,
    uvs: Vec<[Vec2; 4]>,
}

const SOLE_CM: f32 = 1.8;
/// The hem of a piece looks this thick.
const HEM_CM: f32 = 0.22;

impl Maker {
    pub fn new() -> Self {
        let data = BodyData::load();
        let body = Surface::new(&data, &data.meshes["body"], 1);
        let head = body.origin.iter().map(|&f| data.head_faces[f as usize]).collect();
        let eyes = ["eye_l", "eye_r"].map(|name| {
            let surface = Surface::new(&data, &data.meshes[name], 2);
            let points = surface.mix.apply(&surface.gather(&data.points));
            let center = middle(&points);
            // The front of the eye is in the middle of its picture, the back is at the border.
            let uv = |p: Vec3| {
                let d = (p - center).normalize_or(Vec3::Z);
                let angle = d.z.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
                Vec2::splat(0.5) + Vec2::new(d.x, -d.y).normalize_or_zero() * angle * 0.5
            };
            let uvs = surface.quads.iter().map(|q| q.map(|p| uv(points[p as usize]))).collect();
            Eye { surface, uvs }
        });
        let lashes =
            ["lashes_l", "lashes_r"].map(|name| Surface::new(&data, &data.meshes[name], 1));
        let lash_uvs = [0, 1].map(|side| {
            let eye = eyes[side].surface.mix.apply(&eyes[side].surface.gather(&data.points));
            lash_uvs(&lashes[side], &data, middle(&eye))
        });
        let mut below_skirt =
            [&data.meshes["trousers"].corner[..], &data.meshes["tee_in"].corner[..]].concat();
        below_skirt.sort_unstable();
        below_skirt.dedup();
        below_skirt.retain(|&p| data.points[usize::from(p)].y < 24.0);
        let near = |at: Vec3| {
            let all = data.meshes["body"].corner.iter().map(|&i| usize::from(i));
            all.min_by(|&a, &b| data.points[a].distance(at).total_cmp(&data.points[b].distance(at)))
                .unwrap_or(0)
        };
        let mouth =
            [Vec3::new(2.2, 66.8, 13.0), Vec3::new(0.0, 66.7, 15.0), Vec3::new(-2.2, 66.8, 13.0)]
                .map(near);
        Self {
            mouth,
            body,
            head,
            eyes,
            lashes,
            lash_uvs,
            below_skirt,
            cloths: HashMap::new(),
            data,
        }
    }

    /// The corners of the head in its start shape, with their places in the picture.
    pub(crate) fn head_triangles(&self) -> impl Iterator<Item = [(Vec3, Vec2); 3]> {
        let points = self.body.mix.apply(&self.body.gather(&self.data.points));
        let quads = self.body.quads.iter().zip(&self.body.quad_uvs).zip(&self.head);
        quads.filter(|(_, head)| **head).flat_map(move |((q, uv), _)| {
            let c = [0, 1, 2, 3].map(|k| (points[q[k] as usize], uv[k]));
            [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
        })
    }

    pub fn figure(&mut self, look: &Look) -> Figure {
        let mut points = shape(&self.data, &look.values);
        let height_cm = self.data.meshes["body"]
            .corner
            .iter()
            .map(|&i| points[i as usize].y)
            .fold(0.0, f32::max);
        let pieces = pieces(&look.outfit);
        if look.outfit.shoes != Shoes::None {
            points.iter_mut().for_each(|p| p.y += SOLE_CM);
        }

        let mut hidden = vec![false; self.data.head_faces.len()];
        for piece in &pieces {
            for &face in &self.data.meshes[piece.mesh].hides {
                hidden[face as usize] = true;
            }
        }
        let mut parts = Vec::from(self.skin(&points, &hidden));
        for side in 0..2 {
            let eye = &self.eyes[side];
            let mut at = eye.surface.mix.apply(&eye.surface.gather(&points));
            round_eye(&mut at);
            parts.push(part(Material::Eye, &eye.surface, at, &eye.uvs, |_| true));
            let lashes = &self.lashes[side];
            let at = lashes.mix.apply(&lashes.gather(&points));
            parts.push(part(Material::Lashes, lashes, at, &self.lash_uvs[side], |_| true));
        }
        parts.push(mouth(&points, self.mouth, self.data.bone("head") as u16));
        for piece in BASE.iter().chain(&pieces) {
            let (cloth, uvs) = self.cloths.entry(piece.mesh).or_insert_with(|| {
                let cloth = Cloth::new(&self.data, piece.mesh);
                let uvs = cloth.uvs_in_cm();
                (cloth, uvs)
            });
            let at = cloth.surface.mix.apply(&cloth.hang(&points, piece, &self.below_skirt));
            let mut made = part(Material::Cloth(*piece), &cloth.surface, at, uvs, |_| true);
            add_hem(&mut made);
            parts.push(made);
        }
        if look.outfit.shoes != Shoes::None {
            let shoe = parts.last().expect("the shoes are the last piece");
            let soles = [("foot.L", 1.0), ("foot.R", -1.0)]
                .map(|(bone, side)| sole(&shoe.positions, side, self.data.bone(bone) as u16));
            parts.extend(soles);
        }
        let bones = (0..self.data.bones.len()).map(|b| self.data.bone_head(&points, b)).collect();
        let hip = parts
            .iter()
            .filter(|p| matches!(p.material, Material::Cloth(c) if !c.is_top()))
            .flat_map(|p| &p.positions);
        let hip_y = self.data.bone_head(&points, self.data.bone("upperleg01.L")).y;
        let hip = hip.filter(|p| (p.y - hip_y).abs() < 12.0).map(|p| p.x).fold(0.0, f32::max);
        Figure { parts, bones, height_cm, hip_half_width: hip, points }
    }

    /// The head and the rest of the skin share their normals, so the neck has no line.
    fn skin(&self, points: &[Vec3], hidden: &[bool]) -> [Part; 2] {
        let at = self.body.mix.apply(&self.body.gather(points));
        [(Material::Head, true), (Material::Skin, false)].map(|(material, head)| {
            part(material, &self.body, at.clone(), &self.body.quad_uvs, |q| {
                self.head[q] == head && !hidden[self.body.origin[q] as usize]
            })
        })
    }
}

impl Default for Maker {
    fn default() -> Self {
        Self::new()
    }
}

fn middle(points: &[Vec3]) -> Vec3 {
    points.iter().sum::<Vec3>() / points.len() as f32
}

/// The head is empty. A dark plate behind the lips closes the mouth.
fn mouth(points: &[Vec3], corners: [usize; 3], head: u16) -> Part {
    let mut part = Part::empty(Material::Mouth);
    let [left, middle, right] = corners.map(|i| points[i]);
    for (at, back) in [
        (left, 0.35),
        (left.lerp(middle, 0.5), 0.8),
        (middle, 0.8),
        (middle.lerp(right, 0.5), 0.8),
        (right, 0.35),
    ] {
        for up in [-0.7, 0.7] {
            part.positions.push(at + Vec3::new(0.0, up, -back));
            part.normals.push(Vec3::Z);
            part.uvs.push(Vec2::ZERO);
            part.joints.push(([head, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
        }
    }
    part.triangles = (0..4).flat_map(|k| [0, 1, 3, 0, 3, 2].map(|i| i + k * 2)).collect();
    part
}

/// The MakeHuman eye is not fully round. The front gets a small bump, as in a real eye.
fn round_eye(points: &mut [Vec3]) {
    let center = middle(points);
    let radius = points.iter().map(|p| p.distance(center)).sum::<f32>() / points.len() as f32;
    for p in points {
        let d = (*p - center).normalize_or(Vec3::Z);
        let front = ((d.z - 0.84) / 0.16).clamp(0.0, 1.0);
        *p = center + d * radius * (1.0 + 0.05 * front * front * (3.0 - 2.0 * front));
    }
}

/// x goes along the eyelid, y goes from the eyelid (0) to the ends of the lashes (1).
fn lash_uvs(lashes: &Surface, data: &BodyData, eye: Vec3) -> Vec<[Vec2; 4]> {
    let points = lashes.mix.apply(&lashes.gather(&data.points));
    let far = points.iter().map(|p| p.distance(eye));
    let (low, high) = far.fold((f32::MAX, 0.0f32), |(l, h), d| (l.min(d), h.max(d)));
    let uv = |p: Vec3| {
        // The lower lashes are short.
        let length = if p.y < eye.y - 0.1 { 0.5 } else { 1.0 };
        Vec2::new((p.x - eye.x) * 0.5, ((p.distance(eye) - low) / (high - low) / length).min(0.99))
    };
    lashes.quads.iter().map(|q| q.map(|i| uv(points[i as usize]))).collect()
}

/// Makes one mesh from the faces that `keep` selects.
fn part(
    material: Material,
    surface: &Surface,
    points: Vec<Vec3>,
    uvs: &[[Vec2; 4]],
    keep: impl Fn(usize) -> bool,
) -> Part {
    let normals = normals(&points, surface.quads.iter().map(|q| &q[..]));
    let mut part = Part::empty(material);
    // A point can have more than one place in the picture. Then it is in the mesh more than once.
    let mut made: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
    for (q, (corners, uv)) in surface.quads.iter().zip(uvs).enumerate() {
        if !keep(q) {
            continue;
        }
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| {
            let i = corners[k] as usize;
            *made.entry((corners[k], uv[k].to_array().map(f32::to_bits))).or_insert_with(|| {
                part.positions.push(points[i]);
                part.normals.push(normals[i]);
                part.uvs.push(uv[k]);
                part.joints.push(surface.joints[i]);
                part.positions.len() as u32 - 1
            })
        });
        part.triangles.extend([a, b, c, a, c, d]);
    }
    part
}

/// Bends the open edges of the cloth to the inside, so the cloth looks thick.
fn add_hem(part: &mut Part) {
    let mut count: HashMap<[u64; 2], u32> = HashMap::new();
    // A seam in the picture is not an open edge, so compare places, not numbers.
    let key = |p: Vec3| {
        let [x, y, z] = p.to_array().map(|v| (v * 1000.0).round() as i64 as u64 & 0x1f_ffff);
        x << 42 | y << 21 | z
    };
    let edge = |a: Vec3, b: Vec3| {
        let (a, b) = (key(a), key(b));
        [a.min(b), a.max(b)]
    };
    let sides: Vec<[u32; 2]> = part
        .triangles
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
        .collect();
    for [a, b] in &sides {
        *count
            .entry(edge(part.positions[*a as usize], part.positions[*b as usize]))
            .or_default() += 1;
    }
    let mut inner: HashMap<u32, [u32; 2]> = HashMap::new();
    for [a, b] in sides {
        if count[&edge(part.positions[a as usize], part.positions[b as usize])] != 1 {
            continue;
        }
        let [a, b] = [a, b].map(|i| {
            *inner.entry(i).or_insert_with(|| {
                let old = i as usize;
                let (p, n) = (part.positions[old], part.normals[old]);
                for (p, n) in [(p, n), (p - n * HEM_CM, -n)] {
                    part.positions.push(p);
                    part.normals.push(n);
                    part.uvs.push(part.uvs[old]);
                    part.joints.push(part.joints[old]);
                }
                let last = part.positions.len() as u32;
                [last - 2, last - 1]
            })
        });
        part.triangles.extend([b[0], a[0], a[1], b[0], a[1], b[1]]);
    }
}

/// A flat sole below one shoe. `side` is 1 for the left foot and -1 for the right foot.
fn sole(shoe: &[Vec3], side: f32, bone: u16) -> Part {
    let low = shoe.iter().filter(|p| p.x * side > 0.0 && p.y < SOLE_CM + 2.0);
    let outline = around(low.map(|p| Vec2::new(p.x, p.z)).collect());
    let center = outline.iter().sum::<Vec2>() / outline.len() as f32;
    let mut part = Part::empty(Material::Sole);
    let count = outline.len() as u32;
    // Rings from the shoe to the ground: height, more width, direction of the normal.
    let rings = [
        (SOLE_CM + 0.7, -0.1, 0.8),
        (SOLE_CM + 0.5, 0.25, 0.3),
        (0.35, 0.3, 0.0),
        (0.0, 0.0, -0.8),
    ];
    for (height, width, up) in rings {
        for p in &outline {
            let out = (*p - center).normalize_or(Vec2::Y);
            let at = *p + out * width;
            part.positions.push(Vec3::new(at.x, height, at.y));
            part.normals.push(Vec3::new(out.x, up, out.y).normalize());
        }
    }
    for ring in 0..rings.len() as u32 - 1 {
        for i in 0..count {
            let [a, b] = [i, (i + 1) % count].map(|k| ring * count + k);
            part.triangles.extend([a, b, b + count, a, b + count, a + count]);
        }
    }
    // The ground side.
    let start = (rings.len() as u32 - 1) * count;
    for i in 1..count - 1 {
        part.triangles.extend([start, start + i, start + i + 1]);
    }
    part.uvs = part.positions.iter().map(|p| Vec2::new(p.x, p.z)).collect();
    part.joints = vec![([bone, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]); part.positions.len()];
    part
}

/// The outer line around points, clockwise when seen from above (z to the viewer), with rounded corners.
fn around(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut line: Vec<Vec2> = Vec::new();
        for p in points {
            while let [.., a, b] = line[..] {
                if (b - a).perp_dot(p - b) > 0.0 {
                    break;
                }
                line.pop();
            }
            line.push(p);
        }
        line.pop();
        line
    };
    let mut line = half(&mut points.iter().copied());
    line.extend(half(&mut points.iter().rev().copied()));
    // Equal steps along the line, then a smooth line.
    let length: f32 = (0..line.len()).map(|i| line[i].distance(line[(i + 1) % line.len()])).sum();
    const STEPS: usize = 48;
    let mut even = Vec::with_capacity(STEPS);
    let (mut i, mut done) = (0, 0.0);
    for step in 0..STEPS {
        let want = length * step as f32 / STEPS as f32;
        loop {
            let (a, b) = (line[i % line.len()], line[(i + 1) % line.len()]);
            let side = a.distance(b);
            if done + side >= want {
                even.push(a.lerp(b, (want - done) / side.max(1e-6)));
                break;
            }
            done += side;
            i += 1;
        }
    }
    for _ in 0..3 {
        let old = even.clone();
        for i in 0..STEPS {
            even[i] = old[i] * 0.5 + (old[(i + 1) % STEPS] + old[(i + STEPS - 1) % STEPS]) * 0.25;
        }
    }
    even
}
