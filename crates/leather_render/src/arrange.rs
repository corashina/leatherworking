//! Puts the pieces of the item on the bench: the active piece at the centre, the pieces that are
//! glued to it above and below it, all other pieces in columns at its sides.

use bevy::prelude::*;
use craft::{EdgeState, ItemWork, PieceView, Target};
use leather_core::ecs::{MM_TO_WORLD, to_world};
use leather_core::{Point, polygon_contains};
use leather_data::{
    Action, Edge, Job, Material, Piece, Place, Step, StepKind, catalog, shape::bounds,
};

use crate::look::LeatherLook;
use crate::marks::Extra;
use crate::targets::{TargetMark, target_marks};

/// Uncut leather around the pattern.
const BLANK_MM: f32 = 8.0;
/// The space between two pieces on the bench.
const GAP_MM: f32 = 14.0;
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
    /// The places of the rivet heads.
    pub rivets: Vec<Vec3>,
    /// The top of the bench is here: 0 or less.
    pub table_mm: f32,
}

impl Drawings {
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

/// The lowest and the highest place of a piece, in mm above the bottom of the active piece.
fn extent(piece: &PieceDrawing) -> (f32, f32) {
    let height = |mm: f32| {
        let at = piece.place * to_world(Point { x: 0.0, y: 0.0 }, mm);
        at.y / MM_TO_WORLD
    };
    let (a, b) = (height(0.0), height(piece.view.thickness_mm));
    (a.min(b), a.max(b))
}

/// Calculates the picture of the item. The active piece is the first piece.
pub fn arrange(work: &ItemWork) -> Drawings {
    let job = work.job();
    if let (Some(_), Target::Layout { .. }) = (work.step(), work.target()) {
        return sheet(work, &job);
    }
    let pieces: Vec<&Piece> = job.pieces().collect();
    let Some(active) = work.active_piece().and_then(|id| job.piece(id)).or(pieces.first().copied())
    else {
        return Drawings::default();
    };
    let mut groups = groups(work, &job);
    let first = groups.iter().position(|g| g.iter().any(|p| p.id == active.id)).unwrap_or(0);
    let centre = groups.remove(first);
    let mut drawn = stack(work, &job, &centre, active);
    drawn.sort_by_key(|d| d.id != active.id);
    let table_mm = drawn.iter().map(|d| extent(d).0).fold(0.0, f32::min);
    let mut result = Drawings { table_mm, ..default() };

    // Rivets go through the top piece.
    let on_centre = Drawings { pieces: drawn.clone(), ..default() };
    for at in rivets(work, &job, active) {
        result.rivets.push(to_world(at, on_centre.top_mm(at)));
    }
    result.targets = target_marks(work, active, &on_centre);

    let (low, high) = box_of(&drawn);
    result.pieces = drawn;
    let sides = groups.iter().map(|group| {
        // The piece nearest to the base piece has its grain side up.
        let anchor = group.iter().min_by_key(|p| p.place.map_or(0, |p| p.layer.unsigned_abs()));
        stack(work, &job, group, anchor.unwrap_or(&group[0]))
    });
    put_aside(&mut result, sides.collect(), low.x, high.x);
    result
}

/// Puts each group in a column at the right or at the left.
fn put_aside(result: &mut Drawings, groups: Vec<Vec<PieceDrawing>>, mut left: f32, mut right: f32) {
    let mut columns: Vec<(f32, Vec<_>)> = Vec::new();
    for group in groups {
        let (low, high) = box_of(&group);
        let length = high.y - low.y + GAP_MM;
        match columns.last_mut().filter(|c| c.0 + length <= COLUMN_MM) {
            Some(column) => {
                column.0 += length;
                column.1.push((group, low, high));
            }
            None => columns.push((length, vec![(group, low, high)])),
        }
    }
    for (i, (length, column)) in columns.into_iter().enumerate() {
        let width = column.iter().map(|(_, low, high)| high.x - low.x).fold(0.0, f32::max);
        let x = if i % 2 == 0 {
            right += GAP_MM + width;
            right - width / 2.0
        } else {
            left -= GAP_MM + width;
            left + width / 2.0
        };
        let mut y = (length - GAP_MM) / 2.0;
        for (group, low, high) in column {
            let to = Point { x: x - (low.x + high.x) / 2.0, y: y - high.y };
            y -= high.y - low.y + GAP_MM;
            let bottom = group.iter().map(|d| extent(d).0).fold(f32::INFINITY, f32::min);
            let move_to = to_world(to, result.table_mm - bottom);
            result.pieces.extend(group.into_iter().map(|mut d| {
                d.place = Isometry3d::from_translation(move_to) * d.place;
                d
            }));
        }
    }
}

/// The box of a group on the bench, in mm. y goes away from the player.
fn box_of(group: &[PieceDrawing]) -> (Vec2, Vec2) {
    let mut low = Vec2::INFINITY;
    let mut high = Vec2::NEG_INFINITY;
    for piece in group {
        for p in &piece.view.outline {
            let at = (piece.place * to_world(*p, 0.0)) / MM_TO_WORLD;
            low = low.min(Vec2::new(at.x, -at.z));
            high = high.max(Vec2::new(at.x, -at.z));
        }
    }
    (low, high)
}

/// True after the player completed the step.
fn is_done(work: &ItemWork, step: &Step) -> bool {
    work.step_score(&step.id).is_some()
}

/// The pieces that are joined now. A piece without glue is alone.
fn groups<'a>(work: &ItemWork, job: &Job<'a>) -> Vec<Vec<&'a Piece>> {
    let mut groups: Vec<Vec<&Piece>> = job.pieces().map(|p| vec![p]).collect();
    for step in job.steps() {
        let Action::Glue { join, .. } = &step.action else { continue };
        if !is_done(work, step) {
            continue;
        }
        let (mut joined, rest): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|g| g.iter().any(|p| join.contains(&p.id) && p.place.is_some()));
        groups = rest;
        if !joined.is_empty() {
            let one = joined.drain(..).flatten().collect();
            groups.insert(0, one);
        }
    }
    groups
}

