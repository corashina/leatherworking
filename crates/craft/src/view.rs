use leather_core::{Hole, Point, angle_along, point_along, polygon_contains};
use leather_data::{Action, Edge, EdgeSpan, Job, Piece, Seam, Step, StepKind, StitchKind};

use crate::carve::{Carving, GROUND_REACH_MM};
use crate::log::{State, StepLog};
use crate::parts::{Work, parts};
use crate::plan::{Plan, PullOn};
use crate::score::{mean, open};
use crate::seam::{exact_holes, line_piece, nearest_edge, open_lines, through};
use crate::target::{HitTarget, Target};
use crate::work::{ItemWork, units};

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
    /// A stitch that goes over the edge has two entries: hole to edge, and edge to hole.
    pub stitches: Vec<(Point, Point, f32)>,
    /// Dye, glue, sanding, edge finish and fold. The number is the pressure.
    pub dabs: Vec<(StepKind, Point, f32)>,
    /// All edges that get a finish in this item, also before the work on them starts.
    pub edge_finish: Vec<EdgeState>,
    /// The letters so far, their centre, their angle in radians and their depth, 0..=1.
    pub stamp: Option<(String, Point, f32, f32)>,
    /// The letters are gold foil.
    pub is_foil: bool,
    /// The line of the knife and the new thickness at the edge.
    pub skived: Vec<(Vec<Point>, f32)>,
    /// Water before a shape is made, and its pressure. Empty when the leather is dry again.
    pub wet: Vec<(Point, f32)>,
    /// Where the player pressed a lining, a wet shape or an edge on the last, and the pressure.
    pub pressed: Vec<(StepKind, Point, f32)>,
    /// Air below a lining. This piece is the lining.
    pub bubbles: Vec<Point>,
    /// Clips of a side panel, corners that are pushed out, and hits below the last: place and force.
    pub holds: Vec<(StepKind, Point, f32)>,
    /// Crossings of a braid, and pulls over the last: place, direction of the line, tension.
    pub pulls: Vec<(StepKind, Point, f32, f32)>,
    /// The marks of a design.
    pub carving: Carving,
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

/// A hot tool presses foil. It does not need water.
pub fn is_foil(step: &Step) -> bool {
    step.tools.iter().any(|tool| tool == "hot_foil_tool")
}

impl ItemWork {
    /// The patterns on the hide so far: piece, centre and turn in degrees. In the space of `Place`.
    pub fn patterns(&self) -> impl Iterator<Item = (&str, Point, f32)> {
        self.log.iter().flat_map(|l| &l.places).map(|p| (p.piece.as_str(), p.at, p.turn_deg))
    }

