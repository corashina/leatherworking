//! Turns a step of the item data into exact targets.

use leather_core::{Point, SLIT_SLANT_RAD};
use leather_data::{Action, EdgeSpan, Fitting, Job, Line, StampWhat, Step};

use crate::target::{HitTarget, PathTarget};

/// All targets of one step.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Place(Vec<String>),
    Follow(Vec<PathTarget>),
    /// `rows` holds the number of hits in each row.
    Hit {
        hits: Vec<HitTarget>,
        rows: Vec<usize>,
        tool: HitTool,
    },
    Pull(Vec<PullRow>),
    Cover {
        targets: Vec<CoverTarget>,
        coats: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitTool {
    /// It makes a hole. The angle is important.
    Slit,
    /// It makes a hole. The angle is not important.
    Round,
    /// It makes no hole. The angle is important.
    Letter,
    /// It makes no hole. The angle is not important.
    Setter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PullRow {
    pub seam: String,
    pub piece: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoverTarget {
    pub piece: String,
    /// A line, or a closed outline for `Shape::Area`.
    pub path: Vec<Point>,
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Edge,
    Area,
    Fold,
}

impl Plan {
    /// `None` when this version of the game cannot do the step.
    pub fn new(job: &Job<'static>, step: &Step, initials: &str) -> Option<Self> {
        Some(match &step.action {
            Action::ChooseLeather { pieces } => Self::Place(pieces.clone()),
            Action::Mark { pieces } | Action::Cut { pieces } => {
                Self::Follow(outlines(job, pieces)?)
            }
            Action::Skive { edges, .. } | Action::Bevel { edges } => {
                Self::Follow(spans(job, edges)?.collect())
            }
            Action::MarkStitchLine { seams } => {
                let line = |id: &String| {
                    let line = seam_line(job, id)?;
                    Some(PathTarget::new(line_piece(line), job.line(line)?))
                };
                Self::Follow(seams.iter().map(line).collect::<Option<_>>()?)
            }
            Action::PunchSeam { seams } => {
                let mut rows = Vec::new();
                let mut hits = Vec::new();
                for id in seams {
                    let piece = line_piece(seam_line(job, id)?);
                    let holes = job.holes(job.seam(id)?, 0);
                    rows.push(holes.len());
                    hits.extend(holes.iter().map(|h| HitTarget {
                        piece: piece.into(),
                        at: h.at,
                        angle_rad: h.angle_rad + SLIT_SLANT_RAD,
                    }));
                }
                Self::Hit { hits, rows, tool: HitTool::Slit }
            }
            Action::PunchRound { holes } => {
                let hits = holes.iter().map(|h| round_hole(job, h)).collect::<Option<Vec<_>>>()?;
                Self::Hit { rows: vec![hits.len()], hits, tool: HitTool::Round }
            }
            Action::Stamp { piece, at, area_mm, what, turn_deg } => {
                let hits = letters(piece, *at, area_mm[0], *turn_deg, *what, initials);
                Self::Hit { rows: vec![hits.len()], hits, tool: HitTool::Letter }
            }
            // A fitting without a hole, such as a ring, needs no hit.
            Action::SetHardware { fittings } => {
                let hits = fittings
                    .iter()
                    .filter_map(|id| job.fittings().find(|f| f.id == *id))
                    .filter_map(|f: &Fitting| f.holes.first())
                    .map(|h| round_hole(job, h))
                    .collect::<Option<Vec<_>>>()?;
                Self::Hit { rows: vec![hits.len()], hits, tool: HitTool::Setter }
            }
            Action::Stitch { seams } => pulls(job, seams, None)?,
            Action::SecureThread { seams, back_stitches } => {
                pulls(job, seams, Some(usize::from(*back_stitches)))?
            }
            Action::Dye { pieces, coats } => {
                let area = |id: &String| {
                    Some(CoverTarget {
                        piece: id.clone(),
                        path: job.cut_outline(job.piece(id)?).to_vec(),
                        shape: Shape::Area,
                    })
                };
                let targets = pieces.iter().map(area).collect::<Option<_>>()?;
                Self::Cover { targets, coats: usize::from(*coats) }
            }
            Action::Glue { edges, .. } | Action::Sand { edges } => edge_cover(job, edges, 1)?,
            Action::FinishEdge { edges, coats, .. } => edge_cover(job, edges, *coats)?,
            Action::Fold { fold } => {
                let fold = job.folds().find(|f| f.id == *fold)?;
                let path = fold.line.map(point).to_vec();
                let target = CoverTarget { piece: fold.piece.clone(), path, shape: Shape::Fold };
                Self::Cover { targets: vec![target], coats: 1 }
            }
            Action::AddLining { .. }
            | Action::SetZip { .. }
            | Action::JoinPanel { .. }
            | Action::WetForm { .. }
            | Action::Braid { .. }
            | Action::TurnOut { .. }
            | Action::LastShape { .. } => return None,
        })
    }

    /// The number of pieces of work in each row. Only for `Hit` and `Pull`.
    pub fn rows(&self) -> Vec<usize> {
        match self {
            Self::Hit { rows, .. } => rows.clone(),
            Self::Pull(rows) => rows.iter().map(|r| r.count).collect(),
            _ => Vec::new(),
        }
    }

    /// The row that holds number `n`: its index, its first number and its length.
    pub fn row_of(&self, n: usize) -> Option<(usize, usize, usize)> {
        let mut start = 0;
        for (i, count) in self.rows().into_iter().enumerate() {
            if n < start + count {
                return Some((i, start, count));
            }
            start += count;
        }
        None
    }
}

fn point([x, y]: [f32; 2]) -> Point {
    Point { x, y }
}

fn line_piece(line: &Line) -> &str {
    match line {
        Line::AlongEdge(l) => &l.piece,
        Line::Free(l) => &l.piece,
    }
}

/// The line of a flat seam. A seam that joins two edges is not possible yet.
fn seam_line(job: &Job<'static>, seam: &str) -> Option<&'static Line> {
    match &job.seam(seam)?.lines[..] {
        [line] => Some(line),
        _ => None,
    }
}

/// The piece that holds the line of a seam.
pub fn seam_piece(job: &Job<'static>, seam: &str) -> Option<&'static str> {
    seam_line(job, seam).map(line_piece)
}

fn outlines(job: &Job<'static>, pieces: &[String]) -> Option<Vec<PathTarget>> {
    let mut paths = Vec::new();
    for id in pieces {
        // A mirrored copy is not possible yet.
        let piece = job.piece(id).filter(|p| !p.mirrored_copy)?;
        paths.extend(job.cut_strokes(piece).into_iter().map(|path| PathTarget::new(id, path)));
        for cutout in &piece.cutouts {
            let mut path = cutout.points();
            path.extend(path.first().copied());
            paths.push(PathTarget::new(id, path));
        }
    }
    Some(paths)
}

fn spans(job: &Job<'static>, edges: &[EdgeSpan]) -> Option<impl Iterator<Item = PathTarget>> {
    let paths = edges.iter().map(|e| Some(PathTarget::new(&e.piece, job.edge(e)?)));
    paths.collect::<Option<Vec<_>>>().map(Vec::into_iter)
}

fn edge_cover(job: &Job<'static>, edges: &[EdgeSpan], coats: u8) -> Option<Plan> {
    let target = |p: PathTarget| CoverTarget { piece: p.piece, path: p.path, shape: Shape::Edge };
    Some(Plan::Cover { targets: spans(job, edges)?.map(target).collect(), coats: coats.into() })
}

/// `piece.hole` as a target.
fn round_hole(job: &Job<'static>, name: &str) -> Option<HitTarget> {
    let (piece, hole) = name.split_once('.')?;
    let hole = job.piece(piece)?.holes.iter().find(|h| h.id == hole)?;
    Some(HitTarget { piece: piece.into(), at: point(hole.at), angle_rad: 0.0 })
}

/// One hit for each letter, from left to right.
fn letters(
    piece: &str,
    at: [f32; 2],
    width: f32,
    turn_deg: f32,
    what: StampWhat,
    initials: &str,
) -> Vec<HitTarget> {
    let count = if what == StampWhat::Initials { initials.chars().count() } else { 1 };
    let angle_rad = turn_deg.to_radians();
    let hit = |i: usize| {
        let along = (i as f32 - (count as f32 - 1.0) / 2.0) * width / 3.0;
        let at = Point { x: at[0] + along * angle_rad.cos(), y: at[1] + along * angle_rad.sin() };
        HitTarget { piece: piece.into(), at, angle_rad }
    };
    (0..count).map(hit).collect()
}

/// One stitch goes from each hole to the next, or `count` stitches for each seam.
fn pulls(job: &Job<'static>, seams: &[String], count: Option<usize>) -> Option<Plan> {
    let row = |id: &String| {
        let holes = job.hole_count(job.seam(id)?);
        let closed = PathTarget::new("", job.line(seam_line(job, id)?)?).closed;
        let all = if closed { holes } else { holes - 1 };
        let piece = seam_piece(job, id)?.into();
        Some(PullRow { seam: id.clone(), piece, count: count.unwrap_or(all) })
    };
    Some(Plan::Pull(seams.iter().map(row).collect::<Option<_>>()?))
}
