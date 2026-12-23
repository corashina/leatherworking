//! A vest, a jacket, boots and gloves. They are parts of the shapes of the basic clothes, with
//! more room. The gloves are a part of the skin.

use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;
use leather_render::PieceDrawing;

use super::path::Path;
use super::sheet::{Line, Placed, Sheet};
use super::shell::{Frame, Joints, Shell};
use super::{Solid, Worn, Wrapped, smooth};
use crate::clothes::{Cloth, Piece, over_piece};
use crate::data::BodyData;
use crate::figure::{Part, quad_normals};

#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    /// A row of stitches.
    Stitches,
    /// Two pieces meet here.
    Seam,
    Zip,
}

struct Panel {
    sheet: Sheet,
    thick: f32,
    lines: Vec<(Mark, Line)>,
    lined: bool,
    /// Not leather.
    solid: Option<Solid>,
}

impl Panel {
    fn new(sheet: Sheet, thick: f32) -> Self {
        Self { sheet, thick, lines: vec![], lined: false, solid: None }
    }

    fn add(&mut self, mark: Mark, lines: Vec<Line>) {
        self.lines.extend(lines.into_iter().map(|l| (mark, l)));
    }

    /// A seam with a row of stitches beside it.
    fn seam(&mut self, field: &dyn Fn(Vec3) -> f32, region: &dyn Fn(Vec3) -> f32) {
        let line = self.sheet.contour(field, region);
        self.add(Mark::Seam, line);
        let beside = self.sheet.contour(&|p| field(p) - 0.35, region);
        self.add(Mark::Stitches, beside);
    }
}

struct Button {
    panel: usize,
    point: usize,
    /// A brass cap in place of a button of horn.
    is_metal: bool,
}

struct Collar {
    line: Line,
    height: f32,
    /// The distance between its two ends.
    open: f32,
}

/// Clothes of leather that are ready to follow the body.
pub struct Garment {
    cloth: Cloth,
    piece: Piece,
    panels: Vec<Panel>,
    buttons: Vec<Button>,
    collar: Option<(usize, Collar)>,
    /// The holes of the laces: panel, then pairs of points from the top to the toe.
    laces: Vec<(usize, Vec<[usize; 2]>)>,
    /// The part below the waist. It hangs like a skirt.
    lower: Option<Box<Garment>>,
    /// The points of the legs. A part that hangs like a skirt goes around them.
    legs: Vec<u16>,
}

fn front(p: Vec3) -> f32 {
    p.z - 0.5
}

/// 0 or more where all the numbers are 0 or more.
fn all<const N: usize>(list: [f32; N]) -> f32 {
    list.into_iter().fold(f32::MAX, f32::min)
}

/// 0 or more in a rectangle with round corners.
fn block(p: Vec2, middle: Vec2, half: Vec2, round: f32) -> f32 {
    let q = (p - middle).abs() - half + round;
    round - q.max(Vec2::ZERO).length() - q.max_element().min(0.0)
}

impl Garment {
    /// `None` when the item is not one of these clothes. This is slow.
    pub fn new(data: &BodyData, item: &str) -> Option<Self> {
        match item {
            "vest" => Some(Self::vest(data)),
            "jacket" => Some(Self::jacket(data)),
            "apron" => Some(Self::apron(data)),
            "ankle_boots" => Some(Self::boots(data)),
            "gloves" => Some(Self::gloves(data)),
            _ => None,
        }
    }

