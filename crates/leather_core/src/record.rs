use std::f32::consts::{FRAC_PI_4, PI};

use serde::{Deserialize, Serialize};

use crate::geom::*;

/// The cut stays this near to the cut line.
pub const MAX_CUT_ERROR_MM: f32 = 3.0;
/// The first cut point must be this near to the start of the line, measured along the line.
pub const CUT_START_REACH_MM: f32 = 5.0;
/// A knife position farther from the line than this is ignored.
pub const CUT_REACH_MM: f32 = 50.0;
/// A longer move gets more points between its ends, 1 mm apart.
pub const MAX_CUT_GAP_MM: f32 = 3.0;
/// A new cut point is added after the knife moved this far.
pub const MIN_CUT_STEP_MM: f32 = 0.25;
/// The cut is complete when it is this near to the end of the line.
pub const CUT_END_REACH_MM: f32 = 1.0;
/// A punch with this force or more makes a fully open hole.
pub const FULL_PUNCH_FORCE: f32 = 0.8;
/// The upper limit for the tension of a stitch.
pub const MAX_TENSION: f32 = 1.5;
/// The normal angle between a slit and the stitch line.
pub const SLIT_SLANT_RAD: f32 = FRAC_PI_4;

/// The pattern of a piece. Lines are open paths. The outline is closed: its last point joins its first.
/// The cut line goes from one side of the outline to the other. The part on its left side is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceSpec {
    pub outline: Vec<Point>,
    pub thickness_mm: f32,
    pub cut_line: Vec<Point>,
    pub stitch_line: Vec<Point>,
    pub spacing_mm: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub at: Point,
    /// Direction of the slit's long side: radians, counter-clockwise from +x.
    /// The slant is included. Draw the slit at this angle.
    pub angle_rad: f32,
    /// 0..=1. 1.0 is a full hole.
    pub open: f32,
}

/// A stitch between two holes. `from` and `to` are indexes in `PieceRecord::holes`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stitch {
    pub from: usize,
    pub to: usize,
    /// 1.0 is correct. Less is loose, more is tight. 0..=`MAX_TENSION`.
    pub tension: f32,
}

/// One action of the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BenchEvent {
    /// The knife moved to this point. A raw pointer position is allowed: the record keeps the cut
    /// on the leather and near the line, and ignores backward and very small moves.
    CutTo(Point),
    /// The player lifted the knife.
    CutDone,
    Punch {
        at: Point,
        angle_rad: f32,
        force: f32,
    },
    Stitch {
        tension: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Cut,
    Punch,
    Stitch,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordError {
    WrongStep,
    NotFinite,
    OffLeather,
    NoMoreHoles,
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::WrongStep => "this action is not part of the current step",
            Self::NotFinite => "a number is not finite",
            Self::OffLeather => "the point is not on the leather",
            Self::NoMoreHoles => "there are no more holes",
        })
    }
}

impl std::error::Error for RecordError {}

/// All work on one piece. The picture and the score come from this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceRecord {
    pub spec: PieceSpec,
    pub cut: Vec<Point>,
    pub holes: Vec<Hole>,
    pub stitches: Vec<Stitch>,
    pub step: Step,
}

impl PieceSpec {
    /// The stage 0 sample: 80 x 60 mm, one curved cut and 18 holes.
    pub fn sample() -> Self {
        let curve =
            |x: f32, above: f32| Point { x, y: -20.0 + 2.0 * (PI * x / 80.0).cos() + above };
        let mut cut_line: Vec<Point> = (-40..=40).map(|x| curve(x as f32, 0.0)).collect();
        // The cosine is not exactly 0 at the ends.
        cut_line[0].y = -20.0;
        cut_line[80].y = -20.0;
        Self {
            outline: vec![
                Point { x: -40.0, y: -30.0 },
                Point { x: 40.0, y: -30.0 },
                Point { x: 40.0, y: 30.0 },
                Point { x: -40.0, y: 30.0 },
            ],
            thickness_mm: 2.0,
            cut_line,
            stitch_line: (-34..=34).map(|x| curve(x as f32, 4.0)).collect(),
            spacing_mm: 4.0,
        }
    }

