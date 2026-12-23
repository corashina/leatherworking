//! Puts the pieces of the item on the bench: the active piece at the centre, the pieces that are
//! glued to it above and below it, all other pieces in columns at its sides.

use bevy::prelude::*;
use craft::{EdgeState, ItemWork, PieceView, Target, is_foil, surface_reach_mm};
use leather_core::ecs::{MM_TO_WORLD, to_world};
use leather_core::{Point, distance_to_path, polygon_contains};
use leather_data::{
    Action, Edge, Job, Material, Piece, Place, Step, StepKind, WornAt, catalog, shape::bounds,
};

use crate::assembly::{
    Stands, clips, join_groups, line_piece, place_to_keep, same_size, stand_up, strap_ends,
};
use crate::boot::{close_boots, lace_boots};
use crate::closed::{box_sides, braid, braided, handles, is_box, round_cover};
use crate::dress::{dress, side_rings};
use crate::fold::{fold_group, is_flap, mm, on_leather};
use crate::garment::{button_up, close_garment};
use crate::glove::close_gloves;
use crate::hardware::{Fitted, What, hangs_in_fold};
use crate::kept::{formed_edge, front_of, views};
use crate::look::LeatherLook;
use crate::marks::Extra;
use crate::notes::{Note, notes};
use crate::piece_mesh::Turned;
use crate::ring::ring_radius_mm;
use crate::shaped::{close, edge_laces, plait};
use crate::targets::{TargetMark, target_marks};
use crate::tint::Tint;
use crate::waste::waste;
use crate::zip::zips;

/// Uncut leather around the pattern.
pub(crate) const BLANK_MM: f32 = 8.0;
/// The space between two pieces on the bench.
const GAP_MM: f32 = 14.0;
/// The height of a rivet cap.
const CAP_MM: f32 = 1.3;
/// A finished bag looks a little to the warm lamp.
const LAMP_RAD: f32 = 0.45;
/// A column of pieces is not longer than this, if possible.
const COLUMN_MM: f32 = 230.0;

/// One piece on the bench. `view.outline` is the shape to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct PieceDrawing {
    pub id: String,
    pub view: PieceView,
    pub extra: Extra,
    pub look: LeatherLook,
    /// From the space of the piece (`to_world`) to the bench.
    pub place: Isometry3d,
}

/// Everything that lies on the bench. It is calculated from `craft::ecs::Bench`.
/// An example without a `Bench` can write it directly.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Drawings {
    pub pieces: Vec<PieceDrawing>,
    pub targets: Vec<TargetMark>,
    /// After an exercise: what was good and what to change.
    pub notes: Vec<Note>,
    /// The rings, buckles, rivets and all other parts that the player does not make.
    pub fitted: Vec<Fitted>,
    /// The top of the bench is here: 0 or less.
    pub table_mm: f32,
    /// The metal of `fitted`. Each piece has its own tint.
    pub tint: Tint,
}

impl Drawings {
    /// The lowest and the highest corner of all pieces and fittings, in cm. `None` without pieces.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let points = self.pieces.iter().flat_map(surface).map(|p| p * MM_TO_WORLD);
        let parts = self.fitted.iter().flat_map(|part| match &part.what {
            What::Zip(zip) => zip.tapes.iter().flatten().map(|at| at.teeth * MM_TO_WORLD).collect(),
            What::Clip | What::Lace(_) | What::LeatherLace(_) => Vec::new(),
            // The nails are in the heel.
            What::Hardware(id) if id == "heel_nails" => Vec::new(),
            What::Hardware(id) => {
                let [x, z, y] = catalog().hardware(id).map_or([0.0; 3], |h| h.size_mm);
                let size = Vec3::new(x, y, z) * MM_TO_WORLD;
                // A part in a fold starts at its bar. The other parts have their centre at 0,0,0.
                let (low, high) = if ring_radius_mm(id).is_some() || !hangs_in_fold(id) {
                    (Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5))
                } else {
                    (Vec3::new(0.0, -0.5, -0.5), Vec3::new(1.0, 0.5, 0.5))
                };
                [low, high].map(|p| part.place * (p * size)).into()
            }
        });
        points.chain(parts).map(|p| (p, p)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Moves all pieces and parts. The places are in cm.
    pub fn move_by(&mut self, to: Isometry3d) {
        self.pieces.iter_mut().for_each(|piece| piece.place = to * piece.place);
        for part in &mut self.fitted {
            if let What::Zip(zip) = &mut part.what {
                let place = mm(to);
                for at in zip.tapes.iter_mut().flatten() {
                    *at = at.moved(place);
                }
            } else {
                part.place = to * part.place;
            }
        }
    }

    /// The height of the leather at a place on the active piece.
    pub fn top_mm(&self, at: Point) -> f32 {
        let tops = self.pieces.iter().filter_map(|piece| {
            let p = piece.place.inverse().transform_point(to_world(at, 0.0)) / MM_TO_WORLD;
            let inside = polygon_contains(&piece.view.outline, Point { x: p.x, y: -p.z });
            inside.then(|| extent(piece).1)
        });
        let top = tops.fold(f32::NEG_INFINITY, f32::max);
        if top.is_finite() { top } else { self.pieces.first().map_or(0.0, |p| p.view.thickness_mm) }
    }
}