    fn vest(data: &BodyData) -> Self {
        let piece = over_piece("vest", (0.95, 9, 1.0));
        let (cloth, mut body) = start(data, &piece);
        const TOP: f32 = 30.0;
        body.keep(&|p| {
            let neck = p.x.abs() - (p.y - TOP) * 0.235;
            // At the back, the neck stays high.
            neck + 12.0 * smooth(0.5, -2.5, p.z)
        });
        body.keep(&|p| {
            // Two low points at the front.
            let low = 7.2 - 2.4 * smooth(4.5, 0.0, (p.x.abs() - 4.0).abs()) * smooth(1.0, 5.0, p.z);
            p.y - low
        });
        // The left front lies on the right front.
        const EDGE: f32 = -1.7;
        let over = |p: Vec3| p.x - EDGE;
        let mut strip = body.clone();
        strip.keep(&|p| all([over(p), 3.0 - p.x, front(p), TOP + 9.0 - p.y]));
        let mut strip = Panel::new(strip.raise(&|p| 0.24 - 0.29 * smooth(0.5, 3.0, p.x)), 0.24);
        let beside = strip.sheet.beside_edges(0.45, &|p| 1.2 - p.x);
        strip.add(Mark::Stitches, beside);

        let mut pockets = body.clone();
        let pocket = |p: Vec3| {
            let at = Vec2::new(p.x.abs(), p.y);
            block(at, Vec2::new(8.3, 15.2), Vec2::new(4.0, 4.6), 0.9)
        };
        pockets.keep(&|p| all([pocket(p), front(p)]));
        let mut pockets = Panel::new(pockets.raise(&|_| 0.16), 0.16);
        let beside = pockets.sheet.beside_edges(0.35, &|_| 1.0);
        pockets.add(Mark::Stitches, beside);
        let top = pockets.sheet.contour(&|p| p.y - 18.0, &|_| 1.0);
        pockets.add(Mark::Stitches, top);

        let mut main = Panel::new(body, 0.22);
        main.lined = true;
        let beside =
            main.sheet.beside_edges(0.55, &|p| (p.x + 0.3).abs() - 1.8 - front(p).min(0.0));
        main.add(Mark::Stitches, beside);
        side_seams(&mut main, 40.0);
        // The middle of the back.
        main.seam(&|p| p.x, &|p| -2.0 - p.z);
        let buttons = [28.0, 22.4, 16.8, 11.2].map(|y| Button {
            panel: 0,
            point: strip.sheet.nearest(Vec3::new(-0.35, y, 14.0)),
            is_metal: false,
        });
        Self {
            cloth,
            piece,
            panels: vec![strip, pockets, main],
            buttons: buttons.into(),
            collar: None,
            laces: vec![],
            lower: None,
            legs: vec![],
        }
    }

    fn jacket(data: &BodyData) -> Self {
        let piece = over_piece("long_sleeve", (1.15, 12, 1.6));
        let (cloth, mut body) = start(data, &piece);
        body.keep(&|p| p.y - 6.0);
        let neck = body.borders().into_iter().filter(|l| l.closed).max_by(|a, b| {
            let high = |l: &Line| {
                let y = l.points.iter().map(|&i| body.start[i as usize].y);
                y.fold(f32::MAX, f32::min)
            };
            high(a).total_cmp(&high(b))
        });
        const HALF: f32 = 0.5;
        let mut tape = body.clone();
        tape.keep(&|p| all([1.3 - p.x.abs(), front(p)]));
        let mut tape = Panel::new(tape.raise(&|_| -0.3), 0.1);
        tape.solid = Some(Solid::Lining);
        let zip = tape.sheet.contour(&|p| p.x, &|_| 1.0);
        tape.add(Mark::Zip, zip);

        // The two pockets have a slope, and an edge strip.
        let pocket = |p: Vec3, half: Vec2, round: f32| {
            let at = Vec2::new(p.x.abs(), p.y) - Vec2::new(9.0, 17.0);
            let along = Vec2::new(0.45, -0.893);
            block(Vec2::new(at.dot(along.perp()), at.dot(along)), Vec2::ZERO, half, round)
        };
        let mut pockets = body.clone();
        pockets.keep(&|p| all([pocket(p, Vec2::new(0.95, 6.2), 0.25), front(p)]));
        let mut pockets = Panel::new(pockets.raise(&|_| 0.15), 0.15);
        let beside = pockets.sheet.beside_edges(0.25, &|_| 1.0);
        pockets.add(Mark::Stitches, beside);
        let middle = |p: Vec3| {
            let at = Vec2::new(p.x.abs(), p.y) - Vec2::new(9.0, 17.0);
            at.dot(Vec2::new(0.893, 0.45))
        };
        let zip = pockets.sheet.contour(&middle, &|p| pocket(p, Vec2::new(0.95, 5.4), 0.25));
        pockets.add(Mark::Zip, zip);

        body.keep(&|p| p.x.abs() - HALF + 4.0 * smooth(0.5, -2.5, p.z));
        let mut main = Panel::new(body, 0.25);
        main.lined = true;
        let beside = main.sheet.beside_edges(0.6, &|_| 1.0);
        main.add(Mark::Stitches, beside);
        side_seams(&mut main, 38.0);
        let body_part = |p: Vec3| 15.5 + (p.y - 50.0).max(0.0) * 0.1 - p.x.abs();
        // The sleeves start at the shoulder.
        main.seam(&|p| -body_part(p), &|p| p.y - 34.0);
        // The upper part of the back.
        main.seam(&|p| 46.0 - p.y, &|p| all([-1.0 - p.z, body_part(p)]));
        main.seam(&|p| p.y - 10.0, &|p| all([body_part(p) + 3.0]));
        let collar = neck.map(|line| (2, Collar { line, height: 3.9, open: 2.0 * HALF }));
        Self {
            cloth,
            piece,
            panels: vec![tape, pockets, main],
            buttons: vec![],
            collar,
            laces: vec![],
            lower: None,
            legs: vec![],
        }
    }

