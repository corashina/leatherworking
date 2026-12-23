//! Joins pieces that do not lie flat on each other: side panels, tabs, loops and handles.
//! The stack with the active piece stays flat. All other joined pieces take their place around it.
//! All lengths are in mm.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use craft::ItemWork;
use leather_core::ecs::MM_TO_WORLD;
use leather_core::{Point, nearest_on_path, path_length, point_along, polygon_contains};
use leather_data::{Action, Job, Line, Piece, StepKind, shape::bounds};

use crate::arrange::{PieceDrawing, is_done, lowest, stack};
use crate::bend::Bend;
use crate::fold::{fold_group, mm, world};
use crate::form::{Stand, Wrap};
use crate::hardware::{Fitted, What};

/// The bend of a flange, when the data has no fold for it.
const FLANGE_RADIUS_MM: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The strip stands along a line of the body.
    Panel,
    /// The part lies on the body at one place, or at two places with a loop between them.
    Patch,
}

/// Places on `body` that meet places on `part`.
#[derive(Clone, Debug)]
struct Link {
    kind: Kind,
    body: String,
    part: String,
    /// One pair of lines for each seam. The lines have the same direction.
    lines: Vec<[Vec<Point>; 2]>,
}

pub fn line_piece(line: &Line) -> &str {
    match line {
        Line::AlongEdge(l) => &l.piece,
        Line::Free(l) => &l.piece,
    }
}

/// A place on a piece: x, height, -y.
fn flat(p: Point, height_mm: f32) -> Vec3 {
    Vec3::new(p.x, height_mm, -p.y)
}

/// Where a place of the piece is on the bench.
pub fn on_bench(piece: &PieceDrawing, p: Vec3) -> Isometry3d {
    mm(piece.place) * piece.extra.form.place(p).0
}

/// True when the two pieces have the same size, thus one is the back or the lining of the other.
pub fn same_size(a: &Piece, b: &Piece) -> bool {
    let size = |p: &Piece| {
        let (low, high) = bounds(&p.outline.0);
        Vec2::new(high.x - low.x, high.y - low.y)
    };
    size(a).distance(size(b)) < 6.0
}

fn links(work: &ItemWork, job: &Job) -> Vec<Link> {
    let mut links: Vec<Link> = Vec::new();
    let mut panels: Vec<(String, String)> = Vec::new();
    let steps: Vec<_> = job.steps().collect();
    for (i, step) in steps.iter().enumerate() {
        let Action::JoinPanel { to, .. } = &step.action else { continue };
        // The clips already hold the panel at its place.
        let is_current = work.step().is_some_and(|s| s.id == step.id);
        let clipped = is_current && work.part().is_some_and(|p| p.index > 0);
        let next = steps[i..].iter().find_map(|s| match &s.action {
            Action::Stitch { seams } => Some(seams),
            _ => None,
        });
        for seam in next.into_iter().flatten().filter_map(|id| job.seam(id)) {
            let Some(body) = seam.lines.iter().find(|l| line_piece(l) == to) else { continue };
            for part in seam.lines.iter().filter(|l| line_piece(l) != to) {
                panels.push((to.clone(), line_piece(part).into()));
                if let (true, Some(a), Some(b)) =
                    (clipped || is_done(work, step), job.line(body), job.line(part))
                {
                    let lines = vec![[a, b]];
                    let (body, part) = (to.clone(), line_piece(part).into());
                    links.push(Link { kind: Kind::Panel, body, part, lines });
                }
            }
        }
    }
    let area = |id: &str| {
        let size = job.piece(id).map(|p| bounds(&p.outline.0));
        size.map_or(0.0, |(low, high)| (high.x - low.x) * (high.y - low.y))
    };
    let mut patches: BTreeMap<(String, String), Vec<[Vec<Point>; 2]>> = BTreeMap::new();
    let mut add = |a: (&str, Vec<Point>), b: (&str, Vec<Point>)| {
        let pair = (a.0.to_string(), b.0.to_string());
        let is_panel = panels.contains(&pair) || panels.contains(&(pair.1.clone(), pair.0.clone()));
        if a.0 == b.0 || is_panel {
            return;
        }
        let (body, part) = if area(a.0) >= area(b.0) { (a, b) } else { (b, a) };
        patches.entry((body.0.into(), part.0.into())).or_default().push([body.1, part.1]);
    };
    for step in steps.iter().filter(|s| is_done(work, s)) {
        match &step.action {
            Action::Stitch { seams } => {
                for seam in seams.iter().filter_map(|id| job.seam(id)) {
                    let line = |l: &Line| Some((line_piece(l).to_string(), job.line(l)?));
                    let mut lines = seam.lines.iter().filter_map(line);
                    let Some(first) = lines.next() else { continue };
                    for other in lines {
                        add((&first.0, first.1.clone()), (&other.0, other.1));
                    }
                }
            }
            Action::SetHardware { fittings } => {
                // Two rivets give the place and the direction of a part.
                let mut pairs: BTreeMap<(&str, &str), [Vec<Point>; 2]> = BTreeMap::new();
                for fitting in job.fittings().filter(|f| fittings.contains(&f.id)) {
                    let place = |name: &String| {
                        let (id, hole) = name.split_once('.')?;
                        let piece = job.piece(id)?;
                        let [x, y] = piece.holes.iter().find(|h| h.id == hole)?.at;
                        Some((piece.id.as_str(), Point { x, y }))
                    };
                    let places: Vec<_> = fitting.holes.iter().filter_map(place).collect();
                    let Some((a, at)) = places.first() else { continue };
                    if let Some((b, to)) = places.iter().find(|p| p.0 != *a) {
                        let pair = pairs.entry((a, b)).or_default();
                        pair[0].push(*at);
                        pair[1].push(*to);
                    }
                }
                for ((a, b), [from, to]) in pairs {
                    add((a, from), (b, to));
                }
            }
            _ => {}
        }
    }
    links.extend(patches.into_iter().map(|((body, part), lines)| Link {
        kind: Kind::Patch,
        body,
        part,
        lines,
    }));
    links
}

