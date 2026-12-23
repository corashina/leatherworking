//! A belt and a watch strap. Both close with a buckle: one end goes around the bar of the buckle
//! and back, the other end goes through the buckle and lies on the first.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use craft::PieceView;
use leather_core::Point;
use leather_core::ecs::MM_TO_WORLD;
use leather_render::{PieceDrawing, flat_meshes};

use super::path::{self, Cut, Path, section, solids};
use super::shell::{Frame, Joints, Shell};
use super::{Solid, Worn, Wrapped, smooth};
use crate::data::BodyData;
use crate::figure::Figure;

/// A place along a strap: the distance on the body, and the height of the middle of the leather
/// above the clothes. In mm.
type Lay = (f32, f32);

/// The end of a strap that goes around a bar. `d` is the distance on the leather from the bar.
/// It is negative on the part that lies below. `radius` goes to the middle of the leather.
fn around_bar(d: f32, radius: f32, thick: f32) -> Lay {
    let low = thick / 2.0;
    let arc = radius * FRAC_PI_2;
    if d.abs() < arc {
        let turn = d / radius;
        return (radius - radius * turn.cos(), low + radius + radius * turn.sin());
    }
    let far = d.abs() - arc + radius;
    if d < 0.0 {
        return (far, low);
    }
    // Behind the bar, the two layers come together.
    let near = 1.5 * thick + 0.2;
    let open = low + 2.0 * radius;
    (far, open + (near - open).min(0.0) * smooth(radius, radius + 18.0, far))
}

/// The part of the strap with the buckle. `back` is the length of the part below.
fn buckle_part(d: f32, radius: f32, thick: f32, back: f32) -> Lay {
    let (s, h) = around_bar(d, radius, thick);
    let down = if d > 0.0 { smooth(back, back + 28.0, s) } else { 0.0 };
    (s, h + (thick / 2.0 - h) * down)
}

/// The height of the part that goes through the buckle, `s` mm after the bar.
fn tail_height(s: f32, radius: f32, below: f32, thick: f32, back: f32, frame: f32) -> f32 {
    let free = thick / 2.0;
    // The top of the buckle part, then half of this part.
    let bar = below + 2.0 * radius + free + 0.2;
    let double = 2.0 * below + free + 0.6;
    let single = below + free + 0.4;
    let mut h = free + (bar - free) * smooth(-frame * 0.75, 0.0, s);
    h += (double - h) * smooth(radius, radius + 18.0, s);
    h + (single - h) * smooth(back, back + 28.0, s)
}

/// Puts a flat piece on a path. `lay` gives the place for each x of the piece.
pub fn wrap_piece(
    piece: &PieceDrawing,
    thick: f32,
    step: f32,
    path: &Path,
    lay: impl Fn(f32) -> Lay,
    thread: &mut Shell,
) -> Wrapped {
    let mut drawing = piece.clone();
    drawing.place = Isometry3d::IDENTITY;
    drawing.view.thickness_mm = thick;
    // The marks need the full outline. The mesh does not.
    let few = PieceDrawing {
        view: PieceView { outline: few_points(&drawing.view.outline), ..drawing.view.clone() },
        ..drawing.clone()
    };
    let [leather, stitches] = flat_meshes(&few);
    let mut shell = Shell::flat(&leather, 0.0);
    let (low, high) = ends(piece);
    let count = ((high - low) / step).ceil() as usize;
    let cuts: Vec<f32> = (1..count).map(|i| low + (high - low) * i as f32 / count as f32).collect();
    shell.divide_piece(&cuts);
    // A piece can lie on the path with its x to the start of the path.
    let (way, base) = if lay(high).0 < lay(low).0 {
        (-1.0, Quat::from_rotation_y(std::f32::consts::PI))
    } else {
        (1.0, Quat::IDENTITY)
    };
    let place = |p: Vec3| {
        let (s, h) = lay(p.x);
        let (a, b) = (lay(p.x - 0.3), lay(p.x + 0.3));
        let turn = (b.1 - a.1).atan2((b.0 - a.0) * way);
        let frame = path.frame(s * MM_TO_WORLD);
        let up = frame.turn * Vec3::Y;
        let turn = frame.turn * base * Quat::from_rotation_z(turn);
        let from_middle = Vec3::new(0.0, p.y - thick / 2.0, p.z);
        let joints = path.joints_at(s * MM_TO_WORLD, p.z * way * MM_TO_WORLD);
        Frame { at: frame.at + (up * h + turn * from_middle) * MM_TO_WORLD, turn, joints }
    };
    thread.append(&Shell::flat(&stitches, thick).wrap(place));
    Wrapped { drawing, shell: shell.wrap(place) }
}