/// The lowest and the highest place of a piece, in mm above the bottom of the active piece. Without
/// its bend.
pub(crate) fn extent(piece: &PieceDrawing) -> (f32, f32) {
    let height = |mm: f32| {
        let at = piece.place * to_world(Point { x: 0.0, y: 0.0 }, mm);
        at.y / MM_TO_WORLD
    };
    let (a, b) = (height(0.0), height(piece.view.thickness_mm));
    (a.min(b), a.max(b))
}

/// Places on the top and the bottom of a piece, near its edge. In mm on the bench. A piece with a
/// `Shaped` form also gives places away from its edge.
pub(crate) fn surface(piece: &PieceDrawing) -> Vec<Vec3> {
    let on_bench = |at: &Vec3| piece.place * (*at * MM_TO_WORLD) / MM_TO_WORLD;
    formed_edge(piece).iter().map(on_bench).collect()
}

/// The same places in the space of the piece. `kept::formed_edge` keeps the result.
pub(crate) fn find_formed_edge(piece: &PieceDrawing) -> Vec<Vec3> {
    let outline = &piece.view.outline;
    let form = &piece.extra.form;
    let mut result = Vec::new();
    // The centre of a piece is 0,0. A smaller outline has places on the inner part.
    let sizes = if form.is_shaped() { 1..=8 } else { 8..=8 };
    for size in sizes.map(|size| size as f32 / 8.0) {
        for i in 0..outline.len() {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let count = if !form.is_flat() { a.distance(b).ceil().max(1.0) } else { 1.0 };
            for k in 0..count as usize {
                let p = a.lerp(b, k as f32 / count);
                for mm in [0.0, piece.view.thickness_mm] {
                    let at = Vec3::new(p.x * size, mm, -p.y * size);
                    result.push(Vec3::from(form.place(at).0.translation));
                }
            }
        }
    }
    result
}

/// The lowest place of a group on the bench, in mm.
pub(crate) fn lowest(group: &[PieceDrawing]) -> f32 {
    group.iter().flat_map(surface).map(|p| p.y).fold(f32::INFINITY, f32::min)
}

/// Pieces that hold together, and the hardware on them.
pub(crate) type Together = (Vec<PieceDrawing>, Vec<Fitted>);

/// The pieces that are joined to the active piece, and all other groups.
struct Build<'a> {
    active: &'a Piece,
    /// The flat stack with the active piece, before the folds.
    stack: Vec<PieceDrawing>,
    joined: Together,
    others: Vec<Vec<&'a Piece>>,
}

impl<'a> Build<'a> {
    /// `with_straps`: also the shoulder straps of a backpack.
    fn new(work: &ItemWork, job: &Job<'a>, with_straps: bool) -> Option<Self> {
        let active = work.active_piece().and_then(|id| job.piece(id));
        let active = active.or(job.pieces().next())?;
        let mut others = groups(work, job);
        let first = others.iter().position(|g| g.iter().any(|p| p.id == active.id)).unwrap_or(0);
        let centre = others.remove(first);
        let mut drawn = stack(work, job, &centre, active);
        drawn.sort_by_key(|d| d.id != active.id);
        let stack = drawn.clone();
        let keep = place_to_keep(work, job, &drawn);
        box_sides(work, job, &mut drawn);
        plait(work, job, &mut drawn);
        let mut fitted = fold_group(work, job, &mut drawn, keep);
        if work.step().is_none() {
            round_cover(job, &mut drawn);
            close_garment(job, &mut drawn);
            close_gloves(work, job, &mut others, &mut drawn);
            close_boots(job, &mut others, &mut drawn);
            close(work, job, &mut drawn, &mut fitted);
        }
        fitted.extend(join_groups(work, job, &mut others, &mut drawn, with_straps));
        fitted.extend(on_leather(work, job, &drawn));
        fitted.extend(edge_laces(job, &mut drawn));
        if work.step().is_none() {
            button_up(job, &mut fitted);
            lace_boots(job, &mut fitted);
        }
        braid(work, job, &mut drawn, &mut fitted);
        Some(Self { active, stack, joined: (drawn, fitted), others })
    }

    /// A group that is not joined to the active piece.
    fn other(work: &ItemWork, job: &Job, group: &[&Piece]) -> Together {
        // The piece nearest to the base piece has its grain side up.
        let anchor = group.iter().min_by_key(|p| p.place.map_or(0, |p| p.layer.unsigned_abs()));
        let mut drawn = stack(work, job, group, anchor.unwrap_or(&group[0]));
        let mut fitted = fold_group(work, job, &mut drawn, None);
        fitted.extend(on_leather(work, job, &drawn));
        fitted.extend(zips(job, &drawn));
        braid(work, job, &mut drawn, &mut fitted);
        (drawn, fitted)
    }
}

/// A complete item without the bench. All places are in the space of the item: its lowest place is
/// at 0. A bag stands, and its front looks to +z.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finished {
    /// The closed item. A bag has its handles, but not its long straps.
    pub item: Drawings,
    /// The parts that are not joined to the item: the long straps. Each one lies flat.
    pub loose: Vec<Drawings>,
    /// Where the long straps start: the rings at the sides of a bag, or the four seams on the back
    /// of a backpack. +x goes along the strap, away from the bag, and +y is its front.
    pub strap_ends: Vec<Isometry3d>,
    /// The top of each handle. +x goes along the hand, and +y is up.
    pub handles: Vec<Isometry3d>,
}