    pub fn hole_count(&self) -> usize {
        (path_length(&self.stitch_line) / self.spacing_mm + 1e-3) as usize + 1
    }

    /// The exact place of hole `index`.
    pub fn hole_target(&self, index: usize) -> Point {
        point_along(&self.stitch_line, index as f32 * self.spacing_mm)
    }

    /// The exact slit angle of hole `index`, with the slant.
    pub fn hole_target_angle(&self, index: usize) -> f32 {
        angle_along(&self.stitch_line, index as f32 * self.spacing_mm) + SLIT_SLANT_RAD
    }
}

impl PieceRecord {
    pub fn new(spec: PieceSpec) -> Self {
        Self { spec, cut: Vec::new(), holes: Vec::new(), stitches: Vec::new(), step: Step::Cut }
    }

    /// Adds one action. An error changes nothing.
    pub fn apply(&mut self, event: BenchEvent) -> Result<(), RecordError> {
        let (step, finite) = match event {
            BenchEvent::CutTo(p) => (Step::Cut, p.is_finite()),
            BenchEvent::CutDone => (Step::Cut, true),
            BenchEvent::Punch { at, angle_rad, force } => {
                (Step::Punch, at.is_finite() && angle_rad.is_finite() && force.is_finite())
            }
            BenchEvent::Stitch { tension } => (Step::Stitch, tension.is_finite()),
        };
        if step != self.step {
            return Err(RecordError::WrongStep);
        }
        if !finite {
            return Err(RecordError::NotFinite);
        }
        match event {
            BenchEvent::CutTo(p) => self.cut_to(p),
            BenchEvent::CutDone => {
                if self.cut_reached_end() {
                    self.step = Step::Punch;
                }
            }
            BenchEvent::Punch { at, angle_rad, force } => {
                if self.holes.len() >= self.spec.hole_count() {
                    return Err(RecordError::NoMoreHoles);
                }
                if !polygon_contains(&self.outline_after_cut(), at) {
                    return Err(RecordError::OffLeather);
                }
                let open = (force / FULL_PUNCH_FORCE).clamp(0.0, 1.0);
                self.holes.push(Hole { at, angle_rad, open });
                if self.holes.len() == self.spec.hole_count() {
                    self.step = Step::Stitch;
                }
            }
            BenchEvent::Stitch { tension } => {
                let from = self.stitches.len();
                let to = from + 1;
                if to >= self.holes.len() {
                    return Err(RecordError::NoMoreHoles);
                }
                self.stitches.push(Stitch { from, to, tension: tension.clamp(0.0, MAX_TENSION) });
                if to + 1 == self.holes.len() {
                    self.step = Step::Done;
                }
            }
        }
        Ok(())
    }

    fn cut_to(&mut self, raw: Point) {
        let Some((along_mm, p)) = self.limit_to_line(raw) else { return };
        let Some(last) = self.cut.last().copied() else {
            if along_mm <= CUT_START_REACH_MM {
                self.cut.push(p);
            }
            return;
        };
        let moved = p.distance(last);
        if along_mm <= self.cut_progress_mm() || moved < MIN_CUT_STEP_MM {
            return;
        }
        // The cut goes straight to the new point, but each point on the way has the same limit.
        if moved > MAX_CUT_GAP_MM {
            let count = moved.ceil() as usize;
            for i in 1..count {
                let between = last.lerp(p, i as f32 / count as f32);
                self.cut.extend(self.limit_to_line(between).map(|(_, p)| p));
            }
        }
        self.cut.push(p);
    }

