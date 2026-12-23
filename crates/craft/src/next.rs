//! Where the work can go on. The player selects the place: `next_place` is only the usual one.

use leather_core::{Point, angle_along, path_length, point_along};
use leather_data::{Sheet, StepKind};

use crate::follow::{Stroke, cut_out, gaps};
use crate::hide::overlap;
use crate::log::PlaceLog;
use crate::plan::{HitTool, Plan, PullOn, PullRow};
use crate::target::{HitTarget, OpenPlace};
use crate::view::stitch_ends;
use crate::work::ItemWork;

/// The direction of a line is read this far from a place.
const AHEAD_MM: f32 = 0.05;

impl ItemWork {
    /// The number of the next hit or pull: the place that the player selected, or the one beside the
    /// last place, in the same direction.
    pub(crate) fn next_index(&self) -> Option<usize> {
        let (plan, log) = (self.plan()?, self.current());
        let done = log.at_targets(plan.count());
        let is_open = |n: &usize| done.get(*n).is_some_and(Option::is_none);
        if let Some(chosen) = self.hand.chosen.filter(is_open) {
            return Some(chosen);
        }
        let piece = self.active_piece()?;
        let is_open = |n: &usize| is_open(n) && plan.piece_of(*n) == Some(piece);
        let beside = log.targets().next_back().and_then(|n| {
            let (_, start, count) = plan.row_of(n)?;
            let (mut ahead, mut behind) = (n + 1..start + count, (start..n).rev());
            // Beside a place with work, the player goes away from it.
            let goes_back = n > start && is_open(&(n - 1));
            if goes_back && n + 1 < start + count && !is_open(&(n + 1)) {
                behind.find(is_open).or_else(|| ahead.find(is_open))
            } else {
                ahead.find(is_open).or_else(|| behind.find(is_open))
            }
        });
        beside.or_else(|| (0..done.len()).find(is_open))
    }

    /// The usual next hit.
    pub fn next_hit(&self) -> Option<HitTarget> {
        let Plan::Hit { hits, .. } = &*self.plan()? else { return None };
        hits.get(self.next_index()?).cloned()
    }

    /// The number of the letter that the player stamps next.
    pub fn next_letter(&self) -> Option<usize> {
        let plan = self.plan()?;
        matches!(&*plan, Plan::Hit { tool: HitTool::Letter, .. }).then(|| self.next_index())?
    }

    /// All places on the active piece where the next hit or pull can be. Empty for the other steps.
    pub fn open_places(&self) -> Vec<OpenPlace> {
        let (Some(plan), Some(piece)) = (self.plan(), self.active_piece()) else {
            return Vec::new();
        };
        let done = self.current().at_targets(plan.count());
        let on_piece = |n: usize, target: &HitTarget| {
            let open = done[n].is_none() && target.piece == piece;
            open.then(|| OpenPlace { place: n, target: target.clone(), other: None })
        };
        match &*plan {
            Plan::Hit { hits, .. } => {
                hits.iter().enumerate().filter_map(|(n, hit)| on_piece(n, hit)).collect()
            }
            Plan::Pull(rows) => {
                // A strand of a braid goes over the one before it.
                let only = if self.is_in_order() { self.next_index() } else { None };
                let mut open = Vec::new();
                let mut start = 0;
                for row in rows {
                    if row.piece == piece {
                        open.extend(self.open_in(row, start, &done));
                    }
                    start += row.count;
                }
                open.retain(|place| only.is_none_or(|n| n == place.place));
                open
            }
            _ => Vec::new(),
        }
    }

    /// True when the player must work in the order of the targets.
    fn is_in_order(&self) -> bool {
        self.step().is_some_and(|step| step.action.kind() == StepKind::Braid)
    }

    /// True when `Gesture::GoTo` can select this place.
    pub(crate) fn can_go_to(&self, place: usize) -> bool {
        let Some(plan) = self.plan() else { return false };
        let is_open = place < plan.count() && !self.current().targets().any(|n| n == place);
        is_open
            && plan.piece_of(place) == self.active_piece()
            && (!self.is_in_order() || self.next_index() == Some(place))
    }