    /// The bib and the straps follow the body. The part below the waist hangs like a skirt.
    fn apron(data: &BodyData) -> Self {
        const WAIST: f32 = 16.6;
        const TOP: f32 = 41.0;
        const THICK: f32 = 0.18;
        let piece = over_piece("vest", (0.9, 14, 0.8));
        let (cloth, body) = start(data, &piece);
        // The straps go from the bib over the shoulders, and down the back to the sides.
        let strap = |p: Vec3| {
            let around = (p.z + 3.5).max(0.0) * smooth(46.0, 38.0, p.y);
            let back = p.x.abs() + around - 8.2 - 8.0 * smooth(42.0, WAIST, p.y);
            let on_strap = if p.z > 6.0 { 1.9 - (p.x.abs() - 8.2).abs() } else { 1.9 - back.abs() };
            all([on_strap, (p.y - TOP + 4.0).max(6.0 - p.z), p.y - WAIST])
        };
        let mut straps = body.clone();
        straps.keep(&strap);
        let raise = |p: Vec3| 0.2 + 0.25 * smooth(21.0, 18.0, p.y);
        let straps = Panel::new(straps.raise(&raise), THICK);

        let mut bib = body.clone();
        bib.keep(&|p| {
            let half = 10.6 + 8.0 * smooth(33.0, 20.0, p.y);
            all([TOP - p.y, half - p.x.abs(), front(p) + 1.5, p.y - WAIST + 1.0])
        });
        let mut bib = Panel::new(bib, THICK);
        bib.lined = true;
        let mut chest = body.clone();
        let pocket = |p: Vec3| block(p.xy(), Vec2::new(0.0, 31.0), Vec2::new(5.4, 5.4), 0.8);
        chest.keep(&|p| all([pocket(p), front(p)]));
        let mut chest = Panel::new(chest.raise(&|_| 0.16), 0.16);
        let beside = chest.sheet.beside_edges(0.35, &|p| 35.9 - p.y);
        chest.add(Mark::Stitches, beside);
        // The band at the waist. The straps end on it.
        let mut band = body;
        band.keep(&|p| all([1.8 - (p.y - WAIST).abs(), p.z + 3.0]));
        let mut band = Panel::new(band.raise(&|_| 0.2), THICK);
        let beside = band.sheet.beside_edges(0.35, &|p| p.z);
        band.add(Mark::Stitches, beside);
        let rivets = [-9.1, -7.3, 7.3, 9.1].map(|x| Vec3::new(x, TOP - 1.8, 14.0));
        let snaps = [-14.6, 14.6].map(|x| Vec3::new(x, WAIST + 0.9, -1.0));
        let caps = rivets.into_iter().chain(snaps).map(|at| Button {
            panel: 0,
            point: straps.sheet.nearest(at),
            is_metal: true,
        });
        let caps = caps.collect();

        let legs = ["trousers", "tee_in"].map(|mesh| data.meshes[mesh].corner.iter().copied());
        let legs = legs.into_iter().flatten();
        let mut legs: Vec<u16> = legs.filter(|&p| data.points[usize::from(p)].y < 24.0).collect();
        legs.sort_unstable();
        legs.dedup();
        Self {
            lower: Some(Box::new(Self::apron_skirt(data, WAIST + 1.0, legs))),
            cloth,
            piece,
            panels: vec![straps, bib, chest, band],
            buttons: caps,
            collar: None,
            laces: vec![],
            legs: vec![],
        }
    }

    fn apron_skirt(data: &BodyData, waist: f32, legs: Vec<u16>) -> Self {
        const LOW: f32 = -36.0;
        let piece = over_piece("skirt_knee", (0.5, 4, 4.6));
        let (cloth, mut body) = start(data, &piece);
        body.keep(&|p| {
            // The two lower corners are round.
            let side = front(p) + 3.0;
            let low = p.y - LOW;
            let round = 4.0 - Vec2::new(4.0 - side, 4.0 - low).max(Vec2::ZERO).length();
            all([side, low, round, waist - p.y])
        });
        let pocket = |p: Vec3| block(p.xy(), Vec2::new(0.0, -3.0), Vec2::new(12.5, 9.0), 1.4);
        let mut pockets = body.clone();
        pockets.keep(&|p| all([pocket(p), front(p)]));
        let mut pockets = Panel::new(pockets.raise(&|_| 0.18), 0.16);
        let beside = pockets.sheet.beside_edges(0.4, &|p| 5.4 - p.y);
        pockets.add(Mark::Stitches, beside);
        let space = pockets.sheet.contour(&|p| p.x - 4.0, &|p| 5.4 - p.y);
        pockets.add(Mark::Stitches, space);
        let caps = [-11.6, 11.6].map(|x| Button {
            panel: 0,
            point: pockets.sheet.nearest(Vec3::new(x, 4.9, 12.0)),
            is_metal: true,
        });
        let mut main = Panel::new(body, 0.18);
        main.lined = true;
        Self {
            cloth,
            piece,
            panels: vec![pockets, main],
            buttons: caps.into(),
            collar: None,
            laces: vec![],
            lower: None,
            legs,
        }
    }

