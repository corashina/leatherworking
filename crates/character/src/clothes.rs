//! The basic clothes. Each piece is a part of the MakeHuman helper shapes, so it follows the sliders.
//! This module gives the cloth its own form: it lies on the body, spans hollow places and hangs loose.

use bevy::math::{Vec2, Vec3};

use crate::data::BodyData;
use crate::look::{Bottom, Dress, Outfit, Rgb, Shoes, Top, Wear};
use crate::surface::{Surface, normals};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fabric {
    Jersey,
    Denim,
    Wool,
    Canvas,
}

/// One piece of clothing: a mesh of `BodyData` and how the cloth hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub mesh: &'static str,
    pub fabric: Fabric,
    pub color: Rgb,
    fit: Fit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    /// The smallest distance from the body, in cm.
    gap: f32,
    /// How much the cloth smooths the form below it, in steps.
    span: usize,
    /// More distance from the body at the open end, in cm.
    loose: f32,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Top,
    Legs,
    Skirt,
    Shoe,
    Glove,
}

const fn piece(
    mesh: &'static str,
    fabric: Fabric,
    color: Rgb,
    fit: (f32, usize, f32),
    kind: Kind,
) -> Piece {
    Piece { mesh, fabric, color, fit: Fit { gap: fit.0, span: fit.1, loose: fit.2, kind } }
}

impl Piece {
    pub(crate) fn is_top(&self) -> bool {
        self.fit.kind == Kind::Top
    }

    pub fn is_below_waist(&self) -> bool {
        matches!(self.fit.kind, Kind::Legs | Kind::Skirt)
    }
}

const BASE_COLOR: Rgb = [236, 232, 224];

/// The base layer is always on the body. Its top is a little inside the skin, so it never comes through a shirt.
pub const BASE: [Piece; 2] = [
    piece("base_top", Fabric::Jersey, BASE_COLOR, (-0.6, 2, 0.0), Kind::Top),
    piece("base_shorts", Fabric::Jersey, BASE_COLOR, (0.0, 2, 0.0), Kind::Legs),
];

/// The worn leather items that change the clothes below them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Over {
    pub belt: bool,
    /// A vest, a jacket or an apron.
    pub garment: bool,
    /// Leather boots take the place of the shoes.
    pub boots: bool,
    /// They hide the hands.
    pub gloves: bool,
    /// It hides the hair above its brim.
    pub hat: bool,
}

/// The pieces on top of the base layer.
pub fn pieces(outfit: &Outfit, over: Over) -> Vec<Piece> {
    let (a, b) = (outfit.top_color, outfit.bottom_color);
    let mut list = match outfit.wear {
        Wear::Parts { top, bottom } => {
            // A skirt goes over the top. Trousers go below it.
            // With a belt, the top also goes into the trousers.
            let skirts = [Bottom::ShortSkirt, Bottom::KneeSkirt, Bottom::LongSkirt];
            let inside = over.belt || over.garment || skirts.contains(&bottom);
            vec![top_piece(top, inside, a), bottom_piece(bottom, b)]
        }
        Wear::Dress(dress) => {
            let (top, skirt) = match dress {
                Dress::Summer => ("vest_in", "skirt_knee"),
                Dress::Short => ("scoop_in", "skirt_short"),
                Dress::Long => ("vest_in", "skirt_long"),
                Dress::Sleeves => ("long_sleeve_in", "skirt_knee"),
            };
            vec![
                piece(top, Fabric::Jersey, a, (0.35, 6, 0.0), Kind::Top),
                piece(skirt, Fabric::Jersey, a, (0.45, 2, 5.0), Kind::Skirt),
            ]
        }
    };
    if over.garment {
        // The clothes below a garment are thin.
        for piece in list.iter_mut().filter(|p| p.is_top()) {
            piece.fit =
                Fit { gap: piece.fit.gap.min(0.3), span: piece.fit.span.min(6), ..piece.fit };
        }
    }
    let c = outfit.shoe_color;
    match if over.boots { Shoes::Boots } else { outfit.shoes } {
        Shoes::Sneakers => list.push(piece("shoe", Fabric::Canvas, c, (0.45, 4, 0.0), Kind::Shoe)),
        Shoes::Flats => {
            list.push(piece("flat_shoe", Fabric::Canvas, c, (0.25, 3, 0.0), Kind::Shoe))
        }
        Shoes::Boots => list.push(piece("boot", Fabric::Wool, c, (0.55, 4, 0.0), Kind::Shoe)),
        Shoes::None => {}
    }
    list
}