/// The finished item. Use it when the work is complete.
pub fn finished(work: &ItemWork) -> Finished {
    let job = work.job();
    let Some(Build { joined: (mut drawn, mut fitted), others, .. }) = Build::new(work, &job, false)
    else {
        return Finished::default();
    };
    let form = stand_form(work, &job, true);
    // The back of a pouch without a belt loop is the base piece. It must not look to the front.
    let on_belt = job.item.worn_at == WornAt::OnBelt && job.piece("belt_loop").is_none();
    let turn_rad = if on_belt { std::f32::consts::PI } else { 0.0 };
    stand_up(form, &mut drawn, &mut fitted, turn_rad);
    let mut handles = handles(&job, &drawn);
    let mut strap_ends = strap_ends(work, &job, &drawn);
    if strap_ends.is_empty() && !others.is_empty() {
        strap_ends = side_rings(&fitted);
    }
    let mut others: Vec<_> = others.iter().map(|g| Build::other(work, &job, g)).collect();
    let mut joined = (drawn, fitted);
    dress(&job, &mut joined, &mut others, &[]);
    let (drawn, mut fitted) = joined;
    fitted.extend(zips(&job, &drawn));
    let tint = Tint::of(work);
    let mut item = Drawings { pieces: drawn, fitted, tint, ..default() };
    if let Some((low, _)) = item.bounds() {
        let up = Isometry3d::from_translation(Vec3::NEG_Y * low.y);
        item.move_by(up);
        strap_ends.iter_mut().chain(&mut handles).for_each(|end| *end = up * *end);
    }
    let loose =
        others.into_iter().map(|(pieces, fitted)| Drawings { pieces, fitted, tint, ..default() });
    Finished { item, loose: loose.collect(), strap_ends, handles }
}

/// Calculates the picture of the item. The active piece is the first piece.
pub fn arrange(work: &ItemWork) -> Drawings {
    let job = work.job();
    if let (Some(_), Target::Layout { .. }) = (work.step(), work.target()) {
        return sheet(work, &job);
    }
    let Some(build) = Build::new(work, &job, true) else { return Drawings::default() };
    let Build { active, stack, joined: (mut drawn, mut fitted), others } = build;
    let mut others: Vec<_> = others.iter().map(|g| Build::other(work, &job, g)).collect();
    if work.step().is_none() {
        let form = stand_form(work, &job, false);
        stand_up(form, &mut drawn, &mut fitted, 0.0);
        let rings = side_rings(&fitted);
        let mut joined = (drawn, fitted);
        dress(&job, &mut joined, &mut others, &rings);
        (drawn, fitted) = joined;
        if form.is_some_and(|form| form != Stands::OnBack) {
            let turn = Isometry3d::from_rotation(Quat::from_rotation_y(LAMP_RAD));
            drawn.iter_mut().for_each(|d| d.place = turn * d.place);
            fitted.iter_mut().for_each(|f| f.place = turn * f.place);
        }
    }
    fitted.extend(zips(&job, &drawn));
    fitted.extend(clips(work, &job, &drawn));
    // Some rivets have a cap below the leather.
    let caps = fitted.iter().map(|part| {
        if let What::Zip(zip) = &part.what {
            let low = zip.tapes.iter().flatten().map(|at| at.teeth.y - 1.6);
            return low.fold(0.0, f32::min);
        }
        let down = (part.place.rotation * Vec3::Y).y < -0.5;
        part.place.translation.y / MM_TO_WORLD - if down { CAP_MM } else { 0.0 }
    });
    let space = Space::of(&drawn);
    let table_mm = caps.fold(space.bottom.min(0.0), f32::min);
    let on_centre = Drawings { pieces: stack, ..default() };
    let targets = target_marks(work, active, &on_centre);
    let count = drawn.len();
    add_waste(work, &job, &mut drawn);
    let Space { low, high, .. } = space.with(Space::of(&drawn[count..]));
    let notes = notes(work, &drawn);
    let tint = Tint::of(work);
    let mut result = Drawings { pieces: drawn, targets, notes, fitted, table_mm, tint };
    let sides = others.into_iter().map(|(mut drawn, fitted)| {
        add_waste(work, &job, &mut drawn);
        (drawn, fitted)
    });
    put_aside(&mut result, sides.collect(), low.x, high.x);
    result
}

/// Puts each group in a column at the right or at the left.
fn put_aside(result: &mut Drawings, groups: Vec<Together>, mut left: f32, mut right: f32) {
    let mut columns: Vec<(f32, Vec<_>)> = Vec::new();
    for group in groups {
        let space = Space::of(&group.0);
        let length = space.high.y - space.low.y + GAP_MM;
        match columns.last_mut().filter(|c| c.0 + length <= COLUMN_MM) {
            Some(column) => {
                column.0 += length;
                column.1.push((group, space));
            }
            None => columns.push((length, vec![(group, space)])),
        }
    }
    for (i, (length, column)) in columns.into_iter().enumerate() {
        let width = column.iter().map(|(_, space)| space.high.x - space.low.x).fold(0.0, f32::max);
        let x = if i % 2 == 0 {
            right += GAP_MM + width;
            right - width / 2.0
        } else {
            left -= GAP_MM + width;
            left + width / 2.0
        };
        let mut y = (length - GAP_MM) / 2.0;
        for (group, Space { low, high, bottom }) in column {
            let to = Point { x: x - (low.x + high.x) / 2.0, y: y - high.y };
            y -= high.y - low.y + GAP_MM;
            let move_to = to_world(to, result.table_mm - bottom);
            let move_to = Isometry3d::from_translation(move_to);
            let (pieces, fitted) = group;
            result
                .pieces
                .extend(pieces.into_iter().map(|d| PieceDrawing { place: move_to * d.place, ..d }));
            result
                .fitted
                .extend(fitted.into_iter().map(|f| Fitted { place: move_to * f.place, ..f }));
        }
    }
}

