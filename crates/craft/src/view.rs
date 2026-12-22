use leather_core::{Hole, Point, angle_along, point_along, polygon_contains};
use leather_data::{Action, Edge, EdgeSpan, Piece, StepKind};

use crate::plan::{Plan, seam_piece};
use crate::score::{mean, open};
use crate::target::{HitTarget, Target};
use crate::work::ItemWork;

/// Everything that the graphics need for one piece. It is calculated from the records.
/// All points are in the space of this piece: its centre is 0,0 and its grain side is up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PieceView {
    /// The pattern until the piece is free, then the real cut. With a folded edge, it is the shape
    /// before the edge turns over: `edge_finish` tells which edges are turned.
    pub outline: Vec<Point>,
    pub thickness_mm: f32,
    pub cut_so_far: Vec<Vec<Point>>,
    pub cut_free: bool,
    /// Marked outlines and stitch lines.
    pub lines: Vec<(StepKind, Vec<Point>)>,
    /// The slits. A seam makes slits in all its layers.
    pub holes: Vec<Hole>,
    /// The centre and the diameter.
    pub round_holes: Vec<(Point, f32)>,
    /// From, to, tension. The back stitches come after the row. A seam is on all its layers.
    pub stitches: Vec<(Point, Point, f32)>,
    /// Dye, glue, sanding, edge finish and fold. The number is the pressure.
    pub dabs: Vec<(StepKind, Point, f32)>,
    /// All edges that get a finish in this item, also before the work on them starts.
    pub edge_finish: Vec<EdgeState>,
    /// The letters so far, their centre, their angle in radians and their depth, 0..=1.
    pub stamp: Option<(String, Point, f32, f32)>,
    /// The line of the knife and the new thickness at the edge.
    pub skived: Vec<(Vec<Point>, f32)>,
}

/// The work on a part of the edge. Each number is the complete part, 0..=1.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeState {
    pub path: Vec<Point>,
    pub sanded: f32,
    pub beveled: f32,
    /// With more coats, one coat of three is 0.33.
    pub finished: f32,
    pub method: Edge,
    /// Where the work is: equal parts of `path`, from its start. Each number is 0..=1.
    pub sanded_parts: Vec<f32>,
    pub finished_parts: Vec<f32>,
}

impl ItemWork {
    /// The patterns on the hide so far: piece, centre and turn in degrees. In the space of `Place`.
    pub fn patterns(&self) -> impl Iterator<Item = (&str, Point, f32)> {
        self.log.iter().flat_map(|l| &l.places).map(|p| (p.piece.as_str(), p.at, p.turn_deg))
    }