/// Takes the groups that are joined to `drawn` out of `groups`, and puts them at their places.
/// Gives the hardware in the folds of these groups.
pub fn join_groups(
    work: &ItemWork,
    job: &Job,
    groups: &mut Vec<Vec<&Piece>>,
    drawn: &mut Vec<PieceDrawing>,
    with_straps: bool,
) -> Vec<Fitted> {
    let mut links = links(work, job);
    if !with_straps {
        let is_strap = |link: &&Link| shoulder_straps(&links, link).is_some();
        let straps: Vec<String> = links.iter().filter(is_strap).map(|l| l.part.clone()).collect();
        links.retain(|link| !straps.contains(&link.part));
    }
    let mut stacks: Vec<Vec<String>> = vec![drawn.iter().map(|d| d.id.clone()).collect()];
    let mut fitted = Vec::new();
    loop {
        let next = links.iter().find_map(|link| {
            let home = |id: &str| stacks.iter().position(|s| s.iter().any(|p| p == id));
            let (body, part) = (home(&link.body), home(&link.part));
            let (from, new) = match (body, part) {
                (Some(home), None) => (home, &link.part),
                (None, Some(home)) if link.kind == Kind::Panel => (home, &link.body),
                _ => return None,
            };
            let group = groups.iter().position(|g| g.iter().any(|p| p.id == *new))?;
            Some((link, from, new, group))
        });
        let Some((link, from, new, group)) = next else { return fitted };
        let group = groups.remove(group);
        let Some(anchor) = group.iter().find(|p| p.id == *new) else { return fitted };
        let mut added = stack(work, job, &group, anchor);
        stacks.push(added.iter().map(|d| d.id.clone()).collect());
        let near: Vec<&PieceDrawing> =
            drawn.iter().filter(|d| stacks[from].contains(&d.id)).collect();
        let find = |id: &str| near.iter().find(|d| d.id == id).copied();
        let to_body = *new == link.body;
        let old = find(if to_body { &link.part } else { &link.body });
        let Some(old) = old else { continue };
        let mut hardware = match (link.kind, to_body) {
            (Kind::Panel, false) => stand_panel(job, link, old, &near, &mut added),
            (Kind::Panel, true) => put_on_panel(link, old, &mut added),
            (Kind::Patch, _) => {
                let straps = shoulder_straps(&links, link);
                put_patch(work, job, link, old, &near, &mut added, straps)
            }
        };
        fitted.append(&mut hardware);
        drawn.append(&mut added);
    }
}