    /// The open places of one row. `start` is the number of its first pull.
    fn open_in(&self, row: &PullRow, start: usize, done: &[Option<usize>]) -> Vec<OpenPlace> {
        let numbers = (0..row.count).filter(|n| done[start + n].is_none());
        let seam = match &row.on {
            PullOn::Places(places) => {
                let place = |n: usize| {
                    let target = places.get(n)?.clone();
                    Some(OpenPlace { place: start + n, target, other: None })
                };
                return numbers.filter_map(place).collect();
            }
            PullOn::Seam(seam) => seam,
        };
        let holes = self.seam_holes(seam, 0);
        let back = self.step().is_some_and(|s| s.action.kind() == StepKind::SecureThread);
        let closed = row.count == holes.len();
        let is_done = |n: Option<usize>| {
            n.map(|n| if closed { n % row.count } else { n })
                .is_some_and(|n| n < row.count && done[start + n].is_some())
        };
        let place = |n: usize| {
            let (a, b) = stitch_ends(back, n, holes.len())?;
            let (a, b) = (holes.get(a)?.at, holes.get(b)?.at);
            let before = if closed { Some(n + row.count - 1) } else { n.checked_sub(1) };
            // The thread comes from the stitch after this one, so it goes back along the row.
            let returns = is_done(Some(n + 1)) && !is_done(before);
            let (from, at) = if returns { (b, a) } else { (a, b) };
            let angle_rad = (at.y - from.y).atan2(at.x - from.x);
            let target = HitTarget { piece: row.piece.clone(), at, angle_rad };
            Some(OpenPlace { place: start + n, target, other: Some(from) })
        };
        numbers.filter_map(place).collect()
    }

    /// The parts of the lines on the active piece that have no work yet. Only for `Target::Paths`.
    pub fn open_lines(&self) -> Vec<Vec<Point>> {
        let (Some(plan), Some(piece)) = (self.plan(), self.active_piece()) else {
            return Vec::new();
        };
        let Plan::Follow(paths) = &*plan else { return Vec::new() };
        let logs = &self.current().paths;
        let lines = paths.iter().enumerate().filter(|(_, path)| path.piece == piece);
        let open = lines.flat_map(|(i, path)| {
            let length = path_length(&path.path);
            let gaps = gaps(logs, i, length).into_iter();
            gaps.map(move |(from, to)| {
                if to - from >= length { path.path.clone() } else { cut_out(&path.path, from, to) }
            })
        });
        open.collect()
    }

    /// The tool on a line, until the player lifts it: its place and the direction of the work.
    pub fn on_line(&self) -> Option<(Point, f32)> {
        let plan = self.plan()?;
        let Plan::Follow(paths) = &*plan else { return None };
        Some(self.hand.stroke?.place(paths))
    }

    /// The place where the tool usually goes next: the next hit, the hole where the next stitch
    /// ends, or the place where a line starts or continues. The angle is the direction of the tool
    /// or of the work. `None` for the other steps.
    pub fn next_place(&self) -> Option<HitTarget> {
        let plan = self.plan()?;
        match &*plan {
            Plan::Hit { .. } => self.next_hit(),
            Plan::Pull(rows) => {
                let n = self.next_index()?;
                let (row, start, _) = plan.row_of(n)?;
                let done = self.current().at_targets(plan.count());
                let open = self.open_in(&rows[row], start, &done).into_iter();
                open.into_iter().find(|place| place.place == n).map(|place| place.target)
            }
            Plan::Follow(_) => self.next_on_line(&plan),
            Plan::Place(_) | Plan::Design { .. } | Plan::Cover { .. } => None,
        }
    }

    /// A place on the active piece that a brush, a tool or a press did not touch yet: the one that is
    /// nearest to the last work. `None` for the other steps, and when the player can go on.
    pub fn open_surface(&self) -> Option<Point> {
        let plan = self.plan()?;
        let Plan::Cover { targets, .. } = &*plan else { return None };
        if self.can_go_next() {
            return None;
        }
        let (piece, log) = (self.active_piece()?, self.current());
        let on_piece = (0..targets.len()).filter(|i| targets[*i].piece == piece);
        let places = on_piece.flat_map(|i| {
            let done = plan.parts_done(log, i);
            targets[i].samples().iter().copied().zip(done).collect::<Vec<_>>()
        });
        let places: Vec<(Point, f32)> = places.filter(|(_, done)| *done < 1.0).collect();
        // All of the surface gets a coat before the next coat starts.
        let least = places.iter().map(|(_, done)| *done).fold(1.0, f32::min);
        let last = log.covers.last().and_then(|cover| cover.dabs.0.last()).map(|dab| dab.at);
        let mut open = places.into_iter().filter(|(_, done)| *done <= least).map(|(at, _)| at);
        let Some(last) = last else { return open.next() };
        open.min_by(|a, b| a.distance(last).total_cmp(&b.distance(last)))
    }