    fn boots(data: &BodyData) -> Self {
        let piece = over_piece("boot", (0.6, 3, 0.0));
        let (cloth, mut body) = start(data, &piece);
        // The middle of the left foot. The right foot is its mirror image.
        const MIDDLE: f32 = 18.4;
        let side = |p: Vec3| p.x.abs() - MIDDLE;
        body.keep(&|p| -61.6 - p.y);
        let mut tongue = body.clone();
        tongue.keep(&|p| all([2.4 - side(p).abs(), p.z - 2.0, p.y + 77.0]));
        let mut tongue =
            Panel::new(tongue.raise(&|p| -0.22 + 0.3 * smooth(-65.0, -61.0, p.y)), 0.2);
        tongue.lined = true;

        // The open part for the laces.
        body.keep(&|p| {
            -block(Vec2::new(side(p), p.y), Vec2::new(0.0, -65.6), Vec2::new(0.8, 10.0), 0.7)
                .min(p.z - 1.0)
        });
        let mut main = Panel::new(body, 0.25);
        main.lined = true;
        let beside = main.sheet.beside_edges(0.35, &|_| 1.0);
        main.add(Mark::Stitches, beside);
        // The side parts lie on the front part.
        main.seam(&|p| 12.4 + (p.y + 76.0) * 1.25 - p.z, &|p| p.y + 82.5);
        main.seam(&|p| p.z - 16.4, &|p| p.y + 82.5);
        main.seam(&side, &|p| all([-p.z, p.y + 82.0]));
        let pairs = |foot: f32| {
            let each = [(-63.2, 6.2), (-65.9, 6.0), (-68.6, 6.2), (-71.2, 7.2), (-73.6, 9.3)];
            each.map(|(y, z)| {
                [-1.35, 1.35].map(|x| main.sheet.nearest(Vec3::new((MIDDLE + x) * foot, y, z)))
            })
            .to_vec()
        };
        let laces = vec![(1, pairs(1.0)), (1, pairs(-1.0))];
        Self {
            cloth,
            piece,
            panels: vec![tongue, main],
            buttons: vec![],
            collar: None,
            laces,
            lower: None,
            legs: vec![],
        }
    }

    fn gloves(data: &BodyData) -> Self {
        let piece = over_piece("glove", (0.13, 2, 0.2));
        let (cloth, mut body) = start(data, &piece);
        let left = |p: Vec3| Vec3::new(p.x.abs(), p.y, p.z);
        let bone = |name: &str| data.bone_head(&data.points, data.bone(name));
        let wrist = bone("wrist.L");
        let along = (bone("finger3-1.L") - wrist).normalize();
        let across = (bone("finger5-1.L") - bone("finger2-1.L")).normalize();
        let back = along.cross(across);
        // `back` goes out of the back of the hand: away from the thumb's side of the palm.
        let back = if back.x < 0.0 { -back } else { back };
        let arm = (wrist - bone("lowerarm02.L")).normalize();
        // The arms are far from the body in the start shape.
        body.keep(&|p| (left(p) - wrist).dot(arm) + 4.0);
        let mut main = Panel::new(body, 0.12);
        main.lined = true;
        let beside = main.sheet.beside_edges(0.45, &|_| 1.0);
        main.add(Mark::Stitches, beside);
        main.seam(&|p| (left(p) - wrist).dot(arm) + 0.6, &|p| left(p).x - 38.0);
        // Three lines on the back of the hand.
        for finger in ["finger2-1.L", "finger3-1.L", "finger4-1.L"] {
            let to = bone(finger);
            let way = (to - wrist).normalize();
            let side = way.cross(back).normalize();
            let length = to.distance(wrist);
            let line = main.sheet.contour(&|p| (left(p) - to).dot(side), &|p| {
                let from = left(p) - wrist;
                let s = from.dot(way);
                all([s - length * 0.38, length * 0.92 - s, from.dot(back) - 0.4])
            });
            main.add(Mark::Stitches, line);
        }
        Self {
            cloth,
            piece,
            panels: vec![main],
            buttons: vec![],
            collar: None,
            laces: vec![],
            lower: None,
            legs: vec![],
        }
    }