/// The space that a group needs on the bench, in mm.
#[derive(Clone, Copy)]
struct Space {
    /// y goes away from the player.
    low: Vec2,
    high: Vec2,
    bottom: f32,
}

impl Space {
    fn of(group: &[PieceDrawing]) -> Self {
        let none = Self { low: Vec2::INFINITY, high: Vec2::NEG_INFINITY, bottom: f32::INFINITY };
        group.iter().flat_map(surface).fold(none, |space, at| {
            let flat = Vec2::new(at.x, -at.z);
            Self {
                low: space.low.min(flat),
                high: space.high.max(flat),
                bottom: space.bottom.min(at.y),
            }
        })
    }

    fn with(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

/// Puts the waste next to each piece that the player cut free in this step.
fn add_waste(work: &ItemWork, job: &Job, drawn: &mut Vec<PieceDrawing>) {
    let Some(Action::Cut { pieces }) = work.step().map(|s| &s.action) else { return };
    let mut parts = Vec::new();
    for drawing in drawn.iter().filter(|d| pieces.contains(&d.id) && d.view.cut_free) {
        let windows = job.piece(&drawing.id).map_or(0, |p| p.cutouts.len());
        parts.extend(waste(
            drawing,
            &drawing.extra.openings[..windows.min(drawing.extra.openings.len())],
        ));
    }
    drawn.extend(parts);
}

/// True after the player completed the step.
pub(crate) fn is_done(work: &ItemWork, step: &Step) -> bool {
    work.is_complete(&step.id)
}

/// Calculates `front_of`. It goes through all steps, so its result is kept.
pub(crate) fn find_front<'a>(job: &Job<'a>, piece: &Piece) -> Option<(&'a Piece, i8)> {
    if piece.place.is_some() {
        return None;
    }
    let mut layer = 0;
    for step in job.steps() {
        let (front, back): (Option<&str>, &str) = match &step.action {
            Action::AddLining { piece, lining, .. } => (Some(piece), lining),
            Action::Glue { join, .. } => (join.first().map(String::as_str), join.last()?),
            _ => continue,
        };
        let Some(front) = front.and_then(|id| job.piece(id)) else { continue };
        let Some(other) = job.piece(back) else { continue };
        if front.id != other.id && same_size(front, other) {
            layer -= i8::from(other.id == piece.id || front.id != piece.id);
            if other.id == piece.id {
                return Some((front, layer));
            }
        } else if other.id == piece.id && front.place.is_none() && twin(job, piece).is_some() {
            return Some((front, -1));
        }
    }
    None
}

/// The place of the same part on the front, for a part of the back that has no place in the data.
fn twin(job: &Job, piece: &Piece) -> Option<Place> {
    let name = piece.id.replace("back", "front");
    job.piece(&name).filter(|front| front.id != piece.id)?.place
}

/// The pieces that glue, rivets or a seam between two edges join now. All other pieces are alone.
fn groups<'a>(work: &ItemWork, job: &Job<'a>) -> Vec<Vec<&'a Piece>> {
    let mut groups: Vec<Vec<&Piece>> = job.pieces().map(|p| vec![p]).collect();
    for step in job.steps() {
        let found: Vec<String>;
        let join = match &step.action {
            Action::Glue { join, .. } => join,
            Action::AddLining { piece, lining, .. } => {
                found = vec![piece.clone(), lining.clone()];
                &found
            }
            Action::SetHardware { fittings } => {
                let named = job.fittings().filter(|f| fittings.contains(&f.id));
                let holes = named.flat_map(|f| &f.holes).filter_map(|h| h.split_once('.'));
                found = holes.map(|(piece, _)| piece.to_string()).collect();
                &found
            }
            Action::Stitch { seams } => {
                let named = seams.iter().filter_map(|id| job.seam(id));
                let lines = named.filter(|s| s.lines.len() > 1).flat_map(|s| &s.lines);
                found = lines.map(|l| line_piece(l).to_string()).collect();
                &found
            }
            _ => continue,
        };
        // The lining lies on the piece while the player presses it.
        let is_current = work.step().is_some_and(|s| s.id == step.id);
        let pressed = matches!(step.action, Action::AddLining { .. })
            && is_current
            && work.part().is_some_and(|p| p.index > 0);
        if !pressed && !is_done(work, step) {
            continue;
        }
        let has_place = |p: &Piece| {
            let front = |other: &Piece| front_of(job, other).map(|f| f.0.id.as_str());
            let behind = front(p).is_some_and(|front| join.iter().any(|id| id == front));
            let others = join.iter().filter_map(|id| job.piece(id));
            let mut on = others.clone().filter_map(|other| other.on.as_ref());
            p.place.is_some()
                || behind
                || on.any(|id| *id == p.id)
                || others.map(front).any(|f| f == Some(&p.id))
        };
        let (mut joined, rest): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|g| g.iter().any(|p| join.contains(&p.id) && has_place(p)));
        groups = rest;
        if !joined.is_empty() {
            let one = joined.drain(..).flatten().collect();
            groups.insert(0, one);
        }
    }
    let strands = braided(work, job);
    if !strands.is_empty() {
        let (joined, rest): (Vec<_>, Vec<_>) =
            groups.into_iter().partition(|g| g.iter().any(|p| strands.contains(&p.id)));
        groups = rest;
        groups.insert(0, joined.concat());
    }
    groups
}