/// The place of a body that must stay flat: where a panel is on it. Its flap can fold.
pub fn place_to_keep(work: &ItemWork, job: &Job, drawn: &[PieceDrawing]) -> Option<Point> {
    let links = links(work, job);
    let mut panels = links.iter().filter(|link| link.kind == Kind::Panel);
    let link = panels.find(|link| drawn.first().is_some_and(|d| d.id == link.body))?;
    let line = &link.lines[0][0];
    line.get(line.len() / 2).copied()
}

/// How a complete item stands, from the active piece that lies with its grain up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// The top of the pattern goes up.
    Up,
    /// The active piece is the base.
    OnBase,
    /// A flat item with a flap lies on its back.
    OnBack,
    /// The active piece is the top of a hat. It stays above the brim.
    OnBrim,
}

/// A complete bag stands on the bench, with its front to the player.
/// `turn_rad`: the front looks to the right by this angle.
pub fn stand_up(
    form: Option<Stands>,
    drawn: &mut [PieceDrawing],
    fitted: &mut [Fitted],
    turn_rad: f32,
) {
    let (Some(first), Some(form)) = (drawn.first(), form) else { return };
    // The top of the pattern goes up. The grain of the back looks away from the player.
    let (x, y) = if form == Stands::OnBase {
        (Vec3::X, Vec3::NEG_Y)
    } else if first.id == "back" {
        (Vec3::NEG_X, Vec3::NEG_Z)
    } else {
        (Vec3::X, Vec3::Z)
    };
    let up = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
    let turn = if form == Stands::OnBrim {
        Isometry3d::from_rotation(Quat::from_rotation_y(turn_rad))
    } else if form == Stands::OnBack {
        Isometry3d::from_rotation(Quat::from_rotation_z(PI))
    } else {
        Isometry3d::from_rotation(Quat::from_rotation_y(turn_rad) * up)
    };
    for drawing in drawn.iter_mut() {
        drawing.place = turn * drawing.place;
    }
    let low = lowest(drawn);
    let up = Isometry3d::from_translation(Vec3::NEG_Y * low * MM_TO_WORLD);
    for drawing in drawn {
        drawing.place = up * drawing.place;
    }
    for part in fitted {
        part.place = up * turn * part.place;
    }
}

/// The clips that hold a panel while the player puts more of them.
pub fn clips(work: &ItemWork, job: &Job, drawn: &[PieceDrawing]) -> Vec<Fitted> {
    let Some(Action::JoinPanel { to, .. }) = work.step().map(|s| &s.action) else {
        return Vec::new();
    };
    let (Some(body), Some(piece)) = (drawn.iter().find(|d| d.id == *to), job.piece(to)) else {
        return Vec::new();
    };
    let mut outline = piece.outline.0.clone();
    outline.extend(outline.first().copied());
    let made = body.view.holds.iter().filter(|h| h.0 == StepKind::JoinPanel);
    let place = |at: Point| {
        let edge = nearest_on_path(at, &outline)?.at;
        let x = Vec3::new(edge.x - at.x, 0.0, at.y - edge.y).normalize_or(Vec3::X);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, Vec3::Y, x.cross(Vec3::Y)));
        let local = Isometry3d::new(flat(edge, body.view.thickness_mm / 2.0), turn);
        Some(Fitted { what: What::Clip, place: world(mm(body.place) * local) })
    };
    // The clips of the steps before are not on the leather now.
    made.filter_map(|hold| place(hold.1)).collect()
}

/// The lowest and the highest surface of a stack at a place of `piece`, in the space of `piece`.
pub fn span_at(piece: &PieceDrawing, near: &[&PieceDrawing], at: Point) -> (f32, f32) {
    let spans = near.iter().filter_map(|other| {
        let to = mm(other.place).inverse() * mm(piece.place);
        let p = to * flat(at, 0.0);
        let inside = polygon_contains(&other.view.outline, Point { x: p.x, y: -p.z });
        let height = |mm: f32| (to.inverse() * Vec3::new(p.x, mm, p.z)).y;
        inside.then(|| (height(0.0), height(other.view.thickness_mm)))
    });
    spans.fold((0.0, piece.view.thickness_mm), |span, (a, b)| {
        (span.0.min(a.min(b)), span.1.max(a.max(b)))
    })
}

