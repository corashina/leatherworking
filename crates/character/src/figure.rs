//! Calculates all meshes of the character from a `Look`. This module does not draw.

use std::collections::HashMap;

use bevy::math::{Vec2, Vec3};
use bevy::utils::default;
use leather_data::WornAt;

use crate::beard::{Growth, Layers};
use crate::clothes::{BASE, Cloth, Over, Piece, pieces};
use crate::data::BodyData;
use crate::hair::{Obstacle, Strands};
use crate::look::{Hair, Look, Shoes};
use crate::shape::shape;
use crate::surface::{Surface, normals};
use crate::worn::garment::{self, Garment};
use crate::worn::{MadeItem, Shell, Worn, place_of};

/// What a part is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Head,
    Skin,
    Eye,
    Lashes,
    Mouth,
    Hair(Hair),
    Beard,
    Afro,
    Cloth(Piece),
    Sole,
}

/// One mesh. The points are in the start pose, in cm.
#[derive(Clone)]
pub struct Part {
    pub material: Material,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// Empty, or a colour for each point that multiplies the material.
    pub colors: Vec<[f32; 4]>,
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
            colors: vec![],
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
    /// The height of the top edge of the trousers or the skirt.
    pub waist: f32,
    /// All points of the body, for places where items are worn.
    pub points: Vec<Vec3>,
    /// The soles of leather boots. `parts` does not have them.
    pub soles: Vec<Part>,
}

/// Data that is the same for each `Look`. Make it once.
pub struct Maker {
    pub data: BodyData,
    body: Surface,
    /// The left corner, the middle and the right corner of the mouth, in `BodyData::points`.
    mouth: [usize; 3],
    head: Vec<bool>,
    eyes: [Eye; 2],
    lashes: [Eye; 2],
    /// Points of `BodyData` on the hips and legs. A skirt must stay outside them.
    below_skirt: Vec<u16>,
    cloths: HashMap<&'static str, (Cloth, Pattern)>,
    /// The leather clothes. `None` for all other items.
    garments: HashMap<String, Option<Garment>>,
    /// The last hair style.
    hair: (Hair, Option<Strands>),
    /// The beard and the afro.
    layers: [Layers; 2],
    /// The skin below the last clothes: the hidden faces, then the head and the rest.
    skin: (Vec<bool>, [Pattern; 2]),
}