    /// The garment on this body.
    pub fn on(&self, points: &[Vec3], pieces: &[PieceDrawing]) -> Option<Worn> {
        let look = pieces.iter().find(|p| p.id.starts_with("front")).or(pieces.first())?;
        // The marks of the work belong to the flat pieces.
        let mut drawing = PieceDrawing {
            view: default(),
            extra: default(),
            place: Isometry3d::IDENTITY,
            ..look.clone()
        };
        drawing.view.thickness_mm = look.view.thickness_mm;

        let cage = self.cloth.hang(points, &self.piece, &self.legs);
        let at = self.cloth.surface.mix.apply(&cage);
        let out = quad_normals(&self.cloth.surface, &at);
        let mut worn = Worn::default();
        let mut leather = Shell::default();
        let mut placed = Vec::new();
        for panel in &self.panels {
            let on = panel.sheet.place(&at, &out);
            let [outside, inside] = panel.sheet.shells(&on, panel.thick);
            match panel.solid {
                None => leather.append(&outside),
                Some(solid) => worn.solid.push((solid, outside)),
            }
            if panel.lined {
                worn.solid.push((Solid::Lining, inside));
            }
            for (mark, line) in &panel.lines {
                draw_line(&mut worn, *mark, &panel.sheet.follow(&on, line), line.closed);
            }
            placed.push(on);
        }
        for button in &self.buttons {
            let Placed { at, out } = &placed[button.panel];
            let joints = self.panels[button.panel].sheet.joints(button.point);
            let (at, out) = (at[button.point], out[button.point]);
            if button.is_metal {
                draw_cap(&mut worn, at, out, joints);
            } else {
                draw_button(&mut worn, at, out, joints);
            }
        }
        for (panel, pairs) in &self.laces {
            let sheet = &self.panels[*panel].sheet;
            let holes = pairs.iter().map(|pair| {
                pair.map(|i| (placed[*panel].at[i], placed[*panel].out[i], sheet.joints(i)))
            });
            draw_laces(&mut worn, &holes.collect::<Vec<_>>());
        }
        if let Some((panel, collar)) = &self.collar {
            let line = self.panels[*panel].sheet.follow(&placed[*panel], &collar.line);
            leather.append(&draw_collar(&mut worn, collar, &line));
        }
        worn.leather.push(Wrapped { drawing, shell: leather });
        if let Some(lower) = self.lower.as_ref().and_then(|lower| lower.on(points, pieces)) {
            worn.leather.extend(lower.leather);
            worn.solid.extend(lower.solid);
            worn.thread.append(&lower.thread);
        }
        Some(worn)
    }
}

fn start(data: &BodyData, piece: &Piece) -> (Cloth, Sheet) {
    let cloth = Cloth::new(data, piece.mesh);
    let start = cloth.start_points();
    let sheet = Sheet::new(&cloth.surface, start, &cloth.uvs_in_cm());
    (cloth, sheet)
}

fn side_seams(panel: &mut Panel, top: f32) {
    // Below the arm, the sleeve is far from the body.
    let body = |p: Vec3| all([p.x.abs() - 8.0, 20.5 - p.x.abs(), top - p.y]);
    panel.seam(&|p| p.z + 0.8, &body);
}

/// Puts a line on the leather: stitches, a seam or a zip.
pub fn draw_line(worn: &mut Worn, mark: Mark, line: &[(Vec3, Vec3, Joints)], closed: bool) {
    let points: Vec<Vec3> = line.iter().map(|p| p.0).collect();
    let near: Vec<(Vec3, Joints)> = line.iter().map(|p| (p.0, p.2)).collect();
    if points.len() < 2 {
        return;
    }
    let mut path = Path::along(&points, false, &near);
    path.outs_from(line);
    match mark {
        Mark::Seam => {
            let on: Vec<Vec3> =
                path.points.iter().zip(&path.outs).map(|(p, out)| *p + *out * 0.005).collect();
            let mut seam = Shell::tube::<5>(&on, 0.05, closed);
            seam.joints = (0..seam.positions.len())
                .map(|i| path.joints[(i / 5).min(path.joints.len() - 1)])
                .collect();
            worn.solid.push((Solid::Dark, seam));
        }
        Mark::Stitches => stitches(&mut worn.thread, &path),
        Mark::Zip => zip(worn, &path),
    }
}