    /// The pieces that the current step can change. The views of all other pieces stay the same
    /// until the next step.
    pub fn pieces_in_work(&self) -> Vec<&'static str> {
        let (Some(step), Some(plan)) = (self.step(), self.plan()) else { return Vec::new() };
        let mut pieces: Vec<&str> = Vec::new();
        let mut seams: Vec<&str> = Vec::new();
        match &*plan {
            Plan::Place(_) => {}
            Plan::Design { piece, .. } => pieces.push(piece),
            Plan::Follow(paths) => pieces.extend(paths.iter().map(|p| p.piece.as_str())),
            Plan::Hit { hits, .. } => pieces.extend(hits.iter().map(|h| h.piece.as_str())),
            Plan::Cover { targets, .. } => pieces.extend(targets.iter().map(|t| t.piece.as_str())),
            Plan::Pull(rows) => {
                for row in rows {
                    pieces.push(&row.piece);
                    if let PullOn::Seam(seam) = &row.on {
                        seams.push(seam);
                    }
                }
            }
        }
        if let Action::PunchSeam { seams: punched } = &step.action {
            seams.extend(punched.iter().map(String::as_str));
        }
        let job = self.job();
        let is_on = |seam: &str, piece: &Piece| {
            job.seam(seam).is_some_and(|seam| !lines_on(seam, piece).is_empty())
        };
        let changes = |p: &&'static Piece| {
            pieces.contains(&p.id.as_str()) || seams.iter().any(|seam| is_on(seam, p))
        };
        job.pieces().filter(changes).map(|p| p.id.as_str()).collect()
    }

    /// True when the two works can be different only in the records of the current step.
    pub fn has_same_past(&self, other: &Self) -> bool {
        let (Some((now, past)), Some((other_now, other_past))) =
            (self.log.split_last(), other.log.split_last())
        else {
            return false;
        };
        let open = |log: &StepLog| (log.state == State::Open).then_some((log.id.clone(), log.part));
        let same_step = match open(now) {
            Some(step) => open(other_now) == Some(step),
            None => now == other_now,
        };
        same_step
            && (&self.item, &self.leather, &self.initials, &self.colors)
                == (&other.item, &other.leather, &other.initials, &other.colors)
            && past == other_past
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
            let work = parts(step)[log.part].work;
            match &*plan {
                Plan::Place(_) | Plan::Design { .. } => {}
                Plan::Follow(paths) => {
                    let mut logs: Vec<_> =
                        log.paths.iter().filter(|l| paths[l.path].piece == piece.id).collect();
                    // The strokes of a cut go around the piece in the order of the targets.
                    logs.sort_by_key(|l| l.path);
                    let lines = logs.iter().map(|l| l.points.0.clone());
                    match &step.action {
                        // Some items have more than one cut step. Each piece is in one of them.
                        Action::Cut { pieces } if !pieces.contains(&piece.id) => {}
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
                        Action::Decorate { .. } => {
                            lines.for_each(|line| view.carving.add_line(work, line));
                        }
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
                                view.is_foil = is_foil(step);
                            }
                        }
                        Action::Decorate { piece: on, .. } if *on == piece.id => {
                            let hits = made().map(|h| (h.at, h.angle_rad, open(h.force)));
                            view.carving.stamps.extend(hits);
                            view.carving.stamp = self.stamp_of(step);
                        }
                        Action::PunchSeam { seams } => {
                            for seam in seams {
                                view.holes.extend(self.holes_on(seam, piece));
                            }
                        }
                        Action::JoinPanel { .. }
                        | Action::TurnOut { .. }
                        | Action::LastShape { .. } => {
                            view.holds.extend(made().map(|hit| (kind, hit.at, open(hit.force))));
                        }
                        _ => {}
                    }
                }
                Plan::Pull(rows) => {
                    let mut rest = &log.pulls[..];
                    for row in rows {
                        let (pulls, after) = rest.split_at(row.count.min(rest.len()));
                        rest = after;
                        match &row.on {
                            PullOn::Seam(seam) => {
                                let back = kind == StepKind::SecureThread;
                                view.stitches.extend(self.stitches_on(seam, piece, pulls, back));
                            }
                            PullOn::Places(places) if row.piece == piece.id => {
                                let made = places.iter().zip(pulls);
                                view.pulls.extend(made.map(|(p, t)| (kind, p.at, p.angle_rad, *t)));
                            }
                            PullOn::Places(_) => {}
                        }
                    }
                }
                Plan::Cover { targets, .. } => {
                    let logs = || log.covers.iter().filter(|l| targets[l.target].piece == piece.id);
                    let dabs = logs().flat_map(|l| &l.dabs.0);
                    match work {
                        Work::Full => view.dabs.extend(dabs.map(|d| (kind, d.at, d.pressure))),
                        Work::Glue => {
                            view.dabs.extend(dabs.map(|d| (StepKind::Glue, d.at, d.pressure)));
                        }
                        // The leather is dry when the step is complete.
                        Work::Wet if self.step().is_some_and(|s| s.id == step.id) => {
                            view.wet.extend(dabs.map(|d| (d.at, d.pressure)));
                        }
                        Work::Wet => {}
                        Work::Ground => {
                            view.carving.ground.extend(dabs.map(|d| (d.at, GROUND_REACH_MM)));
                        }
                        _ => view.pressed.extend(dabs.map(|d| (kind, d.at, d.pressure))),
                    }
                    view.bubbles.extend(logs().flat_map(|l| targets[l.target].bubbles(l)));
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
        match &*plan {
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
                let n = log.pulls.len() - start;
                let seam = match &rows[row].on {
                    PullOn::Seam(seam) => seam,
                    PullOn::Places(places) => return places.get(n).cloned(),
                };
                let holes = self.seam_holes(seam, 0);
                let back = self.step()?.action.kind() == StepKind::SecureThread;
                let (a, b) = stitch_ends(back, n, holes.len())?;
                let (a, b) = (holes.get(a)?.at, holes.get(b)?.at);
                let angle_rad = (b.y - a.y).atan2(b.x - a.x);
                Some(HitTarget { piece: rows[row].piece.clone(), at: b, angle_rad })
            }
            Plan::Place(_) | Plan::Design { .. } | Plan::Cover { .. } => None,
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

    /// The real holes of a seam, on the piece that holds this line of it. A seam that needs no
    /// holes before the stitch gives the exact places.
    pub(crate) fn seam_holes(&self, seam: &str, line: usize) -> Vec<Hole> {
        let job = self.job();
        let Some(data) = job.seam(seam) else { return Vec::new() };
        for ((step, part), log) in units(&job).zip(&self.log).filter(|(_, log)| !log.is_empty()) {
            let Action::PunchSeam { seams } = &step.action else { continue };
            if !seams.iter().any(|s| s == seam) {
                continue;
            }
            let plan = self.plan_of(step, part);
            let (lines, rows) = (open_lines(&job, step, seams).unwrap_or_default(), plan.rows());
            let row = |line| lines.iter().position(|l| l.seam == seam && l.line == line);
            // One hit goes through all edges that lie on each other.
            let Some(at) = row(line).or_else(|| row(0)) else { continue };
            let start: usize = rows[..at].iter().sum();
            let holes = log.hits.0.iter().skip(start).take(rows[at]);
            let holes =
                holes.map(|h| Hole { at: h.at, angle_rad: h.angle_rad, open: open(h.force) });
            if row(line).is_some() {
                return holes.collect();
            }
            let moved = |(i, h): (usize, Hole)| through(&job, data, line, i, &h);
            return holes.enumerate().filter_map(moved).collect();
        }
        let free = data.kind == StitchKind::Running;
        if free { exact_holes(&job, data, line) } else { Vec::new() }
    }

    fn holes_on(&self, seam: &str, piece: &Piece) -> Vec<Hole> {
        let job = self.job();
        let Some(data) = job.seam(seam) else { return Vec::new() };
        let mut holes = Vec::new();
        for line in lines_on(data, piece) {
            let from = line_piece(&data.lines[line]);
            let on_line = self.seam_holes(seam, line);
            holes.extend(on_line.iter().filter_map(to_layer(&job, data, from, piece)));
        }
        if self.is_on_two_sides(data, piece) {
            holes.extend(holes.clone().iter().map(|h| Hole {
                at: other_side(h.at),
                angle_rad: std::f32::consts::PI - h.angle_rad,
                ..*h
            }));
        }
        holes
    }

    /// The stitches of one row on a piece. Each pull is one stitch.
    fn stitches_on(
        &self,
        seam: &str,
        piece: &Piece,
        pulls: &[f32],
        back: bool,
    ) -> Vec<(Point, Point, f32)> {
        let job = self.job();
        let Some(data) = job.seam(seam) else { return Vec::new() };
        let over_edge =
            matches!(data.kind, StitchKind::Whip | StitchKind::Cross | StitchKind::Lace);
        let mut stitches = Vec::new();
        for line in lines_on(data, piece) {
            let from = line_piece(&data.lines[line]);
            let holes = self.seam_holes(seam, line);
            let on_piece = holes.iter().map(to_layer(&job, data, from, piece));
            let on_piece: Vec<_> = on_piece.map(|hole| Some(hole?.at)).collect();
            for (i, tension) in pulls.iter().enumerate() {
                let Some((a, b)) = stitch_ends(back, i, holes.len()) else { break };
                let (Some(a), Some(b)) = (on_piece[a], on_piece[b]) else { continue };
                let edge = || nearest_edge(&job, &piece.id, a.lerp(b, 0.5));
                match over_edge.then(edge).flatten() {
                    Some(edge) => stitches.extend([(a, edge, *tension), (edge, b, *tension)]),
                    None => stitches.push((a, b, *tension)),
                }
            }
        }
        if self.is_on_two_sides(data, piece) {
            let other = |s: &(Point, Point, f32)| (other_side(s.0), other_side(s.1), s.2);
            // The last stitch stays the last one.
            let copy: Vec<_> = stitches.iter().map(other).collect();
            stitches.splice(0..0, copy);
        }
        stitches
    }

    /// A seam between a mirrored piece and a single piece is on the two sides of the single piece.
    fn is_on_two_sides(&self, seam: &Seam, piece: &Piece) -> bool {
        let job = self.job();
        let mirrored = |line| job.piece(line_piece(line)).is_some_and(|p| p.mirrored_copy);
        !piece.mirrored_copy && seam.lines.iter().any(mirrored)
    }
}

