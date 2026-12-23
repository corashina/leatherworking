//! The items of all tiers: seams that join two edges, and steps with more than one part.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use craft::robot::{self, Player, finish, play_step};
use craft::*;
use leather_core::{Point, distance_to_path};
use leather_data::{StepKind, catalog};

fn start(item: &str, leather: &str) -> ItemWork {
    ItemWork::start(item, leather, "AB").unwrap()
}

/// Works with no error until a step of this kind is open.
fn until(work: &mut ItemWork, kind: StepKind) {
    while work.step().expect("the step exists").action.kind() != kind {
        next(work);
    }
}

fn next(work: &mut ItemWork) -> Change {
    play_step(work, &Player::PERFECT);
    work.apply(Gesture::NextStep).unwrap()
}

/// Runs a test for many items at the same time. Prints each item that fails.
fn for_all(jobs: Vec<(&'static str, &'static str)>, test: impl Fn(&str, &str) + Sync) {
    let (at, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| {
                while let Some((item, leather)) = jobs.get(at.fetch_add(1, Ordering::Relaxed)) {
                    let run = std::panic::AssertUnwindSafe(|| test(item, leather));
                    if std::panic::catch_unwind(run).is_err() {
                        failed.lock().unwrap().push(format!("{item} in {leather}"));
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{} of {} failed: {failed:?}", failed.len(), jobs.len());
}

fn all_jobs() -> Vec<(&'static str, &'static str)> {
    let leathers = |item: &'static leather_data::Item| {
        item.leathers.iter().map(|s| (item.id.as_str(), s.leather.as_str()))
    };
    catalog().items.iter().flat_map(leathers).collect()
}

/// Each item, one time for each different set of steps, seams and pieces. Two leathers with the
/// same set have the same targets.
fn different_jobs() -> Vec<(&'static str, &'static str)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut jobs = all_jobs();
    jobs.retain(|(item, leather)| {
        let job = catalog().job(item, leather).unwrap();
        let steps: Vec<_> = job.steps().map(|s| s.id.as_str()).collect();
        let pieces: Vec<_> = job.pieces().map(|p| format!("{:?}", p.outline)).collect();
        let seams: Vec<_> = job.seams().map(|s| format!("{s:?}")).collect();
        let folded = job.suits.edge == leather_data::Edge::Fold;
        seen.insert((*item, steps, pieces, seams, folded))
    });
    jobs
}

/// Each item in its first leather and in its last leather.
fn some_jobs() -> Vec<(&'static str, &'static str)> {
    let mut jobs = Vec::new();
    for item in &catalog().items {
        jobs.extend(item.leathers.first().map(|s| (item.id.as_str(), s.leather.as_str())));
        jobs.extend(item.leathers.last().map(|s| (item.id.as_str(), s.leather.as_str())));
    }
    jobs.dedup();
    jobs
}

fn used(s: PartScores) -> Vec<u8> {
    [s.stitches, s.cuts, s.edges, s.holes, s.assembly, s.surface].into_iter().flatten().collect()
}

#[test]
fn a_perfect_player_finishes_each_item_in_each_leather() {
    // `start` makes the targets of all steps.
    for_all(all_jobs(), |item, leather| {
        start(item, leather);
    });
    println!("{} of {} are different", different_jobs().len(), all_jobs().len());
    for_all(different_jobs(), |item, leather| {
        let mut work = start(item, leather);
        assert_eq!(finish(&mut work, &Player::PERFECT), Change::ItemDone);
        for step in work.job().steps() {
            let score = work.step_score(&step.id);
            assert!(score.is_some_and(|s| s >= 95), "{item} {leather} {}: {score:?}", step.id);
        }
        assert!(used(work.part_scores()).iter().all(|s| *s >= 95));
    });
}

#[test]
fn a_careless_player_scores_less_in_each_item() {
    for_all(some_jobs(), |item, leather| {
        let mut work = start(item, leather);
        finish(&mut work, &Player { error_mm: 1.5, tension: 1.3 });
        let scores = work.part_scores();
        assert!((30..=70).contains(&scores.cuts.unwrap()), "{item} {leather}: {scores:?}");
        for score in [scores.holes, scores.stitches].into_iter().flatten() {
            assert!(score < 60, "{item} {leather}: {scores:?}");
        }
    });
}

#[test]
fn a_saved_item_continues_in_the_middle_of_each_part() {
    let player = Player { error_mm: 0.6, tension: 1.1 };
    for_all(some_jobs(), |item, leather| {
        let mut work = start(item, leather);
        while work.step().is_some() {
            let gestures = robot::gestures(&work, &player);
            for g in &gestures[..gestures.len() / 2] {
                work.apply(g.clone()).unwrap();
            }
            work.apply(Gesture::Lift).unwrap();
            let copy = ItemWork::from_text(&work.to_text()).unwrap();
            assert_eq!(copy, work);
            assert_eq!((copy.part(), copy.progress()), (work.part(), work.progress()));
            play_step(&mut work, &player);
            work.apply(Gesture::NextStep).unwrap();
        }
        let copy = ItemWork::from_text(&work.to_text()).unwrap();
        assert_eq!(copy.part_scores(), work.part_scores());
    });
}

#[test]
fn each_part_has_a_tool_from_the_item_data_and_a_text() {
    for (item, leather) in all_jobs() {
        for step in catalog().job(item, leather).unwrap().steps() {
            for part in parts_of(step) {
                assert!(
                    step.action.kind() == StepKind::Decorate
                        || part.tool.is_none_or(|t| step.tools.iter().any(|s| s == t))
                );
                assert_eq!(part.text().is_some(), part.count > 1, "{item} {}", step.id);
                assert!(part.work != Work::Glue || part.tool == Some("glue_brush"));
            }
        }
    }
}

#[test]
fn a_step_with_parts_goes_from_part_to_part() {
    let mut work = start("flap_purse", "veg_tan");
    until(&mut work, StepKind::AddLining);
    let step = work.step().unwrap();
    assert_eq!((work.active_piece(), work.tool()), (Some("back"), Some("glue_brush")));
    assert!(matches!(work.target(), Target::Area { .. }));
    assert!(matches!(work.apply(Gesture::NextStep), Err(Refused::TooEarly(_))));
    assert!(matches!(next(&mut work), Change::PartDone(95..)));

    assert_eq!(work.step(), Some(step));
    assert_eq!(work.step_score(&step.id), None);
    assert_eq!((work.active_piece(), work.tool()), (Some("back_lining"), Some("bone_folder")));
    assert!(matches!(work.target(), Target::PressArea { .. }));
    let at = Point::default();
    assert_eq!(work.apply(Gesture::Cover { at, pressure: 0.8 }), Err(Refused::WrongGesture));
    // The glue is on the leather.
    assert_eq!(work.apply(Gesture::Back), Err(Refused::CannotGoBack));
    assert_eq!(work.apply(Gesture::Skip), Err(Refused::NotOptional));
    assert!(matches!(next(&mut work), Change::StepDone(95..)));
    assert!(work.step_score(&step.id).unwrap() >= 95);
}

/// Air stays below a lining that is pressed from one side to the other.
#[test]
fn a_lining_needs_a_press_from_the_centre() {
    let mut good = start("flap_purse", "veg_tan");
    until(&mut good, StepKind::AddLining);
    next(&mut good);
    let mut bad = good.clone();
    let Target::PressArea { piece, outline } = bad.target() else { panic!() };
    let mut places: Vec<Point> = robot::gestures(&bad, &Player::PERFECT)
        .into_iter()
        .filter_map(|g| if let Gesture::Press { at, .. } = g { Some(at) } else { None })
        .collect();
    places.sort_by(|a, b| a.x.total_cmp(&b.x));
    for at in places {
        bad.apply(Gesture::Press { at, pressure: 0.8 }).unwrap();
    }
    play_step(&mut good, &Player::PERFECT);
    assert_eq!((good.progress(), bad.progress()), (1.0, 1.0));
    assert!(good.piece_view(&piece).bubbles.is_empty());
    let bubbles = bad.piece_view(&piece).bubbles;
    assert!(!bubbles.is_empty());
    assert!(bubbles.iter().all(|b| leather_core::polygon_contains(&outline, *b)));
    let score = |work: &mut ItemWork| match work.apply(Gesture::NextStep) {
        Ok(Change::StepDone(score)) => score,
        other => panic!("{other:?}"),
    };
    let (good, bad) = (score(&mut good), score(&mut bad));
    assert!(good >= 95 && bad < 85, "{good} {bad}");
}

/// The glasses case is folded and glued before the holes, so one hit goes through the two sides.
#[test]
fn one_hit_goes_through_edges_that_lie_on_each_other() {
    let mut work = start("glasses_case", "veg_tan");
    until(&mut work, StepKind::PunchSeam);
    let job = work.job();
    let seam = job.seam("side").unwrap();
    let count = job.hole_count(seam);
    let Target::Hits(hits) = work.target() else { panic!() };
    assert_eq!(hits.len(), count);
    // Each hole is 1 mm too near to the edge.
    let outline = &job.piece("body").unwrap().outline.0;
    for hit in &hits {
        let edge: Vec<Point> = outline.iter().chain(outline.first()).copied().collect();
        let near = leather_core::nearest_on_path(hit.at, &edge).unwrap().at;
        let at = hit.at.lerp(near, 1.0 / hit.at.distance(near));
        work.apply(Gesture::Hit { at, angle_rad: hit.angle_rad, force: 0.9 }).unwrap();
    }
    let holes = work.piece_view("body").holes;
    assert_eq!(holes.len(), 2 * count);
    let edge: Vec<Point> = outline.iter().chain(outline.first()).copied().collect();
    for hole in &holes {
        let distance = distance_to_path(hole.at, &edge);
        assert!((distance - 3.0).abs() < 0.3, "{hole:?}: {distance}");
    }
    // The two sides are a mirror image, because the case is folded in the centre.
    for (a, b) in holes[..count].iter().zip(&holes[count..]) {
        assert!((a.at.x + b.at.x).abs() < 0.1 && (a.at.y - b.at.y).abs() < 0.1, "{a:?} {b:?}");
        let slant = (a.angle_rad + b.angle_rad).rem_euclid(std::f32::consts::PI);
        assert!(slant.min(std::f32::consts::PI - slant) < 0.01, "{a:?} {b:?}");
    }
}

/// The belt is open while the player makes the holes, so each row needs its own holes.
#[test]
fn edges_that_are_apart_get_their_own_holes() {
    let mut work = start("belt", "veg_tan");
    until(&mut work, StepKind::Stitch);
    let job = work.job();
    let count = job.hole_count(job.seam("keeper_join").unwrap());
    assert_eq!(work.piece_view("keeper").holes.len(), 2 * count);
    play_step(&mut work, &Player::PERFECT);
    // A cross stitch goes over the edge: two entries for each stitch on each end.
    let stitches = work.piece_view("keeper").stitches;
    assert_eq!(stitches.len(), 2 * 2 * (count - 1));
    assert!(stitches.iter().all(|(a, b, _)| a.x.abs() > 40.0 && a.x * b.x > 0.0));
}

#[test]
fn a_zip_tape_lies_along_the_edges_of_its_opening() {
    for (item, leather, paths, least_mm) in [
        ("clutch", "veg_tan", 2, 180.0),
        ("zip_wallet", "veg_tan", 2, 380.0),
        ("travel_bag", "veg_tan", 2, 600.0),
        ("shoulder_bag", "veg_tan", 2, 280.0),
    ] {
        let leathers = &catalog().item(item).unwrap().leathers;
        let known = leathers.iter().any(|s| s.leather == leather);
        let leather = if known { leather } else { &leathers[0].leather };
        let mut work = start(item, leather);
        until(&mut work, StepKind::SetZip);
        assert_eq!(work.part().unwrap().work, Work::Glue);
        next(&mut work);
        assert_eq!(work.part().unwrap().work, Work::Tape);
        let Target::Paths(lines) = work.target() else { panic!() };
        let lengths: Vec<f32> = lines.iter().map(|l| leather_core::path_length(&l.path)).collect();
        assert_eq!(lines.len(), paths, "{item}: {lengths:?}");
        assert!(lengths.iter().all(|l| *l >= least_mm), "{item}: {lengths:?}");
        next(&mut work);
    }
}

/// The fold of the collar is not a fold of the front.
#[test]
fn the_front_zip_of_a_jacket_is_only_on_the_front_edge() {
    let mut work = start("jacket", &catalog().item("jacket").unwrap().leathers[0].leather);
    while work.step().unwrap().id != "front_zip" {
        next(&mut work);
    }
    next(&mut work);
    let Target::Paths(lines) = work.target() else { panic!() };
    let [line] = &lines[..] else { panic!("{} lines", lines.len()) };
    let (low, high) = leather_data::shape::bounds(&line.path);
    assert!(high.x - low.x < 1.0 && high.y - low.y > 550.0, "{low:?} {high:?}");
}

#[test]
fn a_side_panel_is_clipped_at_the_centre_and_the_ends_first() {
    let mut work = start("satchel", "bridle");
    until(&mut work, StepKind::JoinPanel);
    next(&mut work);
    let Target::Hits(hits) = work.target() else { panic!() };
    let (centre, a, b) = (hits[0].at, hits[1].at, hits[2].at);
    let farthest = hits.iter().map(|h| h.at.distance(centre)).fold(0.0, f32::max);
    assert!(a.distance(centre) > 0.7 * farthest && b.distance(centre) > 0.7 * farthest);
    assert_eq!(work.tool(), None);
    next(&mut work);
}

#[test]
fn the_other_glove_gets_the_same_work() {
    let gloves = catalog().item("gloves").unwrap();
    let mut work = start("gloves", &gloves.leathers[0].leather);
    let Target::Layout { pieces } = work.target() else { panic!() };
    assert_eq!(pieces.iter().filter(|p| *p == "trank").count(), 1);
    until(&mut work, StepKind::TurnOut);
    // A glover's needle makes its own holes.
    let view = work.piece_view("trank");
    assert!(view.holes.is_empty() && view.stitches.len() > 200);
    let Target::Hits(tips) = work.target() else { panic!() };
    assert!(tips.iter().any(|t| t.piece == "thumb"));
    assert!((4..30).contains(&tips.len()), "{}", tips.len());
}

#[test]
fn a_boot_is_wet_pulled_and_pressed_on_the_last() {
    let boots = catalog().item("ankle_boots").unwrap();
    let mut work = start("ankle_boots", &boots.leathers[0].leather);
    let mut seen = Vec::new();
    while let Some(step) = work.step() {
        if step.action.kind() == StepKind::LastShape {
            seen.push(work.part().unwrap().work);
        }
        next(&mut work);
    }
    use Work::*;
    assert_eq!(seen, [Last, Glue, Flatten, Wet, Last, BendOut]);
    let view = work.piece_view("vamp");
    assert!(!view.pulls.is_empty() && !view.pressed.is_empty() && view.wet.is_empty());
}

#[test]
fn a_braid_takes_its_strands_from_the_two_sides_in_turn() {
    let mut work = start("rawhide_key_ring", "rawhide");
    until(&mut work, StepKind::Braid);
    let Target::Pulls { places, .. } = work.target() else { panic!() };
    assert!((25..60).contains(&places.len()), "{}", places.len());
    assert!(places.windows(2).all(|p| p[0].at.y * p[1].at.y < 0.0 && p[0].at.x < p[1].at.x));
    for _ in 0..5 {
        work.apply(Gesture::Pull { tension: 1.1 }).unwrap();
    }
    work.apply(Gesture::FinishRow).unwrap();
    assert_eq!(work.progress(), 1.0);
    assert_eq!(work.piece_view("strand_a").pulls.len(), places.len());
    work.apply(Gesture::NextStep).unwrap();
    assert!((75..=85).contains(&work.step_score("braid").unwrap()));
}

#[test]
fn damp_leather_is_dry_after_the_shape_is_made() {
    let mut work = start("mate_cup_cover", "veg_tan");
    until(&mut work, StepKind::WetForm);
    next(&mut work);
    let view = work.piece_view("sleeve");
    assert!(!view.wet.is_empty() && view.pressed.is_empty());
    next(&mut work);
    let view = work.piece_view("sleeve");
    assert!(view.wet.is_empty() && !view.pressed.is_empty());
}

#[test]
fn a_strap_with_slits_needs_two_sets_of_six_crossings() {
    let mut work = start("braided_bracelet", "veg_tan");
    until(&mut work, StepKind::Braid);
    let Target::Pulls { places, .. } = work.target() else { panic!() };
    assert_eq!(places.len(), 12);
}