/// The bends of the two flanges of a panel. The middle of the panel stays.
fn flanges(job: &Job, panel: &Piece, line_y: f32) -> Vec<f32> {
    let mut places: Vec<f32> = job
        .folds()
        .filter(|f| f.piece == panel.id && (f.angle_deg - 90.0).abs() < 1.0)
        .filter(|f| (f.line[0][1] - f.line[1][1]).abs() < 0.01)
        .map(|f| f.line[0][1])
        .collect();
    if places.is_empty() {
        // The edge turns out to a rim that is two times as wide as the seam is from the edge.
        let (_, high) = bounds(&panel.outline.0);
        let y = high.y - 2.0 * (high.y - line_y.abs());
        places = vec![y, -y];
    }
    places
}

/// Removes the points of a curve that has more points than its picture needs.
fn fewer(path: &[Vec3]) -> Vec<Vec3> {
    const TURN_RAD: f32 = 0.03;
    let [first, .., last] = path else { return path.to_vec() };
    let mut kept = vec![*first];
    for i in 1..path.len() - 1 {
        let before = path[i] - kept[kept.len() - 1];
        if before.angle_between(path[i + 1] - path[i]) > TURN_RAD {
            kept.push(path[i]);
        }
    }
    kept.push(*last);
    kept
}

/// Bends the flanges, then puts the panel along the line of the body.
fn stand_panel(
    job: &Job,
    link: &Link,
    body: &PieceDrawing,
    near: &[&PieceDrawing],
    added: &mut [PieceDrawing],
) -> Vec<Fitted> {
    let [on_body, on_panel] = &link.lines[0];
    let (Some(panel), [from, .., to]) = (job.piece(&link.part), &on_panel[..]) else {
        return Vec::new();
    };
    let thickness_mm = job.thickness_mm(panel);
    for y in flanges(job, panel, from.y) {
        // The space of the fold: x goes to the edge, y goes to the grain, z goes along the line.
        let side = y.signum();
        let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z * side, Vec3::Y, Vec3::X * side));
        let line = Isometry3d::new(Vec3::new(0.0, thickness_mm / 2.0, -y), turn);
        for drawing in added.iter_mut() {
            let to_fold = line.inverse() * mm(drawing.place);
            let bend = Bend::new(to_fold, FRAC_PI_2, FLANGE_RADIUS_MM, thickness_mm, -1.0, None);
            drawing.extra.form.bend(bend);
        }
    }
    let Some(own) = added.iter().find(|d| d.id == link.part) else { return Vec::new() };
    // The seam is on the flesh side of the flange.
    let seam = Vec3::from(own.extra.form.place(flat(*from, 0.0)).0.translation);

    let up = on_bench(body, flat(on_body[0], 0.0)).rotation * Vec3::Y;
    let centre = {
        let sum = on_body.iter().fold(Vec2::ZERO, |sum, p| sum + Vec2::new(p.x, p.y));
        let middle = sum / on_body.len() as f32;
        on_bench(body, flat(Point { x: middle.x, y: middle.y }, 0.0)).translation
    };
    let ends = [on_body[0], on_body[on_body.len() - 1]];
    let open = if ends[0].distance(ends[1]) > 1.0 {
        // The middle of the two ends is inside an open line.
        let at = flat(ends[0].lerp(ends[1], 0.5), 0.0);
        (Vec3::from(centre) + Vec3::from(on_bench(body, at).translation)) / 2.0
    } else {
        centre.into()
    };
    let path_at = |height_mm: f32| -> Vec<Vec3> {
        let place = |p: &Point| on_bench(body, flat(*p, height_mm)).translation.into();
        on_body.iter().map(place).collect()
    };
    // The grain looks away from the inside. This gives the direction of the y of the panel.
    let forward = (to.x - from.x).signum();
    let grain = |ahead: Vec3, e: f32| (up * -e).cross(ahead * forward);
    let score = |e: f32| -> f32 {
        let pairs = path_at(0.0);
        let part = |p: &[Vec3]| grain(p[1] - p[0], e).dot((p[0] + p[1]) / 2.0 - open);
        pairs.windows(2).map(part).sum()
    };
    let e = if score(1.0) > 0.0 { 1.0 } else { -1.0 };
    // `e` is 1.0 when the y of the panel goes up. The middle of the panel is then below its seam at
    // +y, thus below the body.
    let (low, high) = span_at(body, near, on_body[on_body.len() / 2]);
    let is_above = e * seam.z > 0.0;
    let path = fewer(&path_at(if is_above { high } else { low }));
    let mut wrap = Wrap::along(&path, [from.x, to.x], |ahead| grain(ahead, e));
    for stand in &mut wrap.0 {
        stand.at -= stand.turn * Vec3::new(0.0, seam.y, seam.z);
    }
    for drawing in added {
        drawing.extra.form.wrap(mm(drawing.place), wrap.clone());
    }
    Vec::new()
}