/// The same outline with less points on its straight sides. A long side keeps some points, so the
/// mesh has no long triangles. A bend cuts each long triangle into many small ones.
fn few_points(outline: &[Point]) -> Vec<Point> {
    const FAR_MM: f32 = 0.08;
    const LONG_MM: f32 = 25.0;
    let n = outline.len();
    let mut keep = vec![false; n];
    // Start at the two ends, which are far from each other.
    let by_x = |a: &usize, b: &usize| outline[*a].x.total_cmp(&outline[*b].x);
    let (Some(low), Some(high)) = ((0..n).min_by(by_x), (0..n).max_by(by_x)) else {
        return outline.to_vec();
    };
    (keep[low], keep[high]) = (true, true);
    let mut open = vec![(low, high), (high, low)];
    while let Some((a, b)) = open.pop() {
        let count = (b + n - a) % n;
        let (from, to) = (Vec2::from(xy(outline[a])), Vec2::from(xy(outline[b])));
        let way = (to - from).normalize_or_zero();
        let far = |k: &usize| {
            let p = Vec2::from(xy(outline[(a + k) % n])) - from;
            way.perp_dot(p).abs().max(-way.dot(p)).max(way.dot(p) - from.distance(to))
        };
        let Some(most) = (1..count).max_by(|i, j| far(i).total_cmp(&far(j))) else { continue };
        if far(&most) > FAR_MM {
            let middle = (a + most) % n;
            keep[middle] = true;
            open.extend([(a, middle), (middle, b)]);
        }
    }
    let kept: Vec<Point> = (0..n).filter(|&i| keep[i]).map(|i| outline[i]).collect();
    let sides = kept.iter().zip(kept.iter().cycle().skip(1));
    sides
        .flat_map(|(a, b)| {
            let count = (Vec2::from(xy(*a)).distance(xy(*b).into()) / LONG_MM).ceil().max(1.0);
            (0..count as usize).map(move |k| {
                let t = k as f32 / count;
                Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
            })
        })
        .collect()
}

fn xy(p: Point) -> [f32; 2] {
    [p.x, p.y]
}

/// The lowest and the highest x of a piece.
pub fn ends(piece: &PieceDrawing) -> (f32, f32) {
    let x = piece.view.outline.iter().map(|p| p.x);
    (x.clone().fold(f32::MAX, f32::min), x.fold(f32::MIN, f32::max))
}

