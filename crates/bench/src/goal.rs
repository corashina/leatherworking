//! What the current step wants. It is read from the item only after a change.

use bevy::prelude::*;
use craft::ecs::Bench;
use craft::{HitTarget, ItemWork, PathTarget, Target};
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
    pub next: Option<HitTarget>,
    /// The hit before `next` on the same piece.
    pub last_hit: Option<Point>,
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
        let next = work.next_place();
        let last_hit = match (&target, &next) {
            (Target::Hits(hits), Some(next)) => {
                let i = hits.iter().position(|h| h == next).unwrap_or(0);
                i.checked_sub(1).map(|i| &hits[i]).filter(|h| h.piece == next.piece).map(|h| h.at)
            }
            _ => None,
        };
        Some(Self {
            kind: step.action.kind(),
            view,
            piece: piece.id.clone(),
            target,
            next,
            last_hit,
            tool: work.tool().map(str::to_string),
            top_mm: job.thickness_mm(piece),
            outline: job.cut_outline(piece).to_vec(),
            sheet,
        })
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