/// The pieces of one group at their places in the finished item, in the space of `anchor`.
fn stack(work: &ItemWork, job: &Job, group: &[&Piece], anchor: &Piece) -> Vec<PieceDrawing> {
    let mut pieces = group.to_vec();
    pieces.sort_by_key(|p| p.place.map_or(0, |place| place.layer));
    // The box on the base piece, the bottom and the top of each piece below.
    let mut below: Vec<(Vec2, Vec2, i8, f32)> = Vec::new();
    let mut result = Vec::new();
    for piece in pieces {
        let place =
            piece.place.unwrap_or(Place { at: [0.0; 2], turn_deg: 0.0, layer: 0, flipped: false });
        let (view, extra) = view_of(work, job, piece);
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
        },
    }
}

fn view_of(work: &ItemWork, job: &Job, piece: &Piece) -> (PieceView, Extra) {
    let mut view = work.piece_view(&piece.id);
    let mut extra = Extra::default();
    if !view.cut_free {
        // The pattern is on a larger part of the leather until the player cuts it free.
        let (low, high) = bounds(&view.outline);
        let (low, high) = (
            Point { x: low.x - BLANK_MM, y: low.y - BLANK_MM },
            Point { x: high.x + BLANK_MM, y: high.y + BLANK_MM },
        );
        view.outline = rectangle(low, high);
    } else {
        view.cut_so_far.clear();
    }
    let folded = |e: &EdgeState| e.method == Edge::Fold && e.finished >= 1.0;
    if !view.edge_finish.is_empty() && view.edge_finish.iter().all(folded) {
        view.outline = piece.outline.0.clone();
        view.skived.clear();
    }
    let step = work.step();
    // Glue is visible only before the pieces come together.
    if !step.is_some_and(|s| s.action.kind() == StepKind::Glue) {
        view.dabs.retain(|d| d.0 != StepKind::Glue);
    }
    for step in job.steps() {
        if let Action::Skive { edges, width_mm, .. } = &step.action
            && edges.iter().any(|e| e.piece == piece.id)
        {
            extra.skive_width_mm = *width_mm;
        }
    }
    // The player wets the leather before the stamps.
    if step.is_some_and(|s| s.action.kind() == StepKind::Stamp)
        && let Target::Hits(hits) = work.target()
    {
        extra.wet = hits.iter().filter(|h| h.piece == piece.id).map(|h| (h.at, 9.0)).collect();
    }
    (view, extra)
}

fn rectangle(low: Point, high: Point) -> Vec<Point> {
    vec![low, Point { x: high.x, y: low.y }, high, Point { x: low.x, y: high.y }]
}

/// The rivets that are in the leather, in the space of the active piece.
fn rivets(work: &ItemWork, job: &Job, active: &Piece) -> Vec<Point> {
    let mut result = Vec::new();
    for step in job.steps() {
        let Action::SetHardware { fittings } = &step.action else { continue };
        let holes = fittings
            .iter()
            .filter_map(|id| job.fittings().find(|f| f.id == *id))
            .filter_map(|f| f.holes.first()?.split_once('.'))
            .filter_map(|(piece, hole)| {
                let piece = job.piece(piece)?;
                Some((piece, piece.holes.iter().find(|h| h.id == hole)?))
            });
        let is_current = work.step().is_some_and(|s| s.id == step.id);
        let count = match work.target() {
            _ if is_done(work, step) => usize::MAX,
            Target::Hits(hits) if is_current => {
                let next = work.next_hit();
                hits.iter().position(|h| Some(h) == next.as_ref()).unwrap_or(hits.len())
            }
            _ => 0,
        };
        for (piece, hole) in holes.take(count) {
            let at = Point { x: hole.at[0], y: hole.at[1] };
            match (piece.place, active.place) {
                _ if piece.id == active.id => result.push(at),
                (Some(from), Some(to)) => result.push(to.from_base(from.to_base(at))),
                _ => {}
            }
        }
    }
    result
}

/// The layout step: the sheet at the centre, with the patterns on it.
fn sheet(work: &ItemWork, job: &Job) -> Drawings {
    let sheet = job.sheet();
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
        targets.push(TargetMark { line, height_mm: thickness_mm, strong: true });
    }
    for placed in &sheet.pieces {
        let waits = !work.patterns().any(|(id, _, _)| id == placed.piece);
        let Some(piece) = job.piece(&placed.piece).filter(|_| waits) else { continue };
        let place = |p: &Point| on_sheet(placed.to_sheet(*p));
        let line = closed(job.cut_outline(piece).iter().map(place).collect());
        targets.push(TargetMark { line, height_mm: thickness_mm, strong: false });
    }
    let view = PieceView { outline, thickness_mm, cut_free: true, ..default() };
    let pieces = vec![PieceDrawing {
        id: "the sheet".into(),
        view,
        extra: Extra::default(),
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
        let (_, right) = box_of(&drawings.pieces[..centre]);
        let (left, _) = box_of(&drawings.pieces[..centre]);
        for piece in &drawings.pieces[centre..] {
            let (low, high) = box_of(std::slice::from_ref(piece));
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
    fn a_complete_item_keeps_its_rivets() {
        let mut work = ItemWork::start("key_fob", "pull_up", "AB").unwrap();
        craft::robot::finish(&mut work, &Player::PERFECT);
        assert_eq!(arrange(&work).rivets.len(), 2);
    }
}