/// A ring of leather around the layers of a strap. `size` is the free height and width in mm.
pub fn keeper(
    piece: &PieceDrawing,
    path: &Path,
    s: f32,
    size: Vec2,
    thread: &mut Shell,
) -> Wrapped {
    let frame = path.frame(s * MM_TO_WORLD);
    let thick = piece.view.thickness_mm;
    let corner = 1.2f32;
    let half = Vec2::new(size.x / 2.0, size.y / 2.0);
    let mut line = Vec::new();
    for (i, (h, z)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate()
    {
        for k in 0..=4 {
            let turn = (i as f32 + 2.0 + k as f32 / 4.0) * FRAC_PI_2;
            // The corners start below the strap.
            let round = Vec2::new(turn.cos(), turn.sin()) * corner;
            let at = Vec2::new(h, z) * (half - corner) + round;
            let local = Vec3::new(0.0, at.x + half.x, at.y);
            line.push(frame.at + frame.turn * local * MM_TO_WORLD);
        }
    }
    let near = [(frame.at, frame.joints)];
    let mut ring = Path::along(&line, true, &near);
    let middle = frame.at + frame.turn * Vec3::Y * half.x * MM_TO_WORLD;
    let axis = frame.turn * Vec3::X;
    ring.find_outs(|p, along| {
        let out = along.cross(axis);
        if out.dot(p - middle) < 0.0 { -out } else { out }
    });
    let (low, high) = ends(piece);
    let length = ring.length / MM_TO_WORLD;
    let lay = |x: f32| ((x - low) / (high - low) * length, thick / 2.0);
    wrap_piece(piece, thick, 0.8, &ring, lay, thread)
}

/// The frame at the bar of a buckle. +x goes to the free end, as `leather_render` needs it.
pub fn buckle_place(
    path: &Path,
    bar: f32,
    radius: f32,
    thick: f32,
    frame_mm: f32,
) -> (Isometry3d, Joints) {
    let frame = path.frame(bar * MM_TO_WORLD);
    let high = thick / 2.0 + radius;
    // The far side of the buckle lies on the part that goes through it.
    let tilt = ((high - thick - 2.5) / frame_mm).clamp(-0.6, 0.6).asin();
    let turn =
        frame.turn * Quat::from_rotation_z(tilt) * Quat::from_rotation_y(std::f32::consts::PI);
    (Isometry3d::new(frame.at + frame.turn * Vec3::Y * high * MM_TO_WORLD, turn), frame.joints)
}

/// A free end, a buckle and a second strap, from place to place on a path. `from` and `to` are in
/// mm on the path. `ends` tells for each strap where it goes around a ring or a hook. `None` means
/// that this end is sewn to the bag.
pub struct Joined<'a> {
    /// This strap has the holes. Its x goes from the bag to the free end.
    pub free: &'a PieceDrawing,
    pub free_thick: f32,
    pub free_fold: Option<f32>,
    /// This strap has the buckle.
    pub fixed: &'a PieceDrawing,
    pub fixed_thick: f32,
    pub fixed_fold: Option<f32>,
    /// Where it goes around the bar of the buckle.
    pub bar: f32,
    pub buckle: String,
    pub rivet: Option<String>,
}