fn top_piece(top: Top, inside: bool, color: Rgb) -> Piece {
    let pick = |out, in_| if inside { in_ } else { out };
    let mut made = match top {
        Top::Tee => piece(pick("tee", "tee_in"), Fabric::Jersey, color, (0.5, 8, 2.0), Kind::Top),
        Top::Vest => {
            piece(pick("vest", "vest_in"), Fabric::Jersey, color, (0.35, 6, 0.8), Kind::Top)
        }
        Top::Scoop => {
            piece(pick("scoop", "scoop_in"), Fabric::Jersey, color, (0.4, 6, 1.2), Kind::Top)
        }
        Top::LongSleeve => piece(
            pick("long_sleeve", "long_sleeve_in"),
            Fabric::Jersey,
            color,
            (0.45, 6, 1.0),
            Kind::Top,
        ),
        Top::Sweater => piece(
            pick("long_sleeve", "long_sleeve_in"),
            Fabric::Wool,
            color,
            (1.0, 14, 2.5),
            Kind::Top,
        ),
    };
    if inside {
        made.fit.loose = 0.0;
        made.fit.gap = made.fit.gap.min(0.5);
    }
    made
}

fn bottom_piece(bottom: Bottom, color: Rgb) -> Piece {
    match bottom {
        Bottom::Trousers => piece("trousers", Fabric::Denim, color, (0.35, 6, 2.6), Kind::Legs),
        Bottom::SlimTrousers => piece("trousers", Fabric::Denim, color, (0.3, 3, 0.6), Kind::Legs),
        Bottom::WideTrousers => piece("trousers", Fabric::Canvas, color, (0.4, 8, 5.5), Kind::Legs),
        Bottom::Shorts => piece("shorts", Fabric::Canvas, color, (0.4, 5, 2.2), Kind::Legs),
        Bottom::ShortSkirt => {
            piece("skirt_short", Fabric::Denim, color, (0.6, 2, 2.0), Kind::Skirt)
        }
        Bottom::KneeSkirt => piece("skirt_knee", Fabric::Canvas, color, (0.6, 2, 5.0), Kind::Skirt),
        Bottom::LongSkirt => piece("skirt_long", Fabric::Canvas, color, (0.6, 2, 8.0), Kind::Skirt),
    }
}

/// A leather garment: gap, span and loose, as in `Fit`.
pub fn over_piece(mesh: &'static str, fit: (f32, usize, f32)) -> Piece {
    let kind = match mesh {
        "boot" => Kind::Shoe,
        "glove" => Kind::Glove,
        "skirt_knee" => Kind::Skirt,
        _ => Kind::Top,
    };
    piece(mesh, Fabric::Wool, BASE_COLOR, fit, kind)
}

/// Moves the points of a skirt outward until they are outside all points of the body near them.
fn go_around(skirt: &mut [Vec3], body: &[Vec3], gap: f32) {
    let count = body.len().max(1) as f32;
    let middle = Vec2::new(0.0, body.iter().map(|p| p.z).sum::<f32>() / count);
    let flat = |p: Vec3| Vec2::new(p.x, p.z) - middle;
    for p in skirt {
        let from_middle = flat(*p);
        let way = from_middle.normalize_or_zero();
        let beside = body.iter().filter(|b| (b.y - p.y).abs() < 4.5).map(|b| flat(*b));
        // Only points in almost the same direction.
        let far =
            beside.filter(|b| b.dot(way) > 0.0 && b.perp_dot(way).abs() < 3.0).map(|b| b.dot(way));
        let more = far.fold(0.0, f32::max) + gap - from_middle.length();
        if more > 0.0 {
            p.x += way.x * more;
            p.z += way.y * more;
        }
    }
}