/// How the complete item stands. `on_shelf`: small items also stand.
fn stand_form(work: &ItemWork, job: &Job, on_shelf: bool) -> Option<Stands> {
    let has = |kind: StepKind| job.steps().any(|s| s.action.kind() == kind);
    let on_belt = job.item.worn_at == WornAt::OnBelt;
    if job.item.closed.is_some() {
        None
    } else if job.item.worn_at == WornAt::Head {
        Some(Stands::OnBrim)
    } else if is_box(work, job) {
        Some(Stands::OnBase)
    } else if has(StepKind::JoinPanel) || (on_shelf && on_belt) {
        Some(Stands::Up)
    } else if job.folds().any(is_flap) {
        Some(Stands::OnBack)
    } else {
        None
    }
}

/// The pieces of one group at their places in the finished item, in the space of `anchor`.
pub(crate) fn stack(
    work: &ItemWork,
    job: &Job,
    group: &[&Piece],
    anchor: &Piece,
) -> Vec<PieceDrawing> {
    let place_of = |piece: &Piece| {
        let front = front_of(job, piece).map(|(front, layer)| {
            let same = twin(job, piece).filter(|_| layer == -1);
            let at = front.place.or(same).map_or([0.0; 2], |place| place.at);
            Place { at, turn_deg: 0.0, layer, flipped: true }
        });
        let flat = Place { at: [0.0; 2], turn_deg: 0.0, layer: 0, flipped: false };
        piece.place.or(front).unwrap_or(flat)
    };
    let mut pieces = group.to_vec();
    pieces.sort_by_key(|p| place_of(p).layer);
    // The box on the base piece, the bottom and the top of each piece below.
    let mut below: Vec<(Vec2, Vec2, i8, f32)> = Vec::new();
    let mut result = Vec::new();
    let views = views(work, job, &pieces);
    for (piece, (view, extra)) in pieces.into_iter().zip(views) {
        let place = place_of(piece);
        let corners: Vec<Point> = piece.outline.0.iter().map(|p| place.to_base(*p)).collect();
        let (low, high) = bounds(&corners);
        let (low, high) = (Vec2::new(low.x, low.y) + 0.5, Vec2::new(high.x, high.y) - 0.5);
        let bottom = below
            .iter()
            .filter(|b| b.2 < place.layer && b.0.cmplt(high).all() && b.1.cmpgt(low).all())
            .map(|b| b.3)
            .fold(0.0, f32::max);
        let top = bottom + view.thickness_mm;
        below.push((low, high, place.layer, top));
        let at = Point { x: place.at[0], y: place.at[1] };
        let turn = Quat::from_rotation_y(place.turn_deg.to_radians());
        let isometry = if place.flipped {
            let over = Quat::from_rotation_z(std::f32::consts::PI);
            Isometry3d::new(to_world(at, top), turn * over)
        } else {
            Isometry3d::new(to_world(at, bottom), turn)
        };
        let look = look_of(job, piece);
        result.push(PieceDrawing { id: piece.id.clone(), view, extra, look, place: isometry });
    }
    let base = result.iter().find(|d| d.id == anchor.id).map_or(Isometry3d::IDENTITY, |d| d.place);
    for drawing in &mut result {
        // The active piece is exactly at the centre.
        let is_anchor = drawing.id == anchor.id;
        drawing.place =
            if is_anchor { Isometry3d::IDENTITY } else { base.inverse() * drawing.place };
    }
    for i in 0..result.len() {
        if result[i].extra.turned.is_none() {
            continue;
        }
        let Some(core) = core_of(job, &result[i].id) else { continue };
        let Some(core) = result.iter().find(|d| d.id == core) else { continue };
        let to = result[i].place.inverse() * core.place;
        let line = core.view.outline.iter().map(|p| {
            let at = (to * to_world(*p, 0.0)) / MM_TO_WORLD;
            Point { x: at.x, y: -at.z }
        });
        let core = Some((line.collect(), core.view.thickness_mm));
        if let Some(turned) = &mut result[i].extra.turned {
            turned.core = core;
        }
    }
    // The player sands, bevels and finishes the edges of all layers together.
    let worked = |e: &&EdgeState| e.sanded + e.beveled + e.finished > 0.0 && e.method != Edge::Fold;
    let edges: Vec<_> = (0..result.len())
        .flat_map(|i| result[i].view.edge_finish.iter().filter(worked).map(move |e| (i, e)))
        .map(|(i, e)| (i, e.clone()))
        .collect();
    for i in 0..result.len() {
        for (from, edge) in edges.iter().filter(|(from, _)| *from != i) {
            let to = result[i].place.inverse() * result[*from].place;
            let mut edge = edge.clone();
            for p in &mut edge.path {
                let at = (to * to_world(*p, 0.0)) / MM_TO_WORLD;
                *p = Point { x: at.x, y: -at.z };
            }
            result[i].extra.joined_edges.push(edge);
        }
    }
    result
}

/// The firm inner piece that is on this piece before its edge is turned.
fn core_of<'a>(job: &Job<'a>, piece: &str) -> Option<&'a str> {
    let is_turn = |s: &&Step| {
        matches!(&s.action, Action::FinishEdge { edges, method: Edge::Fold, .. }
            if edges.iter().any(|e| e.piece == piece))
    };
    let last = job.steps().filter(is_turn).last()?;
    job.steps().take_while(|s| s.id != last.id).find_map(|s| {
        let Action::Glue { join, .. } = &s.action else { return None };
        join.iter().any(|id| id == piece).then_some(())?;
        join.iter().map(String::as_str).filter(|id| *id != piece).find(|id| {
            job.piece(id).is_some_and(|p| {
                p.when.core == Some(true) && matches!(p.material, Material::Leather { .. })
            })
        })
    })
}