    /// Moves a point to the leather and near to the cut line.
    /// Gives the position along the line and the point. `None` when the point is too far away.
    fn limit_to_line(&self, raw: Point) -> Option<(f32, Point)> {
        let line = &self.spec.cut_line;
        let hit = nearest_on_path(raw, line).filter(|hit| hit.distance_mm <= CUT_REACH_MM)?;
        let p = clamp_to_path(raw, line, MAX_CUT_ERROR_MM);
        let on_leather = polygon_contains(&self.spec.outline, p);
        Some((hit.along_mm, if on_leather { p } else { self.last_point_on_leather(hit.at, p) }))
    }

    /// Goes from `inside` toward `outside` and stops at the edge of the leather.
    fn last_point_on_leather(&self, inside: Point, outside: Point) -> Point {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..16 {
            let middle = (low + high) / 2.0;
            if polygon_contains(&self.spec.outline, inside.lerp(outside, middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        inside.lerp(outside, low)
    }

    /// How far the cut is along the cut line, in mm. 0 before the cut starts.
    pub fn cut_progress_mm(&self) -> f32 {
        self.cut
            .last()
            .and_then(|p| nearest_on_path(*p, &self.spec.cut_line))
            .map_or(0.0, |hit| hit.along_mm)
    }

    fn cut_reached_end(&self) -> bool {
        !self.cut.is_empty()
            && self.cut_progress_mm() >= path_length(&self.spec.cut_line) - CUT_END_REACH_MM
    }

    /// The exact place of the next hole. `None` when the current step is not `Punch`.
    pub fn next_hole(&self) -> Option<Point> {
        (self.step == Step::Punch).then(|| self.spec.hole_target(self.holes.len()))
    }

    /// The exact slit angle of the next hole, with the slant.
    pub fn next_hole_angle(&self) -> f32 {
        self.spec.hole_target_angle(self.holes.len())
    }

    /// The kept part, counter-clockwise. While the step is `Cut`, this is the full outline.
    pub fn outline_after_cut(&self) -> Vec<Point> {
        self.split().map_or_else(|| ccw(&self.spec.outline), |(kept, _)| kept)
    }

    /// The part that the cut removed, counter-clockwise. Empty while the step is `Cut`.
    pub fn waste_after_cut(&self) -> Vec<Point> {
        self.split().map_or_else(Vec::new, |(_, waste)| waste)
    }

    fn split(&self) -> Option<(Vec<Point>, Vec<Point>)> {
        if self.step == Step::Cut {
            return None;
        }
        let outline = ccw(&self.spec.outline);
        let mut closed = outline.clone();
        closed.push(*outline.first()?);
        let start = nearest_on_path(*self.cut.first()?, &closed)?;
        let end = nearest_on_path(*self.cut.last()?, &closed)?;

        let mut cut = vec![start.at];
        cut.extend(&self.cut);
        cut.push(end.at);

        let mut kept = cut.clone();
        kept.extend(boundary_between(&outline, end, start));
        cut.reverse();
        cut.extend(boundary_between(&outline, start, end));
        Some((without_repeats(kept), without_repeats(cut)))
    }
}

fn ccw(outline: &[Point]) -> Vec<Point> {
    let mut points = outline.to_vec();
    if signed_area(outline) < 0.0 {
        points.reverse();
    }
    points
}

/// The outline corners passed when going counter-clockwise from one place to another.
fn boundary_between(outline: &[Point], from: PathHit, to: PathHit) -> Vec<Point> {
    let n = outline.len();
    let mut count = (to.segment + n - from.segment) % n;
    if count == 0 && to.along_mm < from.along_mm {
        count = n;
    }
    (1..=count).map(|i| outline[(from.segment + i) % n]).collect()
}

fn without_repeats(mut points: Vec<Point>) -> Vec<Point> {
    const SAME_MM: f32 = 1e-3;
    points.dedup_by(|a, b| a.distance(*b) < SAME_MM);
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) < SAME_MM {
        points.pop();
    }
    points
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::score::{cut_score, hole_score, stitch_score};

    /// Follows both lines with a sideways error of `off` mm.
    pub(crate) fn cut_sample(off: f32) -> PieceRecord {
        let mut r = PieceRecord::new(PieceSpec::sample());
        let line = r.spec.cut_line.clone();
        let steps = (path_length(&line) / 0.25) as usize + 2;
        for i in 0..=steps {
            let p = point_along(&line, i as f32 * 0.25);
            r.apply(BenchEvent::CutTo(Point { x: p.x, y: p.y + off })).unwrap();
        }
        r.apply(BenchEvent::CutDone).unwrap();
        r
    }

    pub(crate) fn punch_all(r: &mut PieceRecord) {
        while let Some(at) = r.next_hole() {
            r.apply(BenchEvent::Punch { at, angle_rad: r.next_hole_angle(), force: 1.0 }).unwrap();
        }
    }

    pub(crate) fn stitch_all(r: &mut PieceRecord, tension: f32) {
        while r.step == Step::Stitch {
            r.apply(BenchEvent::Stitch { tension }).unwrap();
        }
    }

    pub(crate) fn perfect_sample() -> PieceRecord {
        let mut r = cut_sample(0.0);
        punch_all(&mut r);
        stitch_all(&mut r, 1.0);
        r
    }

    fn cut_to(r: &mut PieceRecord, x: f32, y: f32) -> Point {
        r.apply(BenchEvent::CutTo(Point { x, y })).unwrap();
        *r.cut.last().unwrap()
    }

    #[test]
    fn sample_has_the_planned_size() {
        let s = PieceSpec::sample();
        assert_eq!(signed_area(&s.outline), 80.0 * 60.0);
        assert_eq!(s.cut_line[0], Point { x: -40.0, y: -20.0 });
        assert_eq!(*s.cut_line.last().unwrap(), Point { x: 40.0, y: -20.0 });
        assert!((point_along(&s.cut_line, path_length(&s.cut_line) / 2.0).y + 18.0).abs() < 1e-3);
        assert_eq!((s.thickness_mm, s.spacing_mm, s.hole_count()), (2.0, 4.0, 18));
        for p in &s.stitch_line {
            assert!((distance_to_path(*p, &s.cut_line) - 4.0).abs() < 0.05);
        }
    }

    #[test]
    fn cut_error_is_limited() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        r.apply(BenchEvent::CutTo(Point { x: -40.0, y: -20.0 })).unwrap();
        r.apply(BenchEvent::CutTo(Point { x: 0.0, y: 25.0 })).unwrap();
        let p = *r.cut.last().unwrap();
        assert!(distance_to_path(p, &r.spec.cut_line) <= MAX_CUT_ERROR_MM + 1e-3);
        assert!(p.x > -1.0, "the knife moved: {p:?}");
    }

    #[test]
    fn cut_can_stop_and_continue() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        let line = r.spec.cut_line.clone();
        let len = path_length(&line);
        r.apply(BenchEvent::CutTo(line[0])).unwrap();
        r.apply(BenchEvent::CutTo(point_along(&line, len * 0.5))).unwrap();
        r.apply(BenchEvent::CutDone).unwrap();
        assert_eq!(r.step, Step::Cut);
        assert!((r.cut_progress_mm() - len * 0.5).abs() < 0.01);
        r.apply(BenchEvent::CutTo(point_along(&line, len))).unwrap();
        r.apply(BenchEvent::CutDone).unwrap();
        assert_eq!(r.step, Step::Punch);
    }