/// Moves a hole from the piece `from` with the line to another layer of the seam. The result is
/// `None` when the seam does not go through `piece` at this place.
fn to_layer(
    job: &Job,
    seam: &Seam,
    from: &str,
    piece: &Piece,
) -> impl Fn(&Hole) -> Option<Hole> + use<> {
    let is_own = from == piece.id;
    let is_layer = seam.layers.contains(&piece.id);
    let places = job.piece(from).and_then(|from| from.place).zip(piece.place);
    let outline = if is_layer { piece.outline.0.clone() } else { Vec::new() };
    move |hole| {
        if is_own {
            return Some(*hole);
        }
        let (from, to) = places.filter(|_| is_layer)?;
        let moved = |p: Point| to.from_base(from.to_base(p));
        let at = moved(hole.at);
        if !polygon_contains(&outline, at) {
            return None;
        }
        let (sin, cos) = hole.angle_rad.sin_cos();
        let ahead = moved(Point { x: hole.at.x + cos, y: hole.at.y + sin });
        let angle_rad = (ahead.y - at.y).atan2(ahead.x - at.x);
        Some(Hole { at, angle_rad, ..*hole })
    }
}

/// The lines of a seam that are on this piece. A layer below the lines gets all of them.
/// A piece that the seam does not touch gets none.
fn lines_on(seam: &Seam, piece: &Piece) -> Vec<usize> {
    let own = |i: &usize| line_piece(&seam.lines[*i]) == piece.id;
    let lines: Vec<usize> = (0..seam.lines.len()).filter(own).collect();
    let all = lines.is_empty() && seam.layers.contains(&piece.id);
    if all { (0..seam.lines.len()).collect() } else { lines }
}

fn other_side(p: Point) -> Point {
    Point { x: -p.x, y: p.y }
}

/// The holes where stitch `i` of a row starts and ends, for `n` holes. `back`: it goes back from
/// the last hole. The last hole of a closed seam meets the first one.
pub(crate) fn stitch_ends(back: bool, i: usize, n: usize) -> Option<(usize, usize)> {
    if back {
        (i + 1 < n).then(|| (n - 1 - i, n - 2 - i))
    } else {
        (i < n).then(|| (i, (i + 1) % n))
    }
}
