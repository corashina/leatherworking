//! What the current step wants. It is read from the item only after a change.

use bevy::prelude::*;
use craft::ecs::Bench;
use craft::{HitTarget, ItemWork, OpenPlace, PathTarget, Straight, Target};
use leather_core::Point;
use leather_data::{Sheet, StepKind};

/// `None` when the bench is empty or the item is complete.
#[derive(Resource, Default)]
pub struct CurrentGoal(pub Option<Goal>);

#[derive(Clone)]
pub struct Goal {
    pub kind: StepKind,
    /// The item, the step with its part, and the piece. A new view comes when it changes.
    pub view: (String, String, Option<String>),
    pub piece: String,
    pub target: Target,
    /// The place where the work usually goes on.
    pub next: Option<HitTarget>,
    /// The same for an edge, a surface or a pattern: a place without work.
    pub open_spot: Option<Point>,
    /// All places on the piece where the next hit or pull can be.
    pub open: Vec<OpenPlace>,
    /// The places on the piece that have a hit.
    pub done: Vec<Point>,
    /// The straight lines and rows of the piece. A ruler can lie there.
    pub straights: Vec<Straight>,
    /// The parts of the lines without work.
    pub open_lines: Vec<Vec<Point>>,
    pub tool: Option<String>,
    /// The height of the leather's top.
    pub top_mm: f32,
    /// The shape of the piece to cut.
    pub outline: Vec<Point>,
    /// Only in the layout step.
    pub sheet: Option<Sheet>,
}

pub fn read_goal(bench: Option<Res<Bench>>, mut goal: ResMut<CurrentGoal>) {
    match bench {
        Some(bench) if bench.is_changed() => {
            let old = goal.0.take();
            goal.0 = Goal::read(&bench.0, old.as_ref());
        }
        Some(_) => {}
        None => {
            goal.0 = None;
        }
    }
}

impl Goal {
    /// `old` saves the search for a good sheet.
    pub fn read(work: &ItemWork, old: Option<&Goal>) -> Option<Self> {
        let step = work.step()?;
        let job = work.job();
        let piece = job.piece(work.active_piece()?)?;
        let target = work.target();
        let layout = matches!(target, Target::Layout { .. });
        let view_piece = (!layout).then(|| piece.id.clone());
        let item = format!("{} {}", work.item(), work.leather());
        let part = work.part()?.index;
        let view = (item, format!("{} {part}", step.id), view_piece);
        let sheet = layout.then(|| {
            let old = old.filter(|o| o.view == view).and_then(|o| o.sheet.clone());
            old.unwrap_or_else(|| work.sheet())
        });
        let open_spot = match &sheet {
            Some(sheet) => work.open_pattern(sheet),
            None => work.open_surface(),
        };
        let open = work.open_places();
        let done = match &target {
            Target::Hits(hits) => {
                let mut left = open.iter().map(|open| open.place).peekable();
                let is_done = |(i, hit): (usize, &HitTarget)| {
                    let is_open = left.next_if_eq(&i).is_some();
                    (!is_open && hit.piece == piece.id).then_some(hit.at)
                };
                hits.iter().enumerate().filter_map(is_done).collect()
            }
            _ => Vec::new(),
        };
        Some(Self {
            kind: step.action.kind(),
            view,
            piece: piece.id.clone(),
            straights: target.straights(step.action.kind(), &piece.id),
            target,
            open_lines: work.open_lines(),
            next: work.next_place(),
            open_spot,
            open,
            done,
            tool: work.tool().map(str::to_string),
            top_mm: job.thickness_mm(piece),
            outline: job.cut_outline(piece).to_vec(),
            sheet,
        })
    }

    /// The place that the view must show.
    pub fn place(&self) -> Option<HitTarget> {
        let spot = || {
            let at = self.open_spot?;
            Some(HitTarget { piece: self.piece.clone(), at, angle_rad: 0.0 })
        };
        self.next.clone().or_else(spot)
    }

    /// The open place that is nearest to `p`, the place of the tool there, and the distance.
    pub fn nearest_open(&self, p: Point) -> Option<(&OpenPlace, Point, f32)> {
        /// Two stitches meet in a hole. The one that ends there comes first.
        const OTHER_MM: f32 = 1.0;
        let places = self.open.iter().flat_map(|open| {
            let end = (open, open.target.at, open.target.at.distance(p));
            let start = open.other.map(|at| (open, at, at.distance(p) + OTHER_MM));
            [Some(end), start].into_iter().flatten()
        });
        places.min_by(|a, b| a.2.total_cmp(&b.2)).map(|(open, at, _)| (open, at, at.distance(p)))
    }

    /// The lines of the active piece.
    pub fn paths(&self) -> impl Iterator<Item = &PathTarget> {
        let paths = match &self.target {
            Target::Paths(paths) | Target::Edge(paths) => &paths[..],
            _ => &[],
        };
        paths.iter().filter(|p| p.piece == self.piece)
    }

    /// Half of the sheet's size. The sheet lies at the centre of the bench.
    pub fn half_sheet(&self) -> Point {
        self.sheet
            .as_ref()
            .map_or(Point::default(), |s| Point { x: s.width_mm / 2.0, y: s.height_mm / 2.0 })
    }

    /// The part of the bench that has the work: its lowest and its highest corner, in mm.
    pub fn work_area(&self) -> (Vec2, Vec2) {
        match &self.target {
            Target::Paths(_) | Target::Edge(_) => area(self.paths().flat_map(|p| &p.path)),
            Target::Hits(hits) => {
                area(hits.iter().filter(|h| h.piece == self.piece).map(|h| &h.at))
            }
            Target::Press { line, .. } => area(line),
            Target::Pulls { places, .. } => area(places.iter().map(|p| &p.at)),
            Target::Design { space, .. } => {
                let (low, high) = space.corners();
                area(&[low, high])
            }
            Target::Ground { ground, .. } => area(&ground.outline),
            // Only the damp part of the leather is important.
            Target::Area { outline, .. } if self.kind == StepKind::Decorate => area(outline),
            Target::Layout { .. }
            | Target::Stitches { .. }
            | Target::Area { .. }
            | Target::PressArea { .. } => self.full_area(),
        }
    }

    /// The full piece, or the full sheet.
    pub fn full_area(&self) -> (Vec2, Vec2) {
        if self.sheet.is_some() {
            let half = self.half_sheet();
            let half = Vec2::new(half.x, half.y);
            return (-half, half);
        }
        area(&self.outline)
    }
}

fn area<'a>(points: impl IntoIterator<Item = &'a Point>) -> (Vec2, Vec2) {
    let points = points.into_iter().map(|p| Vec2::new(p.x, p.y));
    let (low, high) =
        points.fold((Vec2::MAX, Vec2::MIN), |(low, high), p| (low.min(p), high.max(p)));
    if low.x > high.x { (Vec2::ZERO, Vec2::ZERO) } else { (low, high) }
}