    #[test]
    fn cut_done_without_a_cut_does_nothing() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        assert_eq!(r.apply(BenchEvent::CutDone), Ok(()));
        assert_eq!(r.step, Step::Cut);
    }

    #[test]
    fn cut_moves_only_forward_and_ignores_small_moves() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        cut_to(&mut r, -40.0, -20.0);
        cut_to(&mut r, -38.0, -19.0);
        cut_to(&mut r, -39.0, -19.0);
        cut_to(&mut r, -37.9, -19.0);
        assert_eq!(r.cut.len(), 2);
        cut_to(&mut r, -37.7, -19.0);
        assert_eq!(r.cut.len(), 3);
    }

    #[test]
    fn cut_must_start_at_the_start_of_the_line() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        assert_eq!(r.apply(BenchEvent::CutTo(Point { x: 0.0, y: -18.0 })), Ok(()));
        assert!(r.cut.is_empty());
        cut_to(&mut r, -38.0, -20.0);
        assert_eq!(r.cut.len(), 1);
    }

    /// Each point is on the leather and near the line. No two points are far apart.
    fn assert_good_cut(r: &PieceRecord) {
        for p in &r.cut {
            assert!(polygon_contains(&r.spec.outline, *p), "{p:?} is outside");
            assert!(distance_to_path(*p, &r.spec.cut_line) <= MAX_CUT_ERROR_MM + 1e-3);
        }
        for pair in r.cut.windows(2) {
            assert!(pair[0].distance(pair[1]) <= 3.0, "jump: {pair:?}");
        }
    }

    #[test]
    fn cut_from_outside_stays_on_the_leather() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        for x in -60..=60 {
            r.apply(BenchEvent::CutTo(Point { x: x as f32, y: -60.0 })).unwrap();
        }
        assert!(r.cut.len() > 10);
        assert_good_cut(&r);
        r.apply(BenchEvent::CutDone).unwrap();
        assert_eq!(r.step, Step::Punch);
    }

    #[test]
    fn a_long_move_is_filled_and_stays_near_the_line() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        cut_to(&mut r, -40.0, -23.0);
        cut_to(&mut r, 40.0, -23.0);
        assert!(r.cut.len() > 20);
        assert_good_cut(&r);
    }

    #[test]
    fn a_point_far_from_the_line_is_ignored() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        cut_to(&mut r, -40.0, -20.0);
        cut_to(&mut r, 10.0, -500.0);
        cut_to(&mut r, f32::MAX, f32::MIN);
        assert_eq!(r.cut.len(), 1);
    }

    #[test]
    fn bad_numbers_are_refused() {
        let nan = f32::NAN;
        let mut r = PieceRecord::new(PieceSpec::sample());
        assert_eq!(
            r.apply(BenchEvent::CutTo(Point { x: nan, y: 0.0 })),
            Err(RecordError::NotFinite)
        );
        let mut r = cut_sample(0.0);
        let at = r.next_hole().unwrap();
        for (at, angle_rad, force) in
            [(Point { x: 0.0, y: f32::INFINITY }, 0.0, 1.0), (at, nan, 1.0), (at, 0.0, nan)]
        {
            assert_eq!(
                r.apply(BenchEvent::Punch { at, angle_rad, force }),
                Err(RecordError::NotFinite)
            );
        }
        assert!(r.holes.is_empty());
        punch_all(&mut r);
        assert_eq!(r.apply(BenchEvent::Stitch { tension: nan }), Err(RecordError::NotFinite));
        assert!(r.stitches.is_empty());
    }

    #[test]
    fn steps_must_be_in_order() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        assert_eq!(r.apply(BenchEvent::Stitch { tension: 1.0 }), Err(RecordError::WrongStep));
        let at = r.spec.stitch_line[0];
        assert_eq!(
            r.apply(BenchEvent::Punch { at, angle_rad: 0.0, force: 1.0 }),
            Err(RecordError::WrongStep)
        );
        let mut r = cut_sample(0.0);
        assert_eq!(r.apply(BenchEvent::CutTo(at)), Err(RecordError::WrongStep));
        assert_eq!(r.apply(BenchEvent::CutDone), Err(RecordError::WrongStep));
    }

    #[test]
    fn punch_outside_the_kept_part_is_refused() {
        let mut r = cut_sample(0.0);
        for y in [-25.0, 31.0] {
            assert_eq!(
                r.apply(BenchEvent::Punch { at: Point { x: 0.0, y }, angle_rad: 0.0, force: 1.0 }),
                Err(RecordError::OffLeather)
            );
        }
        assert!(r.holes.is_empty());
    }

    #[test]
    fn weak_force_makes_a_small_hole() {
        let mut r = cut_sample(0.0);
        for (force, open) in [(0.4, 0.5), (0.8, 1.0), (3.0, 1.0), (-1.0, 0.0)] {
            let at = r.next_hole().unwrap();
            r.apply(BenchEvent::Punch { at, angle_rad: 0.0, force }).unwrap();
            assert!((r.holes.last().unwrap().open - open).abs() < 1e-6);
        }
    }

    #[test]
    fn extra_punch_is_refused() {
        let mut r = cut_sample(0.0);
        let at = r.next_hole().unwrap();
        punch_all(&mut r);
        assert_eq!((r.holes.len(), r.step), (18, Step::Stitch));
        assert_eq!(r.next_hole(), None);
        assert_eq!(
            r.apply(BenchEvent::Punch { at, angle_rad: 0.0, force: 1.0 }),
            Err(RecordError::WrongStep)
        );
        assert_eq!(r.holes.len(), 18);
    }

    #[test]
    fn stitches_join_the_next_two_holes() {
        let r = perfect_sample();
        for (i, s) in r.stitches.iter().enumerate() {
            assert_eq!((s.from, s.to), (i, i + 1));
        }
    }

    #[test]
    fn stitch_without_two_holes_is_refused() {
        let mut r = cut_sample(0.0);
        punch_all(&mut r);
        r.holes.truncate(1);
        assert_eq!(r.apply(BenchEvent::Stitch { tension: 1.0 }), Err(RecordError::NoMoreHoles));
    }

    #[test]
    fn exact_work_scores_100_and_ends() {
        let r = perfect_sample();
        assert_eq!((r.holes.len(), r.stitches.len(), r.step), (18, 17, Step::Done));
        assert_eq!((cut_score(&r), hole_score(&r), stitch_score(&r)), (100, 100, 100));
    }

    #[test]
    fn extra_stitch_is_refused() {
        let mut r = perfect_sample();
        assert_eq!(r.apply(BenchEvent::Stitch { tension: 1.0 }), Err(RecordError::WrongStep));
        assert_eq!(r.stitches.len(), 17);
    }

    #[test]
    fn outline_is_whole_until_the_cut_is_done() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        cut_to(&mut r, -40.0, -20.0);
        cut_to(&mut r, 0.0, -18.0);
        assert_eq!(r.outline_after_cut(), r.spec.outline);
        assert!(r.waste_after_cut().is_empty());
    }

    #[test]
    fn outline_after_cut_is_smaller_and_ccw() {
        for off in [0.0, 1.5, -2.9, 2.9] {
            let r = cut_sample(off);
            let (kept, waste) = (r.outline_after_cut(), r.waste_after_cut());
            let (a, b) = (signed_area(&kept), signed_area(&waste));
            assert!(a > 0.0 && a < 80.0 * 60.0, "{a}");
            assert!(b > 0.0, "{b}");
            assert!((a + b - 4800.0).abs() < 1.0, "{a} + {b}");
            let expected = 4800.0 - 80.0 * (10.0 + 2.0 * 2.0 / PI + off);
            assert!((a - expected).abs() < 5.0, "{a}, expected {expected}");
            assert!(polygon_contains(&kept, Point { x: 0.0, y: 0.0 }));
            assert!(!polygon_contains(&kept, Point { x: 0.0, y: -25.0 }));
            for pair in kept.windows(2) {
                assert!(pair[0].distance(pair[1]) > 1e-4, "repeated point {pair:?}");
            }
        }
    }

    #[test]
    fn clockwise_outline_gives_the_same_part() {
        let mut spec = PieceSpec::sample();
        spec.outline.reverse();
        let mut r = cut_sample(0.0);
        let area = signed_area(&r.outline_after_cut());
        r.spec = spec;
        assert!((signed_area(&r.outline_after_cut()) - area).abs() < 0.01);
    }

    #[test]
    fn record_survives_json() {
        let r = perfect_sample();
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<PieceRecord>(&text).unwrap(), r);
    }
}