/// Stitches of 3.6 mm with 1 mm between them.
fn stitches(thread: &mut Shell, path: &Path) {
    let count = (path.length / 0.46).round().max(1.0);
    let step = path.length / count;
    for i in 0..count as usize {
        let from = (i as f32 + 0.11) * step;
        let line = [(0.0, -0.05), (0.05, 0.022), (0.5, 0.034), (0.95, 0.022), (1.0, -0.05)];
        let line = line.map(|(t, up)| Vec3::new(t * step * 0.78, up, 0.0) / MM_TO_WORLD);
        let mut stitch = Shell::tube::<5>(&line, 0.036 / MM_TO_WORLD, false);
        stitch.extra = vec![[1.0, 0.0]; stitch.positions.len()];
        for (place, p) in stitch.places.iter_mut().zip(&stitch.positions) {
            *place = [p.z * 1.4, p.x];
        }
        let frame = path.frame(from);
        thread.append(
            &stitch.wrap(|p| Frame { at: frame.at + frame.turn * p * MM_TO_WORLD, ..frame }),
        );
    }
}

fn zip(worn: &mut Worn, path: &Path) {
    let mut teeth = Shell::default();
    let bar = |line: &[Vec3], radius: f32, s: f32, teeth: &mut Shell| {
        let frame = path.frame(s);
        let bar = Shell::tube::<6>(line, radius, false);
        teeth.append(&bar.wrap(|p| Frame { at: frame.at + frame.turn * p, ..frame }));
    };
    for i in 1..(path.length / 0.2) as usize {
        // The teeth come from the left and from the right.
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let line = [Vec3::new(0.0, 0.05, -0.1 * side), Vec3::new(0.0, 0.05, 0.26 * side)];
        bar(&line, 0.075, i as f32 * 0.2, &mut teeth);
    }
    // The slider is at the upper end.
    let first = path.points[0].y > path.points[path.points.len() - 1].y;
    let (s, down) = if first { (0.5, 1.0) } else { (path.length - 0.5, -1.0) };
    let line = [Vec3::new(-0.4 * down, 0.16, 0.0), Vec3::new(0.4 * down, 0.16, 0.0)];
    bar(&line, 0.24, s, &mut teeth);
    let line = [Vec3::new(0.2 * down, 0.42, 0.0), Vec3::new(2.2 * down, 0.32, 0.0)];
    bar(&line, 0.13, s, &mut teeth);
    worn.solid.push((Solid::Steel, teeth));
}

/// The cap of a rivet or a snap.
fn draw_cap(worn: &mut Worn, at: Vec3, out: Vec3, joints: Joints) {
    let across = Vec3::X.reject_from_normalized(out).normalize_or(Vec3::X);
    let turn = Quat::from_mat3(&Mat3::from_cols(across, out, across.cross(out)));
    let profile = [(0.45, 0.0), (0.47, 0.06), (0.38, 0.13), (0.2, 0.17), (0.0, 0.18)];
    let place = |p: Vec3| Frame { at: at + turn * p, turn, joints };
    worn.solid.push((Solid::Brass, Shell::lathe(&profile).wrap(place)));
}

fn draw_button(worn: &mut Worn, at: Vec3, out: Vec3, joints: Joints) {
    let across = Vec3::X.reject_from_normalized(out).normalize_or(Vec3::X);
    let turn = Quat::from_mat3(&Mat3::from_cols(across, out, across.cross(out)));
    let place = |p: Vec3| Frame { at: at + turn * p, turn, joints };
    let profile = [
        (0.75, 0.06),
        (0.92, 0.12),
        (0.98, 0.22),
        (0.92, 0.31),
        (0.76, 0.33),
        (0.62, 0.25),
        (0.0, 0.25),
    ];
    worn.solid.push((Solid::Horn, Shell::lathe(&profile).wrap(place)));
    let hole = 0.17;
    for (x, z) in [(hole, hole), (hole, -hole)] {
        let line = [
            Vec3::new(-x, 0.2, -z),
            Vec3::new(-x * 0.8, 0.29, -z * 0.8),
            Vec3::new(x * 0.8, 0.29, z * 0.8),
            Vec3::new(x, 0.2, z),
        ];
        let mut thread = Shell::tube::<6>(&line, 0.045, false);
        thread.extra = vec![[1.0, 0.0]; thread.positions.len()];
        worn.thread.append(&thread.wrap(place));
    }
}