    /// A piece that is not in this item gives an empty view.
    pub fn piece_view(&self, piece: &str) -> PieceView {
        let job = self.job();
        let Some(piece) = job.piece(piece) else { return PieceView::default() };
        let mut view = PieceView {
            outline: job.cut_outline(piece).to_vec(),
            thickness_mm: job.thickness_mm(piece),
            cut_free: piece.ready_cut,
            ..Default::default()
        };
        self.add_edges(piece, &mut view);
        for (step, plan, log) in self.worked() {
            let kind = step.action.kind();
            match &plan {
                Plan::Place(_) => {}
                Plan::Follow(paths) => {
                    let mut logs: Vec<_> =
                        log.paths.iter().filter(|l| paths[l.path].piece == piece.id).collect();
                    // The strokes of a cut go around the piece in the order of the targets.
                    logs.sort_by_key(|l| l.path);
                    let lines = logs.iter().map(|l| l.points.0.clone());
                    match &step.action {
                        Action::Cut { .. } => {
                            view.cut_so_far = lines.collect();
                            let strokes = job.cut_strokes(piece).len();
                            let all = paths.iter().filter(|p| p.piece == piece.id).count();
                            view.cut_free = logs.len() == all
                                && all > 0
                                && logs.iter().all(|l| l.is_done(&paths[l.path]));
                            if view.cut_free {
                                view.outline = view.cut_so_far[..strokes].concat();
                            }
                        }
                        Action::Skive { to_mm, .. } => {
                            view.skived.extend(lines.map(|line| (line, *to_mm)));
                        }
                        Action::Bevel { .. } => {}
                        _ => view.lines.extend(lines.map(|line| (kind, line))),
                    }
                }
                Plan::Hit { hits, .. } => {
                    let made = || {
                        let made = log.hits.0.iter().zip(hits);
                        made.filter(|(_, target)| target.piece == piece.id).map(|(hit, _)| *hit)
                    };
                    match &step.action {
                        Action::PunchRound { holes } => {
                            let size = |name: &String| {
                                let (id, hole) = name.split_once('.')?;
                                let hole = piece.holes.iter().find(|h| h.id == hole)?;
                                (id == piece.id).then_some(hole.mm)
                            };
                            let sizes = holes.iter().filter_map(size);
                            view.round_holes.extend(made().map(|hit| hit.at).zip(sizes));
                        }
                        Action::Stamp { .. } => {
                            let count = made().count();
                            let middle = |f: fn(Point) -> f32| mean(made().map(|h| f(h.at)));
                            if let (Some(x), Some(y), Some(angle), Some(force)) = (
                                middle(|p| p.x),
                                middle(|p| p.y),
                                made().next().map(|h| h.angle_rad),
                                mean(made().map(|h| open(h.force))),
                            ) {
                                let letters = self.initials.chars().take(count).collect();
                                view.stamp = Some((letters, Point { x, y }, angle, force));
                            }
                        }
                        Action::PunchSeam { seams } => {
                            for seam in seams {
                                view.holes.extend(self.holes_on(seam, piece));
                            }
                        }
                        _ => {}
                    }
                }
                Plan::Pull(rows) => {
                    let mut rest = &log.pulls[..];
                    for row in rows {
                        let (pulls, after) = rest.split_at(row.count.min(rest.len()));
                        rest = after;
                        let holes = self.seam_holes(&row.seam);
                        let n = holes.len();
                        let back = kind == StepKind::SecureThread;
                        for (i, tension) in pulls.iter().enumerate() {
                            let Some((a, b)) = stitch_ends(back, i, n) else { break };
                            let to_piece = |h: &Hole| self.to_layer(&row.seam, piece, h);
                            if let (Some(a), Some(b)) = (to_piece(&holes[a]), to_piece(&holes[b])) {
                                view.stitches.push((a.at, b.at, *tension));
                            }
                        }
                    }
                }
                Plan::Cover { targets, .. } => {
                    let logs = log.covers.iter().filter(|l| targets[l.target].piece == piece.id);
                    let dabs = logs.flat_map(|l| &l.dabs.0);
                    view.dabs.extend(dabs.map(|d| (kind, d.at, d.pressure)));
                }
            }
        }
        view
    }

    /// The place where the tool must go next: the next hit, the hole where the next stitch ends, or
    /// the place where a line starts or continues. The angle is the direction of the tool or line.
    /// `None` for the other steps.
    pub fn next_place(&self) -> Option<HitTarget> {
        let (plan, log) = (self.plan()?, self.current());
        match &plan {
            Plan::Hit { .. } => self.next_hit(),
            Plan::Follow(paths) => {
                let piece = self.active_piece()?;
                let mm = |i| log.paths.iter().find(|l| l.path == i).map_or(0.0, |l| l.mm);
                let open = |i: &usize| {
                    paths[*i].piece == piece
                        && !log.paths.iter().any(|l| l.path == *i && l.is_done(&paths[*i]))
                };
                // The line in work comes first.
                let started = log.paths.last().map(|l| l.path).filter(open);
                let i = started.or_else(|| (0..paths.len()).find(open))?;
                let (at, angle_rad) =
                    (point_along(&paths[i].path, mm(i)), angle_along(&paths[i].path, mm(i)));
                Some(HitTarget { piece: piece.into(), at, angle_rad })
            }
            Plan::Pull(rows) => {
                let (row, start, _) = plan.row_of(log.pulls.len())?;
                let holes = self.seam_holes(&rows[row].seam);
                let back = self.step()?.action.kind() == StepKind::SecureThread;
                let (a, b) = stitch_ends(back, log.pulls.len() - start, holes.len())?;
                let (a, b) = (holes.get(a)?.at, holes.get(b)?.at);
                let angle_rad = (b.y - a.y).atan2(b.x - a.x);
                Some(HitTarget { piece: rows[row].piece.clone(), at: b, angle_rad })
            }
            Plan::Place(_) | Plan::Cover { .. } => None,
        }
    }