/// Puts the other body on the free flange of a panel that stands.
fn put_on_panel(link: &Link, panel: &PieceDrawing, added: &mut [PieceDrawing]) -> Vec<Fitted> {
    let [on_body, on_panel] = &link.lines[0];
    let Some(body) = added.iter().find(|d| d.id == link.body) else { return Vec::new() };
    // Three places: the two ends and the place that is farthest from the line between them.
    let length = path_length(on_body);
    let part = |i: usize| i as f32 / 40.0;
    let start = on_body[0];
    let chord = {
        let end = on_body[on_body.len() - 1];
        Vec2::new(end.x - start.x, end.y - start.y).normalize_or(Vec2::X)
    };
    let away = |i: &usize| {
        let p = point_along(on_body, part(*i) * length);
        chord.perp_dot(Vec2::new(p.x - start.x, p.y - start.y)).abs()
    };
    let middle = (0..=40).max_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(20);
    let straight = away(&middle) < 2.0;
    let near: Vec<&PieceDrawing> = added.iter().collect();
    // The seam holds the lowest layer of the body. Its grain is outside.
    let (low, _) = span_at(body, &near, point_along(on_body, length / 2.0));
    let panel_length = path_length(on_panel);
    let ends = |i: usize| {
        let p = flat(point_along(on_body, part(i) * length), low);
        let q = on_bench(panel, flat(point_along(on_panel, part(i) * panel_length), 0.0));
        (p, q)
    };
    let [(a, a_to), (b, b_to), (c, c_to)] = [ends(0), ends(40), ends(middle)];
    let frame = |a: Vec3, b: Vec3, c: Vec3| {
        let x = (b - a).normalize_or(Vec3::X);
        let y = x.cross(c - a).normalize_or(Vec3::Y);
        Isometry3d::new(a, Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
    };
    let at = |place: &Isometry3d| Vec3::from(place.translation);
    let (c, c_to) = if straight {
        // The flesh of the flange touches the flesh of the body.
        let side = a_to.rotation * Vec3::Y;
        let x = (b - a).normalize_or(Vec3::X);
        let x_to = (at(&b_to) - at(&a_to)).normalize_or(Vec3::X);
        (a + Vec3::Y.cross(x), at(&a_to) + (-side).cross(x_to))
    } else {
        (c, at(&c_to))
    };
    let to = frame(at(&a_to), at(&b_to), c_to) * frame(a, b, c).inverse();
    for drawing in added {
        drawing.place = world(to * mm(drawing.place));
    }
    Vec::new()
}

/// A place of one flat piece on another: the turn, if it lies with its grain down, and the move.
#[derive(Clone, Copy, Debug)]
struct Fit {
    turn_rad: f32,
    flipped: bool,
    from: Vec2,
    to: Vec2,
}

impl Fit {
    /// The best place for these pairs. It moves `part` to `body`.
    fn new(body: &[Point], part: &[Point]) -> Self {
        let v = |p: &Point| Vec2::new(p.x, p.y);
        let mean = |list: &[Point]| {
            list.iter().map(v).fold(Vec2::ZERO, |a, b| a + b) / list.len().max(1) as f32
        };
        let (to, from) = (mean(body), mean(part));
        let best = |flip: f32| {
            let sum = body.iter().zip(part).fold(Vec2::ZERO, |sum, (b, p)| {
                let (b, p) = (v(b) - to, (v(p) - from) * Vec2::new(flip, 1.0));
                sum + Vec2::new(p.dot(b), p.perp_dot(b))
            });
            (sum.length(), sum.y.atan2(sum.x))
        };
        let ((same, turn), (other, turned)) = (best(1.0), best(-1.0));
        // A straight line fits in the two ways. Then the grain stays up.
        if other > same * 1.02 + 0.1 {
            Self { turn_rad: turned, flipped: true, from, to }
        } else {
            Self { turn_rad: turn, flipped: false, from, to }
        }
    }

    /// From the part to the body. `span`: the lowest and the highest surface of the body here.
    fn place(&self, span: (f32, f32)) -> Isometry3d {
        let turn = Quat::from_rotation_y(self.turn_rad);
        let (turn, height) =
            if self.flipped { (turn * Quat::from_rotation_z(PI), span.0) } else { (turn, span.1) };
        let to = Isometry3d::new(Vec3::new(self.to.x, height, -self.to.y), turn);
        to * Isometry3d::from_translation(Vec3::new(-self.from.x, 0.0, self.from.y))
    }
}

/// The same number of places on two lines.
fn equal_places([body, part]: &[Vec<Point>; 2]) -> [Vec<Point>; 2] {
    if body.len() == 2 && part.len() == 2 {
        return [body.clone(), part.clone()];
    }
    let places = |line: &[Point]| {
        let length = path_length(line);
        (0..12).map(|i| point_along(line, length * i as f32 / 11.0)).collect()
    };
    [places(body), places(part)]
}

/// Puts a tab, a loop or a handle on the body.
fn put_patch(
    work: &ItemWork,
    job: &Job,
    link: &Link,
    body: &PieceDrawing,
    near: &[&PieceDrawing],
    added: &mut [PieceDrawing],
    straps: Option<[&Link; 2]>,
) -> Vec<Fitted> {
    let lines: Vec<_> = link.lines.iter().map(equal_places).collect();
    let fits: Vec<Fit> = lines.iter().map(|[body, part]| Fit::new(body, part)).collect();
    let point = |v: Vec2| Point { x: v.x, y: v.y };
    // On the bench, for each fit: the place of the space of the part.
    let place = |fit: &Fit| {
        let at = point(fit.to);
        let to = fit.place(span_at(body, near, at));
        let still = Vec3::new(fit.to.x, 0.0, -fit.to.y);
        on_bench(body, still) * Isometry3d::from_translation(-still) * to
    };
    let first = &fits[0];
    let far = fits
        .iter()
        .max_by(|a, b| a.from.distance(first.from).total_cmp(&b.from.distance(first.from)));
    // Lines of one seam box are near to each other. A handle has two boxes.
    let far = far.filter(|f| f.from.distance(first.from) > 25.0);
    let to = place(first);
    let fitted = fold_group(work, job, added, Some(point(first.from)));
    let to_world = world(to);
    let mut along = Isometry3d::IDENTITY;
    let wrap = if let Some(far) = far {
        // The loop goes along the x of the strip. A strip can also be along its y.
        let line = far.from - first.from;
        let turned = line.y.abs() > line.x.abs();
        let turn = if turned { Quat::from_rotation_y(-FRAC_PI_2) } else { Quat::IDENTITY };
        along = Isometry3d::from_rotation(turn);
        let from = |fit: &Fit| if turned { -fit.from.perp() } else { fit.from };
        let ends = if from(far).x > from(first).x { [first, far] } else { [far, first] };
        Some(loop_between(ends.map(|fit| (from(fit), place(fit) * along.inverse()))))
    } else {
        straps.map(|[upper, lower]| {
            let fits = [upper, lower].map(|link| {
                let [body, part] = equal_places(&link.lines[0]);
                Fit::new(&body, &part)
            });
            let long = free_length(job, upper, &fits[0]);
            shoulder_loop(fits.map(|fit| (fit.from, place(&fit))), long, link.part == upper.part)
        })
    };
    if let Some(wrap) = wrap {
        for drawing in added.iter_mut() {
            // The loop is in the space of the turned strip.
            let own = along * mm(drawing.place);
            drawing.extra.form.wrap(own, wrap.clone());
            drawing.place = world(own);
        }
        let moved = |f: Fitted| {
            let own = along * mm(f.place);
            let place = wrap.place(own.translation.into()).0;
            let place = Isometry3d::new(place.translation, place.rotation * own.rotation);
            Fitted { place: world(place), ..f }
        };
        return fitted.into_iter().map(moved).collect();
    }
    for drawing in added.iter_mut() {
        drawing.place = to_world * drawing.place;
    }
    fitted.into_iter().map(|f| Fitted { place: to_world * f.place, ..f }).collect()
}

/// The upper and the lower strap of a backpack, on one side. A buckle joins them to one loop.
fn shoulder_straps<'a>(links: &'a [Link], link: &Link) -> Option<[&'a Link; 2]> {
    let side = link.part.strip_prefix("upper_").or(link.part.strip_prefix("lower_"))?;
    let find = |name: &str| {
        let id = format!("{name}_{side}");
        links.iter().find(|l| l.kind == Kind::Patch && l.part == id && l.body == link.body)
    };
    Some([find("upper")?, find("lower")?])
}