struct Eye {
    surface: Surface,
    pattern: Pattern,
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
            let uvs: Vec<_> =
                surface.quads.iter().map(|q| q.map(|p| uv(points[p as usize]))).collect();
            Eye { pattern: Pattern::new(&surface, &uvs, |_| true), surface }
        });
        let lashes = [("lashes_l", 0), ("lashes_r", 1)].map(|(name, side)| {
            let surface = Surface::new(&data, &data.meshes[name], 1);
            let eye: &Surface = &eyes[side].surface;
            let eye = eye.mix.apply(&eye.gather(&data.points));
            let uvs = lash_uvs(&surface, &data, middle(&eye));
            Eye { pattern: Pattern::new(&surface, &uvs, |_| true), surface }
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
            below_skirt,
            cloths: HashMap::new(),
            garments: HashMap::new(),
            skin: default(),
            hair: (Hair::Bald, None),
            layers: default(),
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
        self.figure_below(look, Over::default())
    }

    /// The character with worn items. The clothes below them make room.
    pub fn dressed(&mut self, look: &Look, items: &[&MadeItem]) -> (Figure, Vec<Worn>) {
        let figure = self.below(look, items);
        let worn = self.worn(&figure, items);
        (figure, worn)
    }

    /// The character without the items. The clothes make room for the items.
    pub fn below(&mut self, look: &Look, items: &[&MadeItem]) -> Figure {
        let has = |id: &str| items.iter().any(|item| item.item == id);
        let over = Over {
            belt: has("belt"),
            garment: has("vest") || has("jacket") || has("apron"),
            boots: has("ankle_boots"),
            gloves: has("gloves"),
            hat: items.iter().any(|item| place_of(&item.item) == Some(WornAt::Head)),
        };
        let mut figure = self.figure_below(look, over);
        if over.boots {
            let (shoes, others) = std::mem::take(&mut figure.parts).into_iter().partition(|p| {
                p.material == Material::Sole
                    || matches!(p.material, Material::Cloth(c) if c.mesh == "boot")
            });
            figure.parts = others;
            figure.soles = shoes;
            figure.soles.retain(|p| p.material == Material::Sole);
        }
        figure
    }

    /// The items on this figure. This is slow for a bag with straps.
    pub fn worn(&mut self, figure: &Figure, items: &[&MadeItem]) -> Vec<Worn> {
        let garments = &mut self.garments;
        let mut worn = Vec::new();
        for item in items {
            let garment = garments
                .entry(item.item.clone())
                .or_insert_with(|| Garment::new(&self.data, &item.item));
            if let Some(garment) = garment {
                let mut new = garment.on(&figure.points, item.pieces());
                new.iter_mut().for_each(|worn| item.paint(worn));
                worn.extend(new);
            }
        }
        // A bag lies on a jacket.
        let over: Vec<&Shell> =
            worn.iter().flat_map(|w: &Worn| &w.leather).map(|l| &l.shell).collect();
        let others = items.iter().filter(|i| garments[&i.item].is_none());
        let others: Vec<Worn> =
            others.filter_map(|item| item.on(&self.data, figure, &over)).collect();
        worn.extend(others);
        if let Some(boots) = worn.last_mut() {
            figure.soles.iter().for_each(|s| garment::sole(boots, s));
        }
        worn
    }

    fn figure_below(&mut self, look: &Look, over: Over) -> Figure {
        let mut points = shape(&self.data, &look.values);
        let height_cm = self.data.meshes["body"]
            .corner
            .iter()
            .map(|&i| points[i as usize].y)
            .fold(0.0, f32::max);
        let pieces = pieces(&look.outfit, over);
        let shoes = over.boots || look.outfit.shoes != Shoes::None;
        if shoes {
            points.iter_mut().for_each(|p| p.y += SOLE_CM);
        }

        let mut hidden = vec![false; self.data.head_faces.len()];
        let gloves = over.gloves.then_some("glove");
        for mesh in pieces.iter().map(|p| p.mesh).chain(gloves) {
            for &face in &self.data.meshes[mesh].hides {
                hidden[face as usize] = true;
            }
        }
        let mut parts = Vec::from(self.skin(&points, hidden));
        for (eye, material) in self
            .eyes
            .iter()
            .map(|e| (e, Material::Eye))
            .chain(self.lashes.iter().map(|e| (e, Material::Lashes)))
        {
            let mut at = eye.surface.mix.apply(&eye.surface.gather(&points));
            if material == Material::Eye {
                round_eye(&mut at);
            }
            parts.push(eye.pattern.part(material, &at, &quad_normals(&eye.surface, &at)));
        }
        parts.push(mouth(&points, self.mouth, self.data.bone("head") as u16));
        let mut top = (vec![], vec![]);
        // From far away, the shorts below come through in single points at the edge of a leg. So they
        // have the colour of the piece above them.
        let mut below = BASE;
        for low in below.iter_mut().filter(|p| p.is_below_waist()) {
            if let Some(over) = pieces.iter().find(|p| p.is_below_waist()) {
                low.color = over.color;
            }
        }
        for piece in below.iter().chain(&pieces) {
            let (cloth, pattern) = self.cloths.entry(piece.mesh).or_insert_with(|| {
                let cloth = Cloth::new(&self.data, piece.mesh);
                let pattern = Pattern::new(&cloth.surface, &cloth.uvs_in_cm(), |_| true)
                    .with_hem(&cloth.surface);
                (cloth, pattern)
            });
            let cage = cloth.hang(&points, piece, &self.below_skirt);
            let at = cloth.surface.mix.apply(&cage);
            if piece.is_top() {
                let out = normals(&cage, cloth.surface.cage.iter().map(|f| &f[..]));
                top = (cage, out);
            }
            let out = quad_normals(&cloth.surface, &at);
            parts.push(pattern.part(Material::Cloth(*piece), &at, &out));
        }
        if shoes {
            let shoe = parts.last().expect("the shoes are the last piece");
            let soles = [("foot.L", 1.0), ("foot.R", -1.0)]
                .map(|(bone, side)| sole(&shoe.positions, side, self.data.bone(bone) as u16));
            parts.extend(soles);
        }
        // The hair is after the soles, which come after the shoes.
        let gap = if over.garment { 2.2 } else { 0.9 };
        parts.extend(self.hair(look.hair, &points, &top, gap));
        let afro = if look.hair == Hair::Afro { Growth::Afro } else { Growth::None };
        let layers = [Growth::Beard(look.facial_hair), afro];
        parts.extend(self.layers(layers, &points));
        if over.hat {
            let brim = brim_height(&parts);
            let is_hair = |p: &&mut Part| matches!(p.material, Material::Hair(_) | Material::Afro);
            parts.iter_mut().filter(is_hair).for_each(|hair| put_below(hair, brim));
        }
        let bones = (0..self.data.bones.len()).map(|b| self.data.bone_head(&points, b)).collect();
        let hip = parts
            .iter()
            .filter(|p| matches!(p.material, Material::Cloth(c) if !c.is_top()))
            .flat_map(|p| &p.positions);
        let hip_y = self.data.bone_head(&points, self.data.bone("upperleg01.L")).y;
        let hip = hip.filter(|p| (p.y - hip_y).abs() < 12.0).map(|p| p.x).fold(0.0, f32::max);
        let below = |p: &&Part| matches!(p.material, Material::Cloth(c) if c.is_below_waist());
        let waist = parts.iter().rfind(below).map_or(0.0, |p| {
            // The edge can be higher at the back than at the front.
            let front = p.positions.iter().filter(|p| p.z > 0.0 && p.x.abs() < 6.0);
            front.map(|p| p.y).fold(f32::MIN, f32::max)
        });
        Figure { parts, bones, height_cm, hip_half_width: hip, waist, points, soles: Vec::new() }
    }

    fn layers(&mut self, growths: [Growth; 2], points: &[Vec3]) -> Vec<Part> {
        let body = &self.body;
        for (layers, growth) in self.layers.iter_mut().zip(growths) {
            if layers.growth != growth {
                let start = body.mix.apply(&body.gather(&self.data.points));
                *layers = Layers::new(growth, body, &start, &self.head);
            }
        }
        if self.layers.iter().all(|l| l.from.is_empty()) {
            return vec![];
        }
        let at = body.mix.apply(&body.gather(points));
        let out = quad_normals(body, &at);
        let part = |layers: &Layers| {
            let each = || layers.from.iter().map(|&i| i as usize);
            let (positions, normals) =
                each().enumerate().map(|(k, i)| layers.place(k, at[i], out[i])).unzip();
            let afro = layers.growth == Growth::Afro;
            Part {
                material: if afro { Material::Afro } else { Material::Beard },
                positions,
                normals,
                uvs: layers.uvs.clone(),
                colors: layers.colors.clone(),
                joints: each().map(|i| body.joints[i]).collect(),
                triangles: layers.triangles.clone(),
            }
        };
        self.layers.iter().filter(|l| !l.from.is_empty()).map(part).collect()
    }

    fn hair(
        &mut self,
        hair: Hair,
        points: &[Vec3],
        top: &(Vec<Vec3>, Vec<Vec3>),
        top_gap: f32,
    ) -> Option<Part> {
        if self.hair.0 != hair {
            self.hair = (hair, Strands::load(&self.data, hair));
        }
        let strands = self.hair.1.as_ref()?;
        let skin = self.body.gather(points);
        let skin_normals = normals(&skin, self.body.cage.iter().map(|f| &f[..]));
        let obstacles = [
            Obstacle { points: &skin, normals: &skin_normals, gap: 0.5 },
            Obstacle { points: &top.0, normals: &top.1, gap: top_gap },
        ];
        let (at, out) = strands.hang(&self.data, points, &obstacles);
        Some(Part {
            material: Material::Hair(hair),
            positions: strands.from.iter().map(|&i| at[usize::from(i)]).collect(),
            normals: strands.from.iter().map(|&i| out[usize::from(i)]).collect(),
            uvs: strands.uvs.clone(),
            colors: vec![],
            joints: strands.joints.clone(),
            triangles: strands.triangles.clone(),
        })
    }

    /// The head and the rest of the skin share their normals, so the neck has no line.
    fn skin(&mut self, points: &[Vec3], hidden: Vec<bool>) -> [Part; 2] {
        let body = &self.body;
        if self.skin.0 != hidden {
            let patterns = [true, false].map(|head| {
                Pattern::new(body, &body.quad_uvs, |q| {
                    self.head[q] == head && !hidden[body.origin[q] as usize]
                })
            });
            self.skin = (hidden, patterns);
        }
        let at = body.mix.apply(&body.gather(points));
        let normals = quad_normals(body, &at);
        let [head, rest] = &self.skin.1;
        [head.part(Material::Head, &at, &normals), rest.part(Material::Skin, &at, &normals)]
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

/// The height of the brim of a hat: above the eyebrows.
pub(crate) fn brim_height(parts: &[Part]) -> f32 {
    /// The hat goes down over the head by this distance.
    const DEEP_CM: f32 = 8.6;
    let head = parts.iter().filter(|p| p.material == Material::Head).flat_map(|p| &p.positions);
    head.map(|p| p.y).fold(f32::MIN, f32::max) - DEEP_CM
}

/// A hat is lower at the back than at the front, by this angle.
pub(crate) const HAT_LEAN_RAD: f32 = 0.07;

/// Removes the hair above the brim of a hat. The hair that touches the brim becomes flat there.
fn put_below(hair: &mut Part, brim: f32) {
    let height = |p: Vec3| brim + p.z * HAT_LEAN_RAD - 0.1;
    let is_low =
        |t: &&[u32; 3]| t.iter().map(|&i| hair.positions[i as usize]).any(|p| p.y < height(p));
    let kept = hair.triangles.as_chunks::<3>().0.iter().filter(is_low);
    hair.triangles = kept.flatten().copied().collect();
    hair.positions.iter_mut().for_each(|p| p.y = p.y.min(height(*p)));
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

/// Everything of a mesh that does not change with the sliders. It is slow to make, so keep it.
#[derive(Default)]
struct Pattern {
    /// The point of the surface for each point of the mesh.
    from: Vec<u32>,
    /// Here the hem starts: one point on the edge, then one point on the inside, and so on.
    hem: usize,
    uvs: Vec<Vec2>,
    joints: Vec<([u16; 4], [f32; 4])>,
    triangles: Vec<u32>,
}

impl Pattern {
    /// Uses the faces that `keep` selects.
    fn new(surface: &Surface, uvs: &[[Vec2; 4]], keep: impl Fn(usize) -> bool) -> Self {
        let mut pattern = Self::default();
        // A point can have more than one place in the picture. Then it is in the mesh more than once.
        let mut made: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
        for (q, (corners, uv)) in surface.quads.iter().zip(uvs).enumerate() {
            if !keep(q) {
                continue;
            }
            let [a, b, c, d] = [0, 1, 2, 3].map(|k| {
                let key = (corners[k], uv[k].to_array().map(f32::to_bits));
                *made.entry(key).or_insert_with(|| pattern.add(surface, corners[k], uv[k]))
            });
            pattern.triangles.extend([a, b, c, a, c, d]);
        }
        pattern.hem = pattern.from.len();
        pattern
    }

    fn add(&mut self, surface: &Surface, point: u32, uv: Vec2) -> u32 {
        self.from.push(point);
        self.uvs.push(uv);
        self.joints.push(surface.joints[point as usize]);
        self.from.len() as u32 - 1
    }

    /// Bends the open edges of the cloth to the inside, so the cloth looks thick.
    fn with_hem(mut self, surface: &Surface) -> Self {
        let sides: Vec<[u32; 2]> = self
            .triangles
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
            .collect();
        // A seam in the picture is not an open edge, so compare the points of the surface.
        let edge = |from: &[u32], [a, b]: [u32; 2]| {
            let (a, b) = (from[a as usize], from[b as usize]);
            [a.min(b), a.max(b)]
        };
        let mut count: HashMap<[u32; 2], u32> = HashMap::new();
        for side in &sides {
            *count.entry(edge(&self.from, *side)).or_default() += 1;
        }
        let mut inner: HashMap<u32, [u32; 2]> = HashMap::new();
        for side in sides {
            if count[&edge(&self.from, side)] != 1 {
                continue;
            }
            let [a, b] = side.map(|i| {
                *inner.entry(i).or_insert_with(|| {
                    let (point, uv) = (self.from[i as usize], self.uvs[i as usize]);
                    [0, 1].map(|_| self.add(surface, point, uv))
                })
            });
            self.triangles.extend([b[0], a[0], a[1], b[0], a[1], b[1]]);
        }
        self
    }

    fn part(&self, material: Material, points: &[Vec3], normals: &[Vec3]) -> Part {
        let mut part = Part {
            material,
            positions: self.from.iter().map(|&i| points[i as usize]).collect(),
            normals: self.from.iter().map(|&i| normals[i as usize]).collect(),
            uvs: self.uvs.clone(),
            colors: vec![],
            joints: self.joints.clone(),
            triangles: self.triangles.clone(),
        };
        for i in (self.hem + 1..self.from.len()).step_by(2) {
            part.positions[i] -= part.normals[i] * HEM_CM;
            part.normals[i] = -part.normals[i];
        }
        part
    }
}

pub(crate) fn quad_normals(surface: &Surface, points: &[Vec3]) -> Vec<Vec3> {
    normals(points, surface.quads.iter().map(|q| &q[..]))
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