fn look_of(job: &Job, piece: &Piece) -> LeatherLook {
    match &piece.material {
        Material::Main(_) => LeatherLook::for_leather(job.leather),
        Material::Leather { id, .. } => {
            catalog().leather(id).map_or(LeatherLook::VEG_TAN, LeatherLook::for_leather)
        }
        Material::Fabric { .. } => LeatherLook {
            color: Color::srgb(0.32, 0.30, 0.27),
            grain_mm: 0.4,
            pores: 0.0,
            roughness: 0.95,
            ..LeatherLook::VEG_TAN
        },
    }
}

/// Calculates the picture of one piece. `kept::views` keeps the result.
pub(crate) fn view_of(work: &ItemWork, job: &Job, piece: &Piece) -> (PieceView, Extra) {
    let mut view = work.piece_view(&piece.id);
    let mut extra = Extra { tint: Tint::of(work), ..default() };
    if !view.cut_free {
        // The pattern is on a larger part of the leather until the player cuts it free.
        let (low, high) = bounds(&view.outline);
        let (low, high) = (
            Point { x: low.x - BLANK_MM, y: low.y - BLANK_MM },
            Point { x: high.x + BLANK_MM, y: high.y + BLANK_MM },
        );
        view.outline = rectangle(low, high);
    } else {
        // The cuts of the outline come first, then the windows and the slots.
        let outline = job.cut_strokes(piece).len().min(view.cut_so_far.len());
        let mut windows = view.cut_so_far.split_off(outline);
        view.cut_so_far.clear();
        if piece.ready_cut {
            windows = piece.cutouts.iter().map(|c| c.points()).collect();
        }
        let round = view.round_holes.iter().map(|(at, mm)| circle(*at, *mm / 2.0));
        for opening in windows.into_iter().chain(round) {
            add_opening(&view.outline, &mut extra.openings, opening);
        }
    }
    let folded = |e: &EdgeState| e.method == Edge::Fold && e.finished >= 1.0;
    if !view.edge_finish.is_empty() && view.edge_finish.iter().all(folded) {
        view.outline = piece.outline.0.clone();
        view.skived.clear();
        extra.turned = Some(Turned { cut: job.cut_outline(piece).to_vec(), core: None });
    }
    let step = work.step();
    let kind = step.map(|s| s.action.kind());
    // Glue is visible only before the pieces come together.
    let glues = [StepKind::Glue, StepKind::AddLining, StepKind::SetZip, StepKind::JoinPanel];
    if !kind.is_some_and(|k| glues.contains(&k) || k == StepKind::LastShape) {
        view.dabs.retain(|d| d.0 != StepKind::Glue);
    }
    let reach = surface_reach_mm(&piece.outline.0);
    extra.dye_mm = reach;
    extra.glue_mm = if kind == Some(StepKind::AddLining) { reach } else { 0.0 };
    extra.wet = view.wet.iter().map(|(at, _)| (*at, reach)).collect();
    for step in job.steps() {
        if let Action::Skive { edges, width_mm, .. } = &step.action
            && edges.iter().any(|e| e.piece == piece.id)
        {
            extra.skive_width_mm = *width_mm;
        }
    }
    // The player wets the leather before the stamps.
    if kind == Some(StepKind::Stamp)
        && !work.step().is_some_and(is_foil)
        && let Target::Hits(hits) = work.target()
    {
        extra.wet = hits.iter().filter(|h| h.piece == piece.id).map(|h| (h.at, 9.0)).collect();
    }
    (view, extra)
}

fn circle(centre: Point, r: f32) -> Vec<Point> {
    const COUNT: usize = 24;
    let angle = |i| i as f32 / COUNT as f32 * std::f32::consts::TAU;
    let at = |a: f32| Point { x: centre.x + r * a.cos(), y: centre.y + r * a.sin() };
    (0..COUNT).map(angle).map(at).collect()
}

/// An opening that touches the edge or another opening is not a hole in the leather. Then only the
/// shader shows it.
fn add_opening(outline: &[Point], openings: &mut Vec<Vec<Point>>, mut opening: Vec<Point>) {
    const NEAR_MM: f32 = 0.2;
    opening.dedup_by(|a, b| a.distance(*b) < 0.01);
    if opening.len() > 1 && opening[0].distance(opening[opening.len() - 1]) < 0.01 {
        opening.pop();
    }
    let (low, high) = bounds(&opening);
    // Only a place in the box around a side can be near to it.
    let in_box = |[a, b]: &[Point; 2], low: Point, high: Point| {
        a.x.max(b.x) > low.x - NEAR_MM
            && a.x.min(b.x) < high.x + NEAR_MM
            && a.y.max(b.y) > low.y - NEAR_MM
            && a.y.min(b.y) < high.y + NEAR_MM
    };
    let near = |line: &[Point]| {
        let sides = (0..line.len()).map(|i| [line[i], line[(i + 1) % line.len()]]);
        let is_near =
            |side: &[Point; 2], p: Point| in_box(side, p, p) && distance_to_path(p, side) < NEAR_MM;
        sides
            .filter(|side| in_box(side, low, high))
            .any(|side| opening.iter().any(|p| is_near(&side, *p)))
    };
    let inside = opening.len() > 2 && opening.iter().all(|p| polygon_contains(outline, *p));
    if inside
        && !near(outline)
        && !openings.iter().any(|o| near(o) || polygon_contains(o, opening[0]))
    {
        openings.push(opening);
    }
}