/// The length of a strap from its seam to its free end, or to the fold for its buckle.
fn free_length(job: &Job, link: &Link, fit: &Fit) -> f32 {
    let Some(piece) = job.piece(&link.part) else { return 0.0 };
    let folds = job.folds().filter(|f| f.piece == piece.id).map(|f| f.line[0][0]);
    let (_, high) = bounds(&piece.outline.0);
    folds.fold(high.x, f32::min) - fit.from.x
}

/// The loop of a shoulder strap. It starts at the top of the back, goes away from it, and comes
/// back to the base. The lower strap has the same loop, from its other end.
fn shoulder_loop(ends: [(Vec2, Isometry3d); 2], long: f32, is_upper: bool) -> Wrap {
    const STEPS: usize = 48;
    /// The lower strap goes this far into the buckle of the upper strap at least.
    const JOINED_MM: f32 = 45.0;
    /// How far the strap goes in the direction of its seam.
    const STRAIGHT_MM: f32 = 90.0;
    let start = |i: usize| {
        let (at, place) = &ends[i];
        ((*place * Vec3::new(at.x, 0.0, -at.y)), place.rotation)
    };
    let ((a, turn_a), (b, turn_b)) = (start(0), start(1));
    let grain = (turn_a * Vec3::Y + turn_b * Vec3::Y).normalize_or(Vec3::Y);
    let length = (long + JOINED_MM).max(a.distance(b) * 1.15);
    let points = |size: f32| -> Vec<Vec3> {
        let point = |i: usize| {
            let s = i as f32 / STEPS as f32;
            let (s2, s3) = (s * s, s * s * s);
            a * (2.0 * s3 - 3.0 * s2 + 1.0)
                + turn_a * Vec3::X * STRAIGHT_MM * (s3 - 2.0 * s2 + s)
                + b * (3.0 * s2 - 2.0 * s3)
                - turn_b * Vec3::X * STRAIGHT_MM * (s3 - s2)
                + grain * size * (PI * s).sin().max(0.0).powf(1.4)
        };
        (0..=STEPS).map(point).collect()
    };
    let points = points(size_for(length, points));
    let total = path_mm(&points);
    let mut along = 0.0;
    let mut stands = Vec::new();
    for i in 0..=STEPS {
        if i > 0 {
            along += points[i].distance(points[i - 1]);
        }
        let ahead = points[(i + 1).min(STEPS)] - points[i.saturating_sub(1)];
        let ahead = ahead.normalize_or(Vec3::X);
        // The grain looks away from the bag.
        let free = (PI * i as f32 / STEPS as f32).sin().max(0.0);
        let out = grain.lerp((points[i] - (a + b) / 2.0).normalize_or(grain), free);
        let up = out.reject_from(ahead).normalize_or(grain);
        let (x, x_mm, up_mm) = if is_upper {
            (ahead, ends[0].0.x + along, 0.0)
        } else {
            // The lower strap is on the inside of the loop.
            (-ahead, ends[1].0.x + total - along, -2.5 * free)
        };
        let turn = Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)));
        stands.push(Stand { x: x_mm, at: points[i] + up * up_mm, turn });
    }
    stands.sort_by(|a, b| a.x.total_cmp(&b.x));
    // The wrap needs the line y = 0 of the strip.
    let y = ends[usize::from(!is_upper)].0.y;
    for stand in &mut stands {
        stand.at += stand.turn * Vec3::Z * y;
    }
    Wrap(stands)
}