/// A collar that stands. `line` is the edge of the neck.
fn draw_collar(worn: &mut Worn, collar: &Collar, line: &[(Vec3, Vec3, Joints)]) -> Shell {
    const THICK: f32 = 0.32;
    let count = line.len() as f32;
    let middle = line.iter().map(|p| p.0).sum::<Vec3>() / count;
    let near: Vec<(Vec3, Joints)> = line.iter().map(|p| (p.0, p.2)).collect();
    let mut points: Vec<Vec3> = line.iter().map(|p| p.0).collect();
    // The line starts at the middle of the front, and goes to the left of the wearer.
    points.pop();
    let first = (0..points.len())
        .min_by(|&a, &b| {
            let side = |p: Vec3| p.x.abs() + if p.z > middle.z { 0.0 } else { 100.0 };
            side(points[a]).total_cmp(&side(points[b]))
        })
        .unwrap_or(0);
    points.rotate_left(first);
    if points[points.len() / 4].x < 0.0 {
        points[1..].reverse();
    }
    let mut path = Path::along(&points, true, &near);
    path.soften(6);
    path.find_outs(|p, _| Vec3::new(p.x - middle.x, 0.0, p.z - middle.z).normalize_or(Vec3::Z));
    let (from, to) = (collar.open / 2.0, path.length - collar.open / 2.0);
    let columns = ((to - from) / 0.5).ceil() as usize;
    const ROWS: usize = 8;
    let place = |s: f32, h: f32, side: f32| {
        let frame = path.frame(s);
        let out = frame.turn * Vec3::Y;
        // The front ends have round corners.
        let end = (s - from).min(to - s);
        let round = (1.0 - end / 1.4).max(0.0);
        let high = collar.height * (1.0 - 0.35 * round * round);
        let lean = 0.45 * h * h - 0.1 * h;
        // The lower edge goes below the edge of the body.
        frame.at + Vec3::Y * (h * high - 0.25) + out * (lean + side * THICK / 2.0 + 0.05)
    };
    let mut shell = Shell::default();
    // Across the collar: up on the outside, over the top, down on the inside.
    let mut across: Vec<(f32, f32)> =
        (0..=ROWS).map(|r| (r as f32 / ROWS as f32 * 0.96, 1.0)).collect();
    across.extend([(0.99, 0.7), (1.0, 0.0), (0.99, -0.7)]);
    across.extend((0..=ROWS).rev().map(|r| (r as f32 / ROWS as f32 * 0.96, -1.0)));
    let width = across.len() as u32;
    for c in 0..=columns {
        let s = from + (to - from) * c as f32 / columns as f32;
        // The two ends close.
        let thin = if c == 0 || c == columns { 0.0 } else { 1.0 };
        let mut along = 0.0;
        for (r, (h, side)) in across.iter().enumerate() {
            let p = place(s, *h, side * thin);
            if r > 0 {
                along += p.distance(shell.positions[shell.positions.len() - 1]).max(0.01);
            }
            shell.positions.push(p);
            shell.places.push([s / MM_TO_WORLD, along / MM_TO_WORLD]);
            shell.joints.push(path.frame(s).joints);
        }
    }
    for c in 0..columns as u32 {
        for r in 0..width - 1 {
            let k = c * width + r;
            shell.triangles.extend([k, k + 1, k + width + 1, k, k + width + 1, k + width]);
        }
    }
    // The way around the neck decides which side of the triangles is out.
    let [a, b, c] =
        [0, 1, 2].map(|i| shell.positions[shell.triangles[i + width as usize * 60] as usize]);
    if (b - a).cross(c - a).dot(a - middle) < 0.0 {
        shell.triangles.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
    }
    shell.normals = vec![Vec3::ZERO; shell.positions.len()];
    for t in shell.triangles.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| shell.positions[i as usize]);
        t.iter().for_each(|&i| shell.normals[i as usize] += (b - a).cross(c - a));
    }
    shell.normals.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
    shell.extra = vec![[0.0; 2]; shell.positions.len()];
    shell.find_turns();

    let row = |h: f32| -> Vec<(Vec3, Vec3, Joints)> {
        let steps = (columns * 2).max(2);
        let inner = |c: usize| from + 0.5 + (to - from - 1.0) * c as f32 / steps as f32;
        (0..=steps)
            .map(|c| {
                let frame = path.frame(inner(c));
                (place(inner(c), h, 1.0), frame.turn * Vec3::Y, frame.joints)
            })
            .collect()
    };
    for h in [0.13, 0.87] {
        draw_line(worn, Mark::Stitches, &row(h), false);
    }
    shell
}

