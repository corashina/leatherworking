//! Turns a step of the item data into exact targets.

use std::cell::OnceCell;

use leather_core::{Point, SLIT_SLANT_RAD};
use leather_data::shape::bounds;
use leather_data::{Action, EdgeSpan, Fitting, Ground, Job, Space, StampWhat, Step};

use crate::beside::measure_space;
use crate::carve;
use crate::later;
use crate::log::PlaceLog;
use crate::parts::{Work, parts};
use crate::seam::{line_piece, open_lines};
use crate::target::{HitTarget, PathTarget};

/// All targets of one part of a step.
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
    Design {
        piece: String,
        space: Space,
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
    /// It makes no hole. The angle is not important. Also a clip, and a corner that is pushed out.
    Setter,
    /// It makes no hole. The angle is important, and the player can finish the row.
    Pattern,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PullRow {
    pub on: PullOn,
    pub piece: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PullOn {
    /// The stitches of this seam.
    Seam(String),
    /// These places: a braid, or an edge on a boot last.
    Places(Vec<HitTarget>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoverTarget {
    pub piece: String,
    /// A line, or a closed outline for a surface.
    pub path: Vec<Point>,
    pub shape: Shape,
    /// Only for `Shape::Ground`. `path` is its outline.
    pub ground: Option<Ground>,
    /// The tested places. See `CoverTarget::samples`.
    samples: OnceCell<Vec<Point>>,
}

impl CoverTarget {
    pub fn new(piece: &str, path: Vec<Point>, shape: Shape) -> Self {
        Self { piece: piece.into(), path, shape, ground: None, samples: OnceCell::new() }
    }

    pub fn ground(piece: &str, ground: Ground) -> Self {
        let mut target = Self::new(piece, ground.outline.clone(), Shape::Ground);
        target.ground = Some(ground);
        target
    }

    /// Equal places on the target. The player must cover them.
    pub fn samples(&self) -> &[Point] {
        self.samples.get_or_init(|| self.find_samples())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Edge,
    Area,
    Fold,
    /// A surface that the player presses.
    Form,
    /// The same, but air stays inside when the player does not start at the centre.
    Lining,
    /// The ground around a picture.
    Ground,
}

impl Shape {
    /// The player presses it. False: a brush or a stick covers it.
    pub fn is_press(self) -> bool {
        matches!(self, Self::Fold | Self::Form | Self::Lining)
    }

    pub fn is_surface(self) -> bool {
        matches!(self, Self::Area | Self::Form | Self::Lining | Self::Ground)
    }
}

impl Plan {
    /// `None` when this version of the game cannot do the step.
    pub fn new(
        job: &Job<'static>,
        step: &'static Step,
        part: usize,
        initials: &str,
        laid: Option<&PlaceLog>,
    ) -> Option<Self> {
        let work = parts(step).get(part)?.work;
        Some(match &step.action {
            Action::ChooseLeather { pieces } => Self::Place(pieces.clone()),
            Action::Mark { pieces } | Action::Cut { pieces } => {
                Self::Follow(outlines(job, pieces)?)
            }
            Action::Skive { edges, .. } | Action::Bevel { edges } => {
                Self::Follow(spans(job, edges)?.collect())
            }
            Action::MarkStitchLine { seams } => {
                let mut paths = Vec::new();
                for row in open_lines(job, step, seams)?.iter() {
                    let line = &job.seam(&row.seam)?.lines[row.line];
                    paths.push(PathTarget::new(line_piece(line), job.line(line)?));
                }
                Self::Follow(paths)
            }
            Action::PunchSeam { seams } => {
                let mut rows = Vec::new();
                let mut hits = Vec::new();
                for row in open_lines(job, step, seams)?.iter() {
                    let seam = job.seam(&row.seam)?;
                    let piece = line_piece(&seam.lines[row.line]);
                    let holes = job.holes(seam, row.line);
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
            Action::Stamp { piece, at, area_mm, what: StampWhat::Initials, turn_deg } => {
                let hits = letters(piece, *at, area_mm[0], *turn_deg, initials);
                Self::Hit { rows: vec![hits.len()], hits, tool: HitTool::Letter }
            }
            // A ring beside a rivet needs no hit. If no part has a hole, the player puts each part on.
            Action::SetHardware { fittings } => {
                let parts: Vec<&Fitting> =
                    fittings.iter().filter_map(|id| job.fittings().find(|f| f.id == *id)).collect();
                // The player pulls a lace through each of its holes.
                let own = |f: &&Fitting| {
                    let is_lace = f.hardware.starts_with("leather_lace");
                    let count = if is_lace { f.holes.len() } else { 1 };
                    f.holes[..count.min(f.holes.len())].to_vec()
                };
                let all: Vec<String> = parts.iter().flat_map(own).collect();
                let holes = all.iter();
                let mut hits =
                    holes.map(|h| round_hole(job, h)).collect::<Option<Vec<HitTarget>>>()?;
                if hits.is_empty() {
                    hits = parts.iter().filter_map(|f| part_place(f)).collect();
                }
                Self::Hit { rows: vec![hits.len()], hits, tool: HitTool::Setter }
            }
            Action::Stitch { seams } => pulls(job, seams, None)?,
            Action::SecureThread { seams, back_stitches } => {
                pulls(job, seams, Some(usize::from(*back_stitches)))?
            }
            Action::Dye { pieces, coats } => {
                surfaces(job, pieces, Shape::Area, usize::from(*coats))?
            }
            Action::Glue { edges, .. } | Action::Sand { edges } => edge_cover(job, edges, 1)?,
            Action::FinishEdge { edges, coats, .. } => edge_cover(job, edges, *coats)?,
            Action::Fold { fold } => {
                let fold = job.folds().find(|f| f.id == *fold)?;
                let path = fold.line.map(point).to_vec();
                let target = CoverTarget::new(&fold.piece, path, Shape::Fold);
                Self::Cover { targets: vec![target], coats: 1 }
            }
            Action::AddLining { piece, lining, .. } => match work {
                Work::Glue => surfaces(job, &[piece], Shape::Area, 1)?,
                _ => surfaces(job, &[lining], Shape::Lining, 1)?,
            },
            Action::SetZip { fitting, pieces } => {
                let edges = later::zip_edges(job, fitting, pieces)?;
                if work == Work::Glue { cover_lines(edges) } else { Self::Follow(edges) }
            }
            Action::JoinPanel { to, .. } => {
                let lines = later::panel_lines(job, step, to)?;
                if work == Work::Glue { cover_lines(lines) } else { holds(later::clips(&lines)) }
            }
            Action::WetForm { pieces, .. } => {
                let shape = if work == Work::Wet { Shape::Area } else { Shape::Form };
                if let Some((piece, path)) = later::braid_area(job, pieces) {
                    let targets = vec![CoverTarget::new(&piece, path, shape)];
                    return Some(Plan::Cover { targets, coats: 1 });
                }
                surfaces(job, pieces, shape, 1)?
            }
            Action::Braid { pieces, strands, .. } => {
                let places = later::crossings(job, pieces, *strands)?;
                Self::Pull(vec![place_row(places)?])
            }
            Action::TurnOut { pieces } => {
                let corners = pieces.iter().map(|id| later::corners(job, id));
                let corners: Vec<_> = corners.collect::<Option<Vec<_>>>()?.concat();
                (!corners.is_empty()).then(|| holds(corners))?
            }
            Action::LastShape { pieces } => {
                if work == Work::Wet {
                    return surfaces(job, pieces, Shape::Area, 1);
                }
                let lines = pieces.iter().map(|id| later::lasting_line(job, step, id));
                let lines = lines.collect::<Option<Vec<_>>>()?;
                let places = lines.iter().map(|line| later::lasting_places(job, line));
                match work {
                    Work::Last => Self::Pull(places.map(place_row).collect::<Option<_>>()?),
                    Work::Flatten => holds(places.flatten().collect()),
                    // Glue, and the edge that goes out.
                    _ => cover_lines(lines),
                }
            }
            Action::Decorate { .. } => carve::plan(job, step, work, laid)?,
        })
    }

    /// True for a part that the selected design does not have.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Place(pieces) => pieces.is_empty(),
            Self::Follow(paths) => paths.is_empty(),
            Self::Hit { hits, .. } => hits.is_empty(),
            Self::Pull(rows) => rows.is_empty(),
            Self::Cover { targets, .. } => targets.is_empty(),
            Self::Design { .. } => false,
        }
    }

    /// The number of pieces of work in each row. Only for `Hit` and `Pull`.
    pub fn rows(&self) -> Vec<usize> {
        match self {
            Self::Hit { rows, .. } => rows.clone(),
            Self::Pull(rows) => rows.iter().map(|r| r.count).collect(),
            _ => Vec::new(),
        }
    }

    /// The number of hits or pulls.
    pub fn count(&self) -> usize {
        match self {
            Self::Hit { hits, .. } => hits.len(),
            Self::Pull(rows) => rows.iter().map(|r| r.count).sum(),
            _ => 0,
        }
    }

    /// The piece of hit or pull `n`.
    pub fn piece_of(&self, n: usize) -> Option<&str> {
        match self {
            Self::Hit { hits, .. } => hits.get(n).map(|h| h.piece.as_str()),
            Self::Pull(rows) => self.row_of(n).map(|row| rows[row.0].piece.as_str()),
            _ => None,
        }
    }

    /// The row that holds number `n`: its index, its first number and its length.
    pub fn row_of(&self, n: usize) -> Option<(usize, usize, usize)> {
        let mut start = 0;
        let mut rows = 0..;
        let mut find = |count: usize| {
            let (row, first) = (rows.next()?, start);
            start += count;
            (n < start).then_some((row, first, count))
        };
        match self {
            Self::Hit { rows, .. } => rows.iter().find_map(|count| find(*count)),
            Self::Pull(rows) => rows.iter().find_map(|row| find(row.count)),
            _ => None,
        }
    }
}

fn point([x, y]: [f32; 2]) -> Point {
    Point { x, y }
}

fn outlines(job: &Job<'static>, pieces: &[String]) -> Option<Vec<PathTarget>> {
    let mut paths = Vec::new();
    for id in pieces {
        // The player makes one side. The game repeats the same work on a mirrored copy.
        let piece = job.piece(id)?;
        paths.extend(job.cut_strokes(piece).into_iter().map(|path| PathTarget::new(id, path)));
        for cutout in &piece.cutouts {
            let mut path = cutout.points();
            path.extend(path.first().copied());
            paths.push(PathTarget::new(id, path));
        }
    }
    measure_space(&mut paths);
    Some(paths)
}

fn spans(job: &Job<'static>, edges: &[EdgeSpan]) -> Option<impl Iterator<Item = PathTarget>> {
    let paths = edges.iter().map(|e| Some(PathTarget::new(&e.piece, job.edge(e)?)));
    paths.collect::<Option<Vec<_>>>().map(Vec::into_iter)
}

fn edge_cover(job: &Job<'static>, edges: &[EdgeSpan], coats: u8) -> Option<Plan> {
    let targets = spans(job, edges)?.map(edge_target).collect();
    Some(Plan::Cover { targets, coats: coats.into() })
}

fn edge_target(p: PathTarget) -> CoverTarget {
    CoverTarget::new(&p.piece, p.path, Shape::Edge)
}

fn cover_lines(lines: Vec<PathTarget>) -> Plan {
    Plan::Cover { targets: lines.into_iter().map(edge_target).collect(), coats: 1 }
}

fn surfaces(
    job: &Job<'static>,
    pieces: &[impl AsRef<str>],
    shape: Shape,
    coats: usize,
) -> Option<Plan> {
    let target = |id: &str| {
        let path = job.cut_outline(job.piece(id)?).to_vec();
        Some(CoverTarget::new(id, path, shape))
    };
    let targets = pieces.iter().map(|id| target(id.as_ref())).collect::<Option<_>>()?;
    Some(Plan::Cover { targets, coats })
}

/// Places that the player presses or hits. They get no hole.
fn holds(hits: Vec<HitTarget>) -> Plan {
    Plan::Hit { rows: vec![hits.len()], hits, tool: HitTool::Setter }
}

fn place_row(places: Vec<HitTarget>) -> Option<PullRow> {
    let (piece, count) = (places.first()?.piece.clone(), places.len());
    Some(PullRow { on: PullOn::Places(places), piece, count })
}

/// `piece.hole` as a target.
fn round_hole(job: &Job<'static>, name: &str) -> Option<HitTarget> {
    let (piece, hole) = name.split_once('.')?;
    let hole = job.piece(piece)?.holes.iter().find(|h| h.id == hole)?;
    Some(HitTarget { piece: piece.into(), at: point(hole.at), angle_rad: 0.0 })
}

/// The place of a part that needs no hole.
fn part_place(fitting: &Fitting) -> Option<HitTarget> {
    let (piece, at) = (fitting.on.clone()?, point(fitting.at?));
    Some(HitTarget { piece, at, angle_rad: 0.0 })
}

/// One hit for each letter, from left to right.
fn letters(piece: &str, at: [f32; 2], width: f32, turn_deg: f32, initials: &str) -> Vec<HitTarget> {
    let count = initials.chars().count();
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
        let seam = job.seam(id)?;
        let line = seam.lines.first()?;
        let holes = job.hole_count(seam);
        let closed = PathTarget::new("", job.line(line)?).closed;
        let all = if closed { holes } else { holes - 1 };
        // A very short seam has not sufficient holes for all back stitches.
        let count = count.map_or(all, |count| count.min(holes - 1));
        Some(PullRow { on: PullOn::Seam(id.clone()), piece: line_piece(line).into(), count })
    };
    Some(Plan::Pull(seams.iter().map(row).collect::<Option<_>>()?))
}

/// The radius of the tool on a surface. A large piece gets a larger brush, so it does not need
/// hundreds of strokes.
pub fn surface_reach_mm(outline: &[Point]) -> f32 {
    let (low, high) = bounds(outline);
    ((high.x - low.x).min(high.y - low.y) / 10.0).clamp(10.0, 30.0)
}