impl Joined<'_> {
    /// Gives the place of the buckle on the path, in mm.
    pub fn wear(&self, path: &Path, from: f32, to: f32, worn: &mut Worn) -> f32 {
        const FRAME: f32 = 26.0;
        let free_low = ends(self.free).0;
        let (low, high) = ends(self.fixed);
        // The fixed strap can start at its buckle, or end there.
        let turned = self.bar > (low + high) / 2.0;
        let back = if turned { high - self.bar } else { self.bar - low };
        let far = self.fixed_fold.unwrap_or(if turned { low } else { high });
        let long = (far - self.bar).abs();
        let radius = 2.4 + self.fixed_thick / 2.0;
        let bar_at = to - long;
        let start = self.free_fold.unwrap_or(free_low);
        let holes = self.free.view.round_holes.iter().map(|h| h.0.x);
        let last = holes.clone().fold(f32::MIN, f32::max);
        // The row of size holes is at the free end. All other holes have rivets.
        let sizes = holes.filter(|x| *x > start + 80.0 && *x > last - 210.0);
        let (hole, scale) = best_hole(sizes, bar_at - from, |hole| hole - start);
        let free = |x: f32| {
            let d = (x - start) * if x > start { scale } else { 1.0 };
            if d < (bar_at - from) / 2.0 && self.free_fold.is_some() {
                let (s, h) =
                    buckle_part(d, 2.4 + self.free_thick / 2.0, self.free_thick, start - free_low);
                return (from + s, h);
            }
            let s = from + d;
            // After the buckle, the free end keeps its length.
            let s = if x > hole { from + (hole - start) * scale + (x - hole) } else { s };
            let h = tail_height(s - bar_at, radius, self.fixed_thick, self.free_thick, back, FRAME);
            (s, h)
        };
        worn.leather.push(wrap_piece(
            self.free,
            self.free_thick,
            6.0,
            path,
            free,
            &mut worn.thread,
        ));
        let fixed = |x: f32| {
            let d = if turned { self.bar - x } else { x - self.bar };
            let (thick, half) = (self.fixed_thick, long / 2.0);
            if d < half {
                let (s, h) = buckle_part(d, radius, thick, back);
                return (bar_at + s, h);
            }
            if self.fixed_fold.is_none() {
                return (bar_at + d, thick / 2.0);
            }
            let end = if turned { far - low } else { high - far };
            let (s, h) = buckle_part(long - d, radius, thick, end);
            (to - s, h)
        };
        worn.leather.push(wrap_piece(
            self.fixed,
            self.fixed_thick,
            6.0,
            path,
            fixed,
            &mut worn.thread,
        ));
        let (place, joints) = buckle_place(path, bar_at + radius, radius, self.fixed_thick, FRAME);
        worn.add_hardware(&self.buckle, place, &joints);

        let Some(rivet) = &self.rivet else { return bar_at };
        let inside = |x: f32| if turned { x > self.bar } else { x < self.bar };
        // The caps on the inside are not visible.
        let free_caps = self.free.view.round_holes.iter().map(|h| h.0.x).filter(|x| *x < start);
        let fixed_caps = self.fixed.view.round_holes.iter().map(|h| h.0.x);
        let places = free_caps
            .map(|x| 2.0 * start - x)
            .map(|x| (free(x), self.free_thick))
            .chain(fixed_caps.filter(|x| !inside(*x)).map(|x| (fixed(x), self.fixed_thick)));
        for ((s, h), thick) in places.collect::<Vec<_>>() {
            let frame = path.frame(s * MM_TO_WORLD);
            let at = frame.at + frame.turn * Vec3::Y * (h + thick / 2.0) * MM_TO_WORLD;
            worn.add_hardware(rivet, Isometry3d::new(at, frame.turn), &frame.joints);
        }
        bar_at
    }
}

/// The hole for this body, and how much the free part of the leather must become longer.
/// `length` gives the length on the leather for a hole.
fn best_hole(
    holes: impl Iterator<Item = f32>,
    wanted: f32,
    length: impl Fn(f32) -> f32,
) -> (f32, f32) {
    let scale = |hole: f32| wanted / length(hole);
    let best = holes.min_by(|a, b| scale(*a).ln().abs().total_cmp(&scale(*b).ln().abs()));
    let best = best.unwrap_or(0.0);
    (best, scale(best))
}

const BELT_FOLD: f32 = -484.0;
const BELT_FRAME: f32 = 40.0;

pub fn belt(data: &BodyData, figure: &Figure, pieces: &[PieceDrawing]) -> Option<Worn> {
    let strap = pieces.iter().find(|p| p.id == "strap")?;
    let at = Vec3::new(0.0, figure.waist - 2.4, 0.0);
    let cut = Cut { at, up: Vec3::Y, half_width: 1.9 };
    let arms = data.arm_bones();
    let near = section(&solids(figure, &[]), &cut, |_, joints| !arms.contains(&joints.0[0]));
    let path = Path::around(&near, &cut, Vec3::Z, 0.18);
    if path.points.is_empty() {
        return None;
    }
    let around = path.length / MM_TO_WORLD;
    let thick = strap.view.thickness_mm;
    let radius = 2.5 + thick / 2.0;
    let back = BELT_FOLD - ends(strap).0;
    // Only the plain part between the buckle and the holes changes its length.
    let start = BELT_FOLD + back + 35.0;
    let holes = strap.view.round_holes.iter().map(|h| h.0.x).filter(|x| *x > 300.0);
    let fixed = start - BELT_FOLD;
    let (hole, scale) = best_hole(holes, around - 8.0 - fixed - 50.0, |hole| hole - 50.0 - start);
    let on_body = move |x: f32| {
        let free = (x.min(hole - 50.0) - start).max(0.0);
        x - BELT_FOLD + free * (scale - 1.0)
    };
    let mut worn = Worn::default();
    let lay = |x: f32| {
        let d = on_body(x);
        if d < around / 2.0 {
            return buckle_part(d, radius, thick, back);
        }
        let s = d - (radius * FRAC_PI_2 - radius);
        (s, tail_height(s - around, radius, thick, thick, back, BELT_FRAME))
    };
    worn.leather.push(wrap_piece(strap, thick, 4.0, &path, lay, &mut worn.thread));
    if let Some(piece) = pieces.iter().find(|p| p.id == "keeper") {
        let size = Vec2::new(3.0 * thick + 1.2, 38.0 + 1.0);
        worn.leather.push(keeper(piece, &path, 44.0, size, &mut worn.thread));
    }
    let (place, joints) = buckle_place(&path, radius, radius, thick, BELT_FRAME);
    worn.add_hardware("belt_buckle_38", place, &joints);
    Some(worn)
}