    /// The patterns on the sheet in the layout step: piece, centre and turn in degrees. The lower
    /// left corner of the sheet is 0,0. Empty in all other steps.
    pub fn placed(&self) -> Vec<(String, Point, f32)> {
        let layout = matches!(self.target(), Target::Layout { .. });
        let places = self.current().places.iter().filter(|_| layout);
        places.map(|p| (p.piece.clone(), p.at, p.turn_deg)).collect()
    }

    /// Finds each edge that gets a finish, and how far the work on it is.
    fn add_edges(&self, piece: &Piece, view: &mut PieceView) {
        let job = self.job();
        let mut spans: Vec<&EdgeSpan> = Vec::new();
        for step in job.steps() {
            let (edges, method) = match &step.action {
                Action::Sand { edges } | Action::Bevel { edges } => (edges, None),
                Action::FinishEdge { edges, method, .. } => (edges, Some(*method)),
                _ => continue,
            };
            let worked = self.worked().find(|(s, _, _)| s.id == step.id);
            for (i, span) in edges.iter().enumerate().filter(|(_, e)| e.piece == piece.id) {
                let index = spans.iter().position(|s| *s == span).unwrap_or_else(|| {
                    spans.push(span);
                    view.edge_finish.push(EdgeState {
                        path: job.edge(span).unwrap_or_default(),
                        sanded: 0.0,
                        beveled: 0.0,
                        finished: 0.0,
                        method: Edge::Raw,
                        sanded_parts: Vec::new(),
                        finished_parts: Vec::new(),
                    });
                    spans.len() - 1
                });
                let edge = &mut view.edge_finish[index];
                let part = worked.as_ref().map_or(0.0, |(_, plan, log)| plan.part_done(log, i));
                let parts = || worked.as_ref().map(|(_, plan, log)| plan.parts_done(log, i));
                match (&step.action, method) {
                    (Action::Sand { .. }, _) => {
                        edge.sanded = part;
                        edge.sanded_parts = parts().unwrap_or_default();
                    }
                    (Action::Bevel { .. }, _) => edge.beveled = part,
                    (_, method) => {
                        edge.finished = part;
                        edge.finished_parts = parts().unwrap_or_default();
                        edge.method = method.unwrap_or(Edge::Raw);
                    }
                }
            }
        }
    }

    /// The real holes of a seam, on the piece that holds its line.
    fn seam_holes(&self, seam: &str) -> Vec<Hole> {
        for (step, plan, log) in self.worked() {
            let Action::PunchSeam { seams } = &step.action else { continue };
            let Some(row) = seams.iter().position(|s| s == seam) else { continue };
            let rows = plan.rows();
            let start: usize = rows[..row].iter().sum();
            let holes = log.hits.0.iter().skip(start).take(rows[row]);
            return holes
                .map(|h| Hole { at: h.at, angle_rad: h.angle_rad, open: open(h.force) })
                .collect();
        }
        Vec::new()
    }

    fn holes_on(&self, seam: &str, piece: &Piece) -> Vec<Hole> {
        self.seam_holes(seam).iter().filter_map(|h| self.to_layer(seam, piece, h)).collect()
    }

    /// Moves a hole from the piece with the line to another layer of the seam. `None` when the
    /// seam does not go through `piece` at this place.
    fn to_layer(&self, seam: &str, piece: &Piece, hole: &Hole) -> Option<Hole> {
        let job = self.job();
        let from = seam_piece(&job, seam)?;
        if from == piece.id {
            return Some(*hole);
        }
        if !job.seam(seam)?.layers.contains(&piece.id) {
            return None;
        }
        let (from, to) = (job.piece(from)?.place?, piece.place?);
        let moved = |p: Point| to.from_base(from.to_base(p));
        let at = moved(hole.at);
        let (sin, cos) = hole.angle_rad.sin_cos();
        let ahead = moved(Point { x: hole.at.x + cos, y: hole.at.y + sin });
        let angle_rad = (ahead.y - at.y).atan2(ahead.x - at.x);
        polygon_contains(&piece.outline.0, at).then_some(Hole { at, angle_rad, ..*hole })
    }
}

/// The holes where stitch `i` of a row starts and ends, for `n` holes. `back`: it goes back from
/// the last hole. The last hole of a closed seam meets the first one.
fn stitch_ends(back: bool, i: usize, n: usize) -> Option<(usize, usize)> {
    if back {
        (i + 1 < n).then(|| (n - 1 - i, n - 2 - i))
    } else {
        (i < n).then(|| (i, (i + 1) % n))
    }
}