fn rectangle(low: Point, high: Point) -> Vec<Point> {
    vec![low, Point { x: high.x, y: low.y }, high, Point { x: low.x, y: high.y }]
}

/// The layout step: the sheet at the centre, with the patterns on it.
fn sheet(work: &ItemWork, job: &Job) -> Drawings {
    let sheet = work.sheet();
    let half = Point { x: sheet.width_mm / 2.0, y: sheet.height_mm / 2.0 };
    let outline = rectangle(Point { x: -half.x, y: -half.y }, half);
    let thickness_mm = job.suits.outer_mm;
    let on_sheet = |p: Point| Point { x: p.x - half.x, y: p.y - half.y };
    let closed = |mut points: Vec<Point>| {
        points.extend(points.first().copied());
        points
    };
    let mut targets = Vec::new();
    for (id, at, turn_deg) in work.patterns() {
        // A piece of another leather does not lie on this sheet.
        let near = (-100.0..sheet.width_mm + 100.0).contains(&at.x)
            && (-100.0..sheet.height_mm + 100.0).contains(&at.y);
        let Some(piece) = job.piece(id).filter(|_| near) else { continue };
        let turn = Vec2::from_angle(turn_deg.to_radians());
        let place = |p: &Point| {
            let p = turn.rotate(Vec2::new(p.x, p.y));
            on_sheet(Point { x: p.x + at.x, y: p.y + at.y })
        };
        let line = closed(job.cut_outline(piece).iter().map(place).collect());
        targets.push(TargetMark { line, height_mm: thickness_mm, strong: true, pattern: true });
    }
    for placed in &sheet.pieces {
        let waits = !work.patterns().any(|(id, _, _)| id == placed.piece);
        let Some(piece) = job.piece(&placed.piece).filter(|_| waits) else { continue };
        let place = |p: &Point| on_sheet(placed.to_sheet(*p));
        let line = closed(job.cut_outline(piece).iter().map(place).collect());
        targets.push(TargetMark { line, height_mm: thickness_mm, strong: false, pattern: true });
    }
    let mut extra = Extra::default();
    if let Some(hide) = work.hide() {
        // A used part at the edge of the sheet keeps a thin strip, so it is still an opening.
        const STRIP_MM: f32 = 1.5;
        let inside = |x: f32, half: f32| x.clamp(STRIP_MM - half, half - STRIP_MM);
        for used in &hide.used {
            let used = used.iter().map(|p| on_sheet(*p));
            let used = used.map(|p| Point { x: inside(p.x, half.x), y: inside(p.y, half.y) });
            add_opening(&outline, &mut extra.openings, used.collect());
        }
        extra.flaws = hide.flaws.iter().map(|f| (on_sheet(f.at), f.radius_mm)).collect();
    }
    let view = PieceView { outline, thickness_mm, cut_free: true, ..default() };
    let pieces = vec![PieceDrawing {
        id: "the sheet".into(),
        view,
        extra,
        look: LeatherLook::for_leather(job.leather),
        place: Isometry3d::IDENTITY,
    }];
    Drawings { pieces, targets, ..default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::Gesture;
    use craft::robot::{Player, play_step};

    /// Works through the steps before `step`.
    fn before(item: &str, leather: &str, step: &str) -> ItemWork {
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        while work.step().is_some_and(|s| s.id != step) {
            play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
        work
    }

    fn assert_apart(drawings: &Drawings, centre: usize) {
        let right = Space::of(&drawings.pieces[..centre]).high;
        let left = Space::of(&drawings.pieces[..centre]).low;
        for piece in &drawings.pieces[centre..] {
            let Space { low, high, .. } = Space::of(std::slice::from_ref(piece));
            assert!(low.x > right.x || high.x < left.x, "{} hides the active piece", piece.id);
        }
    }

    #[test]
    fn the_layout_shows_the_sheet_and_all_patterns() {
        let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
        assert_eq!(arrange(&work).pieces.len(), 1);
        assert!(arrange(&work).targets.iter().all(|t| !t.strong));
        play_step(&mut work, &Player::PERFECT);
        let after = arrange(&work).targets;
        assert_eq!(after.iter().filter(|t| t.strong).count(), 4);
        assert_eq!(after.len(), 4);
    }

    #[test]
    fn loose_pieces_lie_at_the_sides() {
        for item in ["card_holder", "folding_wallet"] {
            let drawings = arrange(&before(item, "veg_tan", "cut"));
            assert_eq!(drawings.pieces[0].place, Isometry3d::IDENTITY);
            assert_eq!(drawings.table_mm, 0.0);
            assert_apart(&drawings, 1);
        }
    }

    #[test]
    fn glued_pieces_lie_in_a_stack() {
        let work = before("card_holder", "veg_tan", "mark_rim");
        let drawings = arrange(&work);
        assert_eq!(drawings.pieces[0].id, "body");
        let at = |id: &str| extent(drawings.pieces.iter().find(|p| p.id == id).unwrap());
        // The outer leather is 1.2 mm and the pockets are 1.0 mm.
        for (id, low, high) in [
            ("back", -1.2, 0.0),
            ("body", 0.0, 1.2),
            ("pocket_high", 1.2, 2.2),
            ("pocket_low", 2.2, 3.2),
        ] {
            let (a, b) = at(id);
            assert!((a - low).abs() < 1e-3 && (b - high).abs() < 1e-3, "{id}: {a} {b}");
        }
        assert!((drawings.table_mm + 1.2).abs() < 1e-3);
        assert!((drawings.top_mm(Point { x: 0.0, y: -30.0 }) - 3.2).abs() < 1e-3);
        assert!((drawings.top_mm(Point { x: 0.0, y: 35.0 }) - 1.2).abs() < 1e-3);
    }

    #[test]
    fn a_closed_flap_lies_on_the_front_with_its_cap_on_top() {
        for (item, leather) in [("coin_pouch", "veg_tan"), ("clutch", "carpincho")] {
            let mut work = ItemWork::start(item, leather, "AB").unwrap();
            craft::robot::finish(&mut work, &Player::PERFECT);
            let done = arrange(&work);
            let top = |id: &str| {
                let piece = done.pieces.iter().find(|p| p.id == id).unwrap();
                surface(piece).iter().map(|p| p.y).fold(f32::MIN, f32::max)
            };
            let gap = top("body") - 1.2 - top("front");
            assert!((0.0..2.0).contains(&gap), "{item}: {gap}");
            let caps = done.fitted.iter().filter(|f| (f.place.rotation * Vec3::Y).y > 0.9);
            let highest =
                caps.map(|f| f.place.translation.y / MM_TO_WORLD).fold(f32::MIN, f32::max);
            if item == "coin_pouch" {
                assert!((highest - top("body")).abs() < 0.1, "{highest}");
            }
        }
    }

    #[test]
    fn a_folded_key_fob_has_its_ring_and_two_caps_for_each_rivet() {
        let is_ring = |f: &Fitted| f.is("split_ring_32");
        let rivets = |drawings: &Drawings| -> Vec<Isometry3d> {
            drawings.fitted.iter().filter(|f| f.is("rivet_8")).map(|f| f.place).collect()
        };
        for leather in ["veg_tan", "pull_up", "carpincho"] {
            let mut work = before("key_fob", leather, "fold");
            assert!(!arrange(&work).fitted.iter().any(is_ring));
            play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
            // The targets are on the side that stays flat.
            let drawings = arrange(&work);
            assert_eq!(drawings.fitted.iter().filter(|f| is_ring(f)).count(), 1);
            let form = &drawings.pieces[0].extra.form;
            let Target::Hits(hits) = work.target() else { panic!() };
            for hit in &hits {
                let flat = Vec3::new(hit.at.x, 0.0, -hit.at.y);
                let bent = Vec3::from(form.place(flat).0.translation);
                assert!(bent.distance(flat) < 0.01, "{leather}");
            }
            play_step(&mut work, &Player::PERFECT);
            assert_eq!(rivets(&arrange(&work)).len(), 4);
            work.apply(Gesture::NextStep).unwrap();
            let end = arrange(&work);
            let caps = rivets(&end);
            assert_eq!(caps.len(), 4);
            for pair in caps.chunks(2) {
                // The two caps are one above the other, and look away from each other.
                let (a, b) = (pair[0].translation, pair[1].translation);
                assert!(a.xz().distance(b.xz()) < 0.02, "{a} {b}");
                let up = pair[0].rotation * Vec3::Y;
                assert!(up.dot(pair[1].rotation * Vec3::Y) < -0.99);
                assert!((a - b).dot(up.into()) > 0.0);
            }
            assert!(end.table_mm < -2.0);
        }
    }

    #[test]
    fn a_complete_wallet_is_closed() {
        for leather in ["veg_tan", "carpincho"] {
            let mut work = ItemWork::start("folding_wallet", leather, "AB").unwrap();
            craft::robot::finish(&mut work, &Player::PERFECT);
            let drawings = arrange(&work);
            let Space { low, high, .. } = Space::of(&drawings.pieces);
            assert!((100.0..130.0).contains(&(high.x - low.x)), "{low} {high}");
            let outer = &drawings.pieces[0];
            assert!(outer.id == "outer" && outer.place == Isometry3d::IDENTITY);
        }
    }

    #[test]
    fn openings_and_waste_follow_the_cut() {
        let mut work = before("luggage_tag", "veg_tan", "cut");
        assert_eq!(arrange(&work).pieces.len(), 3);
        play_step(&mut work, &Player::PERFECT);
        let drawings = arrange(&work);
        let front = drawings.pieces.iter().find(|p| p.id == "front").unwrap();
        assert_eq!(front.extra.openings.len(), 2);
        let waste = drawings.pieces.iter().filter(|p| p.id.contains("waste")).count();
        // Three frames in two halves, one window and three slots.
        assert_eq!(waste, 10);
        work.apply(Gesture::NextStep).unwrap();
        assert!(arrange(&work).pieces.iter().all(|p| !p.id.contains("waste")));
    }

    #[test]
    fn round_holes_are_openings() {
        let work = before("key_fob", "veg_tan", "fold");
        assert_eq!(arrange(&work).pieces[0].extra.openings.len(), 4);
        let mut openings = Vec::new();
        let outline = rectangle(Point { x: -9.0, y: -9.0 }, Point { x: 9.0, y: 9.0 });
        add_opening(&outline, &mut openings, circle(Point { x: 8.0, y: 0.0 }, 1.5));
        assert!(openings.is_empty(), "this hole is open to the side");
    }
}