/// The distance from the middle of the watch to a bar.
const LUG: f32 = 22.5;

/// The way of a strap around the left wrist. It starts at the back of the hand.
pub struct WristPath {
    pub path: Path,
    /// Along the arm, to the hand.
    pub up: Vec3,
    pub back_of_hand: Vec3,
}

pub fn wrist(data: &BodyData, figure: &Figure, solids: &[path::Solid]) -> Option<WristPath> {
    let head = |name: &str| figure.bones[data.bone(name)];
    let wrist = head("wrist.L");
    let up = (wrist - head("lowerarm02.L")).normalize_or(Vec3::NEG_Y);
    let fingers = head("finger3-1.L") - wrist;
    let back_of_hand = fingers.cross(head("finger5-1.L") - head("finger2-1.L"));
    let cut = Cut { at: wrist - up * 2.6, up, half_width: 1.0 };
    let bones = ["lowerarm01.L", "lowerarm02.L", "wrist.L"].map(|b| data.bone(b) as u16);
    let near = section(solids, &cut, |_, joints| bones.contains(&joints.0[0]));
    let path = Path::around(&near, &cut, back_of_hand, 0.05);
    (!path.points.is_empty()).then_some(WristPath { path, up, back_of_hand })
}

pub fn watch(
    data: &BodyData,
    figure: &Figure,
    pieces: &[PieceDrawing],
    over: &[&Shell],
) -> Option<Worn> {
    let find = |id: &str| pieces.iter().find(|p| p.id == id);
    let (tail, part) = (find("tail_top")?, find("buckle_top")?);
    let WristPath { path, .. } = wrist(data, figure, &solids(figure, over))?;
    // The front leather and its lining are one layer here.
    let thick = tail.view.thickness_mm + find("tail_lining").map_or(0.0, |p| p.view.thickness_mm);
    let (tail_lug, part_lug, bar) = (-54.0, 38.5, -36.5);
    let around = path.length / MM_TO_WORLD;
    let radius = 1.0 + thick / 2.0;
    let holes = tail.view.round_holes.iter().map(|h| h.0.x);
    let whole = around - 2.0 * LUG;
    let (_, scale) = best_hole(holes, whole, |hole| hole - tail_lug + part_lug - bar);
    let bar_at = around - LUG - (part_lug - bar) * scale;
    let back = 10.0;

    let mut worn = Worn::default();
    let lug_height = 3.4;
    let to_lug = |away: f32, h: f32| h + (lug_height - h) * smooth(16.0, 2.0, away);
    // The part around a bar of the watch is behind the case, so it goes only a little down.
    let lay = |x: f32| {
        let s = LUG + (x - tail_lug).max(-4.0) * scale;
        let h = tail_height(s - bar_at, radius, thick, thick, back, 14.0);
        (s, to_lug(s - LUG, h))
    };
    worn.leather.push(wrap_piece(tail, thick, 1.5, &path, lay, &mut worn.thread));
    let lay = |x: f32| {
        let d = (x.min(part_lug + 4.0) - bar) * if x > bar { scale } else { 1.0 };
        let (s, h) = buckle_part(d, radius, thick, back);
        let s = s + bar_at;
        (s, to_lug(around - LUG - s, h))
    };
    worn.leather.push(wrap_piece(part, thick, 1.0, &path, lay, &mut worn.thread));
    for (id, s) in [("keeper_fixed", 12.0), ("keeper_free", 24.0)] {
        if let Some(piece) = find(id) {
            let size = Vec2::new(2.6 * thick + 0.8, 18.8);
            worn.leather.push(keeper(piece, &path, bar_at + s, size, &mut worn.thread));
        }
    }
    let (place, joints) = buckle_place(&path, bar_at + radius, radius, thick, 12.0);
    worn.add_hardware("watch_buckle_18", place, &joints);
    watch_case(&path, &mut worn);
    Some(worn)
}