/// A piece of clothing that is ready to follow the body.
pub struct Cloth {
    pub surface: Surface,
    near: Vec<Vec<u32>>,
    border: Vec<bool>,
    /// 0 where the cloth touches the body, 1 at the open end. One list for each kind of piece.
    start: Vec<Vec3>,
    arm: Vec<bool>,
    /// 1 at the neck and the arm openings of a top. There the cloth lies on the body.
    pin: Vec<f32>,
}

impl Cloth {
    pub fn new(data: &BodyData, mesh: &str) -> Self {
        // The hands have small faces.
        let surface = Surface::new(data, &data.meshes[mesh], if mesh == "glove" { 1 } else { 2 });
        let count = surface.points.len();
        let mut near = vec![Vec::new(); count];
        for face in &surface.cage {
            for (k, &a) in face.iter().enumerate() {
                let b = face[(k + 1) % face.len()];
                near[a as usize].push(b);
                near[b as usize].push(a);
            }
        }
        // An inner edge has two faces, so it is in the list two times. An edge on the border is there once.
        let mut border = vec![false; count];
        for (i, list) in near.iter_mut().enumerate() {
            let once: Vec<u32> = list
                .iter()
                .filter(|a| list.iter().filter(|b| a == b).count() == 1)
                .copied()
                .collect();
            list.sort_unstable();
            list.dedup();
            if !once.is_empty() {
                // On the border, only the border counts. Then the hem keeps its line.
                border[i] = true;
                *list = once;
            }
        }
        let arms: Vec<usize> = (0..data.bones.len())
            .filter(|&b| {
                ["upperarm", "lowerarm", "wrist"].iter().any(|n| data.bones[b].name.starts_with(n))
            })
            .collect();
        let arm = surface.points.iter().map(|&p| {
            let (joints, weights) = &data.joints[p as usize];
            let on_arm = joints.iter().zip(weights).filter(|(j, _)| arms.contains(&(**j).into()));
            on_arm.map(|(_, w)| w).sum::<f32>() > 0.5
        });
        let start = surface.gather(&data.points);
        let arm: Vec<bool> = arm.collect();
        let mut pin: Vec<f32> = (0..count)
            .map(|i| f32::from(u8::from(border[i] && !arm[i] && start[i].y > 42.0)))
            .collect();
        for _ in 0..3 {
            let old = pin.clone();
            for face in &surface.cage {
                let most = face.iter().map(|&i| old[i as usize]).fold(0.0, f32::max);
                face.iter().for_each(|&i| pin[i as usize] = pin[i as usize].max(most - 0.3));
            }
        }
        Self { arm, start, pin, near, border, surface }
    }

    /// The coarse points of the cloth on this body.
    pub fn hang(&self, body: &[Vec3], piece: &Piece, below_skirt: &[u16]) -> Vec<Vec3> {
        let mut cage = self.surface.gather(body);
        let faces = || self.surface.cage.iter().map(|f| &f[..]);
        self.open_folds(&mut cage);
        let out = normals(&cage, faces());
        let fit = piece.fit;
        let mut cloth: Vec<Vec3> =
            (0..cage.len()).map(|i| cage[i] + self.push(i, cage[i], out[i], fit)).collect();
        for _ in 0..fit.span {
            let old = cloth.clone();
            for (i, p) in cloth.iter_mut().enumerate() {
                let near = &self.near[i];
                let middle =
                    near.iter().map(|&j| old[j as usize]).sum::<Vec3>() / near.len() as f32;
                let share = if self.border[i] { 0.3 } else { 0.5 };
                *p = old[i].lerp(middle, share);
            }
        }
        // Do not let the cloth go into the body.
        for i in 0..cage.len() {
            let mut gap = fit.gap;
            if fit.kind == Kind::Top {
                // The helper shape is a little above the skin, so the edge goes nearer.
                gap -= 0.28 * self.pin[i];
                cloth[i] = cloth[i].lerp(cage[i] + out[i] * gap, self.pin[i]);
                if self.start[i].y < 19.0 && !piece.mesh.ends_with("_in") && fit.gap > 0.0 {
                    // Here the top goes over the trousers.
                    gap += 0.9;
                }
            }
            let depth = gap - (cloth[i] - cage[i]).dot(out[i]);
            if depth > 0.0 {
                cloth[i] += out[i] * depth;
            }
            if fit.kind == Kind::Top && piece.mesh.ends_with("_in") {
                // This part is inside the trousers or the skirt.
                let share = ((23.0 - self.start[i].y) / 4.0).clamp(0.0, 1.0);
                cloth[i] = cloth[i].lerp(cage[i] + out[i] * fit.gap.min(0.12), share);
            }
        }
        if fit.kind == Kind::Skirt {
            let below: Vec<Vec3> = below_skirt.iter().map(|&i| body[usize::from(i)]).collect();
            go_around(&mut cloth, &below, fit.gap + 0.5);
        }
        cloth
    }

