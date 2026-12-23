//! Seams that join two or more edges: which lines the player works on, and where the holes are on
//! the other pieces.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::from_ref;
use std::rc::Rc;

use leather_core::{Hole, Point, SLIT_SLANT_RAD, nearest_on_path};
use leather_data::{Action, HoleTarget, Job, Line, Seam, Step, Suits};

pub fn line_piece(line: &Line) -> &str {
    match line {
        Line::AlongEdge(l) => &l.piece,
        Line::Free(l) => &l.piece,
    }
}

/// One line of a seam.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeamLine {
    pub seam: String,
    pub line: usize,
}

/// The lines that the player marks and punches in this step. When the edges are already together,
/// the first line is sufficient: the tool goes through all of them.
/// The data never changes, so each step is calculated only one time.
pub fn open_lines(
    job: &Job<'static>,
    step: &'static Step,
    seams: &'static [String],
) -> Option<Rc<Vec<SeamLine>>> {
    type Lines = HashMap<(*const Suits, *const Step), Option<Rc<Vec<SeamLine>>>>;
    thread_local! {
        static LINES: RefCell<Lines> = RefCell::default();
    }
    let key = (from_ref(job.suits), from_ref(step));
    if let Some(lines) = LINES.with_borrow(|lines| lines.get(&key).cloned()) {
        return lines;
    }
    let lines = find_open_lines(job, step, seams).map(Rc::new);
    LINES.with_borrow_mut(|all| all.insert(key, lines.clone()));
    lines
}

fn find_open_lines(job: &Job<'static>, step: &Step, seams: &[String]) -> Option<Vec<SeamLine>> {
    let mut lines = Vec::new();
    for id in seams {
        let seam = job.seam(id)?;
        let open = |line: &usize| *line == 0 || !is_joined(job, step, seam, *line);
        let line = |line| SeamLine { seam: id.clone(), line };
        lines.extend((0..seam.lines.len()).filter(open).map(line));
    }
    Some(lines)
}

/// True when line `line` lies on the first line before `step` starts.
fn is_joined(job: &Job<'static>, step: &Step, seam: &Seam, line: usize) -> bool {
    let (a, b) = (line_piece(&seam.lines[0]), line_piece(&seam.lines[line]));
    let has = |pieces: &[String], id: &str| pieces.iter().any(|p| p == id);
    job.steps().take_while(|s| s.id != step.id).any(|before| match &before.action {
        Action::Fold { fold } => {
            a == b
                && job.folds().any(|f| f.id == *fold && f.piece == a && f.angle_deg.abs() > 170.0)
        }
        Action::Glue { join, .. } => a != b && has(join, a) && has(join, b),
        Action::JoinPanel { panel, to } => a != b && [a, b].iter().all(|p| p == panel || p == to),
        _ => false,
    })
}

/// An exact hole, and the side of the line where its nearest edge is.
type SidedHole = (HoleTarget, Option<f32>);

/// The exact holes of a line with their sides. The data never changes, so each line is calculated
/// only one time.
fn sided_holes(job: &Job<'static>, seam: &'static Seam, line: usize) -> Rc<Vec<SidedHole>> {
    type Lines = HashMap<(*const Suits, *const Seam, usize), Rc<Vec<SidedHole>>>;
    thread_local! {
        static LINES: RefCell<Lines> = RefCell::default();
    }
    let holes = || {
        let side = |hole: &HoleTarget| edge_side(job, line_piece(seam.lines.get(line)?), hole);
        Rc::new(job.holes(seam, line).into_iter().map(|h| (h, side(&h))).collect())
    };
    let key = (from_ref(job.suits), from_ref(seam), line);
    LINES.with_borrow_mut(|lines| lines.entry(key).or_insert_with(holes).clone())
}

/// Moves a hole from one line of a seam to another line, when one hit goes through the two.
/// The error of the player goes with it: near to the edge on one piece is near on the other.
pub fn through(
    job: &Job<'static>,
    seam: &'static Seam,
    to: usize,
    i: usize,
    hole: &Hole,
) -> Option<Hole> {
    let (a, a_side) = *sided_holes(job, seam, 0).get(i)?;
    let (b, b_side) = *sided_holes(job, seam, to).get(i)?;
    let turn = a_side? * b_side?;
    let (x, y) = (hole.at.x - a.at.x, hole.at.y - a.at.y);
    let (sin, cos) = a.angle_rad.sin_cos();
    let (along, across) = (x * cos + y * sin, turn * (y * cos - x * sin));
    let (sin, cos) = b.angle_rad.sin_cos();
    let at =
        Point { x: b.at.x + along * cos - across * sin, y: b.at.y + along * sin + across * cos };
    Some(Hole { at, angle_rad: b.angle_rad + turn * (hole.angle_rad - a.angle_rad), ..*hole })
}

/// 1.0 when the nearest edge is on the left of the line, -1.0 when it is on the right.
pub fn edge_side(job: &Job<'static>, piece: &str, hole: &HoleTarget) -> Option<f32> {
    let edge = nearest_edge(job, piece, hole.at)?;
    let (sin, cos) = hole.angle_rad.sin_cos();
    let left = (edge.y - hole.at.y) * cos - (edge.x - hole.at.x) * sin;
    Some(if left >= 0.0 { 1.0 } else { -1.0 })
}

/// The nearest place on the edge of a piece.
pub fn nearest_edge(job: &Job<'static>, piece: &str, p: Point) -> Option<Point> {
    let mut outline = job.piece(piece)?.outline.0.clone();
    outline.extend(outline.first().copied());
    Some(nearest_on_path(p, &outline)?.at)
}

/// The exact holes of one line, for a seam without holes before the stitch.
pub fn exact_holes(job: &Job<'static>, seam: &Seam, line: usize) -> Vec<Hole> {
    let hole =
        |h: HoleTarget| Hole { at: h.at, angle_rad: h.angle_rad + SLIT_SLANT_RAD, open: 0.0 };
    job.holes(seam, line).into_iter().map(hole).collect()
}