    /// The good place of the next pattern in the layout step. The centre of the sheet is 0,0.
    /// `sheet` is `ItemWork::sheet`. On a sheet of the player, a pattern that is in the way comes
    /// after all patterns are there. `None` for the other steps, and when nothing is left to do.
    pub fn open_pattern(&self, sheet: &Sheet) -> Option<Point> {
        let Plan::Place(_) = &*self.plan()? else { return None };
        let (off, places) = (self.off_sheet(), &self.current().places);
        let lies = |id: &str| places.iter().any(|p| p.piece == id) && !off.contains(&id);
        let next = sheet.pieces.iter().find(|p| !p.mirrored && !lies(&p.piece)).map(|p| p.at);
        let next = next.or_else(|| {
            let mut own = places.iter().filter(|_| self.hide().is_some());
            own.find(|p| self.is_in_the_way(sheet, &p.piece)).map(|p| p.at)
        })?;
        Some(Point { x: next.x - sheet.width_mm / 2.0, y: next.y - sheet.height_mm / 2.0 })
    }

    /// True when this pattern lies on a different pattern, on the good place of a pattern that is
    /// not on the sheet yet, or not on free leather.
    pub fn is_in_the_way(&self, sheet: &Sheet, piece: &str) -> bool {
        let (job, places) = (self.job(), &self.current().places);
        let lies = |id: &str| places.iter().find(|p| p.piece == id);
        let outline = |place: &PlaceLog| {
            Some(place.on_sheet(job.cut_outline(job.piece(&place.piece)?))).filter(|o| o.len() > 2)
        };
        // A piece of another leather lies beside the sheet.
        if !sheet.pieces.iter().any(|p| p.piece == piece) {
            return false;
        }
        let Some(own) = lies(piece).and_then(outline) else { return false };
        if self.off_sheet().contains(&piece) || self.hide().is_some_and(|hide| hide.is_off(&own)) {
            return true;
        }
        let others = sheet.pieces.iter().filter(|p| p.piece != piece && !p.mirrored);
        let mut others = others.filter_map(|p| {
            let turn_deg = if p.turned { 90.0 } else { 0.0 };
            let good = PlaceLog { piece: p.piece.clone(), at: p.at, turn_deg, scale: 1.0 };
            outline(lies(&p.piece).unwrap_or(&good))
        });
        others.any(|other| overlap(&own, &other))
    }

    fn next_on_line(&self, plan: &Plan) -> Option<HitTarget> {
        let Plan::Follow(paths) = plan else { return None };
        let piece = self.active_piece()?;
        let logs = &self.current().paths;
        let gaps_of = |i: usize| gaps(logs, i, path_length(&paths[i].path));
        let is_open = |i: &usize| paths[*i].piece == piece && !gaps_of(*i).is_empty();
        // The line in work comes first, in the direction of the last movement.
        let tool = self.hand.last.map(|Stroke { path, mm, forward, .. }| (path, mm, forward));
        let tool = tool.or_else(|| logs.last().map(|l| (l.path, l.mm, true)));
        let tool = tool.filter(|(path, ..)| *path < paths.len() && is_open(path));
        let (i, mm, forward) =
            tool.or_else(|| Some(((0..paths.len()).find(is_open)?, 0.0, true)))?;
        let gaps = gaps_of(i);
        const NEAR_MM: f32 = 1.0;
        let ahead = gaps.iter().find(|gap| gap.1 > mm + NEAR_MM).map(|gap| (gap.0.max(mm), true));
        let behind =
            gaps.iter().rfind(|gap| gap.0 < mm - NEAR_MM).map(|gap| (gap.1.min(mm), false));
        let (first, second) = if forward { (ahead, behind) } else { (behind, ahead) };
        // A closed line also goes on over its start.
        let over = paths[i]
            .closed
            .then(|| if forward { (gaps[0].0, true) } else { (gaps[gaps.len() - 1].1, false) });
        let first = first.or(over).or(second);
        let (mm, forward) = first.unwrap_or((gaps[0].0, true));
        let path = &paths[i].path;
        let angle_rad = if forward {
            angle_along(path, mm)
        } else {
            angle_along(path, mm - AHEAD_MM) + std::f32::consts::PI
        };
        Some(HitTarget { piece: piece.into(), at: point_along(path, mm), angle_rad })
    }
}