    /// Some bodies fold the helper shape at the shoulder. This makes the folded places smooth.
    fn open_folds(&self, cage: &mut [Vec3]) {
        for _ in 0..4 {
            let out = normals(cage, self.surface.cage.iter().map(|f| &f[..]));
            let mut folded = vec![false; cage.len()];
            for face in &self.surface.cage {
                let [a, b, c] = [0, 1, 2].map(|k| cage[face[k] as usize]);
                let d = cage[face[face.len() - 1] as usize];
                let n = (c - a).cross(d - b).normalize_or_zero();
                if face.iter().any(|&i| out[i as usize].dot(n) < 0.45) {
                    face.iter().for_each(|&i| folded[i as usize] = true);
                }
            }
            if !folded.contains(&true) {
                return;
            }
            for _ in 0..6 {
                let old = cage.to_vec();
                for i in (0..cage.len()).filter(|&i| folded[i]) {
                    let near = &self.near[i];
                    cage[i] =
                        near.iter().map(|&j| old[j as usize]).sum::<Vec3>() / near.len() as f32;
                }
            }
        }
    }

    /// How far the cloth is from the body before it becomes smooth.
    fn push(&self, i: usize, at: Vec3, out: Vec3, fit: Fit) -> Vec3 {
        let y = self.start[i].y;
        let down = |from: f32, to: f32| {
            let t = ((from - y) / (from - to)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match fit.kind {
            Kind::Top if self.arm[i] => out * (fit.gap + fit.loose * 0.35),
            Kind::Top => out * (fit.gap + fit.loose * down(46.0, 14.0)),
            // The middle of the leg is not in the middle of the body.
            Kind::Legs => {
                out * fit.gap + Vec3::new(out.x, 0.0, out.z) * fit.loose * down(-5.0, -45.0)
            }
            Kind::Skirt => {
                out * fit.gap
                    + Vec3::new(at.x, 0.0, at.z).normalize_or_zero() * fit.loose * down(10.0, -60.0)
            }
            // A glove is a little wider at its open end.
            Kind::Glove => {
                let end = if self.border[i] { fit.loose } else { 0.0 };
                out * (fit.gap + end)
            }
            Kind::Shoe => Vec3::new(out.x, out.y.max(0.0), out.z) * fit.gap,
        }
    }

    /// The smooth points in the start shape.
    pub fn start_points(&self) -> Vec<Vec3> {
        self.surface.mix.apply(&self.start)
    }

    /// UV values in cm, so the threads have the same size on each piece.
    pub fn uvs_in_cm(&self) -> Vec<[Vec2; 4]> {
        let points = self.start_points();
        let (mut area, mut uv_area) = (0.0, 0.0);
        for (q, t) in self.surface.quads.iter().zip(&self.surface.quad_uvs) {
            let [a, b, _, d] = q.map(|p| points[p as usize]);
            area += (b - a).cross(d - a).length();
            uv_area += (t[1] - t[0]).perp_dot(t[3] - t[0]).abs();
        }
        let scale = (area / uv_area).sqrt();
        self.surface.quad_uvs.iter().map(|t| t.map(|uv| uv * scale)).collect()
    }
}