/// Metal eyelets, and one lace that crosses between them. It ends in a bow.
fn draw_laces(worn: &mut Worn, holes: &[[(Vec3, Vec3, Joints); 2]]) {
    const LACE: f32 = 0.13;
    let mut metal = Shell::default();
    for (at, out, joints) in holes.iter().flatten() {
        let across = out.any_orthonormal_vector();
        let turn = Quat::from_mat3(&Mat3::from_cols(across, *out, across.cross(*out)));
        let ring = [(0.17, 0.0), (0.34, 0.0), (0.33, 0.06), (0.25, 0.09), (0.17, 0.02)];
        let place = |p: Vec3| Frame { at: *at + turn * p, turn, joints: *joints };
        metal.append(&Shell::lathe(&ring).wrap(place));
    }
    worn.solid.push((Solid::Brass, metal));
    let mut lace = Shell::default();
    let mut add = |line: &[Vec3], joints: Joints| {
        let mut part = Shell::tube::<8>(&curve(line, 6), LACE, false);
        part.joints = vec![joints; part.positions.len()];
        lace.append(&part);
    };
    let over = |a: (Vec3, Vec3), b: (Vec3, Vec3), high: f32, add: &mut dyn FnMut(&[Vec3])| {
        let middle = (a.0 + b.0) / 2.0 + (a.1 + b.1).normalize_or(Vec3::Z) * high;
        let near = |p: (Vec3, Vec3), to: Vec3| p.0.lerp(to, 0.25) + p.1 * 0.12;
        add(&[a.0 - a.1 * 0.1, a.0 + a.1 * 0.1, near(a, middle), middle, near(b, middle)]);
        add(&[middle, near(b, middle), b.0 + b.1 * 0.1, b.0 - b.1 * 0.1]);
    };
    let end = |h: &(Vec3, Vec3, Joints)| (h.0, h.1);
    let last = holes.len() - 1;
    let joints = holes[last][0].2;
    over(end(&holes[last][0]), end(&holes[last][1]), 0.12, &mut |l| add(l, joints));
    for pair in holes.windows(2) {
        let joints = pair[0][0].2;
        over(end(&pair[1][0]), end(&pair[0][1]), 0.12, &mut |l| add(l, joints));
        over(end(&pair[1][1]), end(&pair[0][0]), 0.3, &mut |l| add(l, joints));
    }
    let [a, b] = [0, 1].map(|k| end(&holes[0][k]));
    let joints = holes[0][0].2;
    over(a, b, 0.2, &mut |l| add(l, joints));
    let out = (a.1 + b.1).normalize_or(Vec3::Z);
    let knot = (a.0 + b.0) / 2.0 + out * 0.32;
    let across = (b.0 - a.0).normalize_or(Vec3::X);
    let down = across.cross(out);
    let down = if down.y > 0.0 { -down } else { down };
    for side in [-1.0, 1.0] {
        let p = |x: f32, y: f32, z: f32| knot + across * (x * side) + down * y + out * z;
        // A loop and a free end.
        add(
            &[
                p(0.0, 0.0, 0.05),
                p(0.9, 0.1, 0.3),
                p(2.0, 0.9, 0.25),
                p(2.2, 1.7, 0.1),
                p(1.6, 1.6, 0.05),
                p(0.7, 0.6, 0.1),
                p(0.0, 0.05, 0.05),
            ],
            joints,
        );
        add(&[p(0.0, 0.0, 0.0), p(0.45, 0.9, 0.2), p(0.8, 2.0, 0.1), p(0.95, 3.1, 0.05)], joints);
    }
    add(
        &[knot - down * 0.2 + out * 0.1, knot + out * 0.16, knot + down * 0.22 + out * 0.1],
        joints,
    );
    worn.solid.push((Solid::Dark, lace));
}

/// A smooth line through all the points.
fn curve(line: &[Vec3], steps: usize) -> Vec<Vec3> {
    let point = |i: isize| line[i.clamp(0, line.len() as isize - 1) as usize];
    let sides = (0..line.len() as isize - 1).flat_map(|i| {
        let [a, b, c, d] = [-1, 0, 1, 2].map(|k| point(i + k));
        (0..steps).map(move |s| {
            let t = s as f32 / steps as f32;
            let (from, to) = ((c - a) * 0.5, (d - b) * 0.5);
            let bend = (b - c) * 2.0 + from + to;
            b + (from + ((c - b) - from - bend + (bend * t)) * t) * t
        })
    });
    sides.chain(line.last().copied()).collect()
}

/// A leather sole. `side` is the mesh of a usual sole, with its rings from the top to the ground.
pub fn sole(worn: &mut Worn, usual: &Part) {
    let count = usual.positions.len() / 4;
    let ring = &usual.positions[count..2 * count];
    let middle = ring.iter().sum::<Vec3>() / count as f32;
    let joints = usual.joints[0];
    let line: Vec<(Vec3, Vec3, Joints)> = (0..=count)
        .map(|i| {
            let p = ring[i % count];
            let out = Vec3::new(p.x - middle.x, 0.0, p.z - middle.z).normalize_or(Vec3::Z);
            (p - out * 0.12 + Vec3::Y * 0.03, Vec3::Y, joints)
        })
        .collect();
    draw_line(worn, Mark::Stitches, &line, false);
    worn.solid.push((
        Solid::Sole,
        Shell {
            positions: usual.positions.clone(),
            normals: usual.normals.clone(),
            places: vec![[0.0; 2]; usual.positions.len()],
            extra: vec![[0.0; 2]; usual.positions.len()],
            turns: vec![],
            joints: usual.joints.clone(),
            triangles: usual.triangles.clone(),
        },
    ));
}