/// A plain watch of 38 mm. Without it, the strap has no use.
fn watch_case(path: &Path, worn: &mut Worn) {
    let frame = path.frame(0.0);
    let mut add = |solid, shell: Shell| {
        let place = |p: Vec3| Frame { at: frame.at + frame.turn * p * MM_TO_WORLD, ..frame };
        worn.solid.push((solid, shell.wrap(place)));
    };
    let case = [
        (0.0, 0.6),
        (15.0, 0.6),
        (18.0, 2.0),
        (19.0, 3.5),
        (19.0, 6.6),
        (18.2, 8.0),
        (16.6, 8.6),
        (16.6, 7.6),
    ];
    add(Solid::Steel, Shell::lathe(&case));
    add(Solid::Dial, Shell::lathe(&[(16.7, 7.7), (0.0, 7.7)]));
    let bar = |a: Vec2, b: Vec2, r: f32, h: f32| {
        Shell::wire(&[Vec3::new(a.x, h, a.y), Vec3::new(b.x, h, b.y)], r, false)
    };
    for hour in 0..12 {
        let way = Vec2::from_angle(hour as f32 / 12.0 * std::f32::consts::TAU);
        add(Solid::Dark, bar(way * 13.0, way * 15.4, 0.28, 7.75));
    }
    add(Solid::Dark, bar(Vec2::ZERO, Vec2::from_angle(2.6) * 8.6, 0.42, 8.1));
    add(Solid::Dark, bar(Vec2::ZERO, Vec2::from_angle(-0.5) * 12.8, 0.32, 8.3));
    add(Solid::Steel, bar(Vec2::Y * 18.5, Vec2::Y * 21.8, 1.9, 5.0));
    for x in [-1.0, 1.0] {
        for z in [-11.0, 11.0] {
            let line = [
                Vec3::new(13.0 * x, 5.4, z),
                Vec3::new(19.5 * x, 4.8, z),
                Vec3::new(24.0 * x, 2.6, z),
            ];
            add(Solid::Steel, Shell::wire(&line, 1.3, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_leather_around_a_bar_has_no_step() {
        let mut last = buckle_part(-60.0, 4.5, 4.0, 60.0);
        for i in 1..1800 {
            let next = buckle_part(-60.0 + i as f32 * 0.1, 4.5, 4.0, 60.0);
            let step = Vec2::from(next).distance(last.into());
            assert!((0.05..0.13).contains(&step), "{i}: {last:?} {next:?}");
            last = next;
        }
        assert!((last.1 - 2.0).abs() < 1e-3);
    }

    #[test]
    fn the_free_end_is_above_the_buckle_part() {
        for i in 0..150 {
            let s = i as f32 + 5.0;
            let below = buckle_part(s + 4.5 * (FRAC_PI_2 - 1.0), 4.5, 4.0, 82.0);
            let above = tail_height(below.0, 4.5, 4.0, 4.0, 82.0, 40.0);
            assert!(above - below.1 >= 4.0, "{s}: {below:?} {above}");
        }
    }
}
