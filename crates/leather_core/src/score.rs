use crate::geom::{Point, distance_to_path};
use crate::record::{MAX_CUT_ERROR_MM, PieceRecord};

/// A mean hole error of this size gives 0.
pub const HOLE_ERROR_FOR_0_MM: f32 = 2.0;
/// A mean tension difference of this size gives 0.
pub const TENSION_ERROR_FOR_0: f32 = 0.5;

/// 100 at 0 mm mean error, 0 at 3 mm. The error is measured along the full cut,
/// not only at its points.
pub fn cut_score(r: &PieceRecord) -> u8 {
    const SAMPLE_MM: f32 = 0.25;
    let samples = r.cut.windows(2).flat_map(|pair| {
        let [a, b] = [pair[0], pair[1]];
        let count = (a.distance(b) / SAMPLE_MM).ceil().max(1.0) as usize;
        (0..count).map(move |i| a.lerp(b, i as f32 / count as f32))
    });
    let errors =
        samples.chain(r.cut.last().copied()).map(|p: Point| distance_to_path(p, &r.spec.cut_line));
    score(errors, MAX_CUT_ERROR_MM)
}

/// 100 at exact spacing, 0 at 2 mm mean error. The error is the distance between a hole
/// and its exact place.
pub fn hole_score(r: &PieceRecord) -> u8 {
    let errors = r.holes.iter().enumerate().map(|(i, h)| h.at.distance(r.spec.hole_target(i)));
    score(errors, HOLE_ERROR_FOR_0_MM)
}

/// 100 at tension 1.0, 0 at a mean difference of 0.5.
pub fn stitch_score(r: &PieceRecord) -> u8 {
    score(r.stitches.iter().map(|s| (s.tension - 1.0).abs()), TENSION_ERROR_FOR_0)
}

/// No work gives 0.
fn score(errors: impl Iterator<Item = f32>, error_for_0: f32) -> u8 {
    let (sum, count) = errors.fold((0.0, 0), |(sum, count), e| (sum + e, count + 1));
    if count == 0 {
        return 0;
    }
    (100.0 * (1.0 - sum / count as f32 / error_for_0)).clamp(0.0, 100.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::{cut_sample, punch_all, stitch_all};
    use crate::{BenchEvent, PieceRecord, PieceSpec, Point};

    #[test]
    fn no_work_scores_0() {
        let r = PieceRecord::new(PieceSpec::sample());
        assert_eq!((cut_score(&r), hole_score(&r), stitch_score(&r)), (0, 0, 0));
    }

    #[test]
    fn careless_cut_scores_less() {
        let r = cut_sample(1.5);
        assert!((45..=55).contains(&cut_score(&r)), "{}", cut_score(&r));
    }

    #[test]
    fn a_long_straight_jump_is_not_an_exact_cut() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        r.apply(BenchEvent::CutTo(r.spec.cut_line[0])).unwrap();
        r.apply(BenchEvent::CutTo(*r.spec.cut_line.last().unwrap())).unwrap();
        assert!(cut_score(&r) < 70, "{}", cut_score(&r));
    }

    #[test]
    fn holes_1_mm_away_score_50() {
        let mut r = cut_sample(0.0);
        while let Some(p) = r.next_hole() {
            let at = Point { x: p.x, y: p.y + 1.0 };
            r.apply(BenchEvent::Punch { at, angle_rad: 0.0, force: 1.0 }).unwrap();
        }
        assert_eq!(hole_score(&r), 50);
    }

    #[test]
    fn loose_and_tight_thread_score_less() {
        for (tension, score) in [(0.75, 50), (1.25, 50), (0.5, 0), (0.0, 0), (99.0, 0)] {
            let mut r = cut_sample(0.0);
            punch_all(&mut r);
            stitch_all(&mut r, tension);
            assert_eq!(stitch_score(&r), score);
        }
    }
}