pub fn path_mm(points: &[Vec3]) -> f32 {
    points.windows(2).map(|p| p[0].distance(p[1])).sum()
}

/// The size of a loop that gives its path this length. A larger loop is longer.
fn size_for(length: f32, path: impl Fn(f32) -> Vec<Vec3>) -> f32 {
    let (mut low, mut high) = (0.0, 4.0 * length);
    for _ in 0..30 {
        let middle = (low + high) / 2.0;
        if path_mm(&path(middle)) < length { low = middle } else { high = middle }
    }
    low
}

/// The places where the long straps start, on the bench. +x goes along the strap, away from the
/// bag, and +y is its grain.
pub fn strap_ends(work: &ItemWork, job: &Job, drawn: &[PieceDrawing]) -> Vec<Isometry3d> {
    let links = links(work, job);
    let end = |link: &Link| {
        let body = drawn.iter().find(|d| d.id == link.body)?;
        let [on_body, on_part] = equal_places(&link.lines[0]);
        let fit = Fit::new(&on_body, &on_part);
        let still = Vec3::new(fit.to.x, body.view.thickness_mm, -fit.to.y);
        let turn = Quat::from_rotation_y(fit.turn_rad);
        Some(world(on_bench(body, still) * Isometry3d::from_rotation(turn)))
    };
    let is_strap = |link: &&Link| shoulder_straps(&links, link).is_some();
    links.iter().filter(is_strap).filter_map(end).collect()
}

/// The loop of a handle: its two ends are fixed, its length does not change. The ends come in the
/// order of x on the strip.
fn loop_between(ends: [(Vec2, Isometry3d); 2]) -> Wrap {
    /// The strip is flat near its seams.
    const FLAT_MM: f32 = 10.0;
    const STEPS: usize = 40;
    let length = (ends[1].0.x - ends[0].0.x - 2.0 * FLAT_MM).max(1.0);
    let start = |i: usize, x: f32| {
        let (at, place) = &ends[i];
        let p = Vec3::new(at.x + x, 0.0, -at.y);
        ((*place * p), place.rotation)
    };
    let ((a, turn_a), (b, turn_b)) = (start(0, FLAT_MM), start(1, -FLAT_MM));
    let (ahead_a, ahead_b) = (turn_a * Vec3::X, turn_b * Vec3::X);
    let up = (turn_a * Vec3::Y + turn_b * Vec3::Y).normalize_or(Vec3::Y);
    // The ends of a bag handle go up and come down. The ends of a flat handle go the same way.
    let returns = ahead_a.dot(ahead_b) < 0.0;
    let point = |size: f32, s: f32| {
        let (s2, s3) = (s * s, s * s * s);
        let pull = if returns { size } else { length };
        let curve = a * (2.0 * s3 - 3.0 * s2 + 1.0)
            + ahead_a * pull * (s3 - 2.0 * s2 + s)
            + b * (3.0 * s2 - 2.0 * s3)
            + ahead_b * pull * (s3 - s2);
        let high = if returns { 0.0 } else { size * (PI * s).sin().powi(2) };
        curve + up * high
    };
    let points = |size: f32| -> Vec<Vec3> {
        (0..=STEPS).map(|i| point(size, i as f32 / STEPS as f32)).collect()
    };
    let points = points(size_for(length, points));
    let total = path_mm(&points);
    let middle = (a + b) / 2.0;
    let mut stands = vec![Stand { x: ends[0].0.x, at: start(0, 0.0).0, turn: turn_a }];
    let mut along = 0.0;
    for i in 0..=STEPS {
        if i > 0 {
            along += points[i].distance(points[i - 1]);
        }
        let s = i as f32 / STEPS as f32;
        let ahead = points[(i + 1).min(STEPS)] - points[i.saturating_sub(1)];
        let x = match i {
            0 => ahead_a,
            STEPS => ahead_b,
            _ => ahead.normalize_or(ahead_a),
        };
        // At the top of a bag handle, the grain looks away from the hand.
        let out = (points[i] - middle).normalize_or(up);
        let side = if returns { (PI * s).sin().powi(2) } else { 0.0 };
        let grain = (up * (1.0 - side) + out * side).reject_from(x).normalize_or(up);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, grain, x.cross(grain)));
        let x_mm = ends[0].0.x + FLAT_MM + length * along / total.max(1e-3);
        stands.push(Stand { x: x_mm, at: points[i], turn });
    }
    stands.push(Stand { x: ends[1].0.x, at: start(1, 0.0).0, turn: turn_b });
    // The wrap needs the line y = 0 of the strip.
    let y = ends[0].0.y;
    for stand in &mut stands {
        stand.at += stand.turn * Vec3::Z * y;
    }
    Wrap(stands)
}
