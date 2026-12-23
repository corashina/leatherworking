//! The exercises, and the feedback after them.

use craft::robot::{Player, Style, finish, gestures, play_step};
use craft::{Change, Feedback, Gesture, ItemWork, MarkKind, Refused};
use leather_core::Point;
use leather_data::{StepKind, catalog};

fn start(exercise: &str) -> ItemWork {
    ItemWork::start(exercise, "veg_tan", "AB").unwrap()
}

/// Plays an exercise, but changes each gesture before.
fn play(exercise: &str, change: impl Fn(usize, Gesture) -> Gesture) -> Feedback {
    let mut work = start(exercise);
    while work.step().is_some() {
        let mut n = 0;
        while work.progress() < 1.0 {
            for gesture in gestures(&work, &Player::PERFECT) {
                work.apply(change(n, gesture)).unwrap();
                n += 1;
            }
        }
        work.apply(Gesture::NextStep).unwrap();
    }
    work.feedback()
}

fn first(feedback: &Feedback) -> &str {
    feedback.change.first().map_or("", |f| &f.text)
}

#[test]
fn each_exercise_starts_at_its_technique_and_can_be_perfect() {
    assert_eq!(catalog().exercises.len(), 10);
    for exercise in &catalog().exercises {
        let id = exercise.item.id.as_str();
        let mut work = start(id);
        assert_eq!(work.step().unwrap().id, exercise.practise[0], "{id}");
        assert_eq!(work.own_steps().len(), exercise.practise.len());
        assert_eq!(work.apply(Gesture::Back), Err(Refused::CannotGoBack), "{id}");
        assert!(work.feedback() == Feedback::default(), "{id}: nothing is done yet");
        assert_eq!(ItemWork::from_text(&work.to_text()).as_ref(), Ok(&work));
        assert_eq!(finish(&mut work, &Player::PERFECT), Change::ItemDone);
        let feedback = work.feedback();
        assert!(feedback.change.is_empty(), "{id}: {:?}", feedback.change);
        assert!(!feedback.good.is_empty(), "{id}");
    }
}

#[test]
fn the_score_of_an_exercise_uses_only_its_technique() {
    let mut work = start("practice_stitch");
    finish(&mut work, &Player { error_mm: 0.0, tension: 0.8 });
    let scores = work.part_scores();
    assert_eq!((scores.stitches, scores.cuts, scores.holes), (Some(60), None, None));
}

#[test]
fn a_cut_beside_the_line_tells_the_side_and_the_distance() {
    for (error_mm, side) in [(1.0, "inside"), (-1.0, "outside")] {
        let mut work = start("practice_round_cut");
        finish(&mut work, &Player { error_mm, tension: 1.0 });
        let feedback = work.feedback();
        let text = first(&feedback);
        assert!(text.contains(side) && text.contains("1.0 mm"), "{text}");
        let marks = &feedback.change[0].marks;
        assert!(marks.iter().any(|m| m.kind == MarkKind::Change && m.line.len() > 100));
        assert!(marks.iter().any(|m| m.kind == MarkKind::Exact));
    }
}

#[test]
fn a_cut_with_waves_tells_it() {
    let feedback = play("practice_straight_cut", |n, gesture| match gesture {
        Gesture::Follow { at } => {
            let away = 1.2 * (n as f32 / 4.0).sin();
            Gesture::Follow { at: Point { x: at.x + away, y: at.y + away } }
        }
        other => other,
    });
    assert!(first(&feedback).contains("from side to side"), "{}", first(&feedback));
}

#[test]
fn a_stitch_line_tells_the_distance_from_the_edge() {
    // The lower edge: more y is farther from it.
    for (move_mm, side) in [(0.8, "too far from"), (-0.8, "too near to")] {
        let feedback = play("practice_stitch_line", |_, gesture| match gesture {
            Gesture::Follow { at } => Gesture::Follow { at: Point { y: at.y + move_mm, ..at } },
            other => other,
        });
        assert!(first(&feedback).contains(side), "{}", first(&feedback));
    }
}

#[test]
fn holes_tell_each_kind_of_error() {
    let hit = |change: fn(usize, &mut Point, &mut f32, &mut f32)| {
        play("practice_holes", move |n, gesture| match gesture {
            Gesture::Hit { mut at, mut angle_rad, mut force } => {
                change(n, &mut at, &mut angle_rad, &mut force);
                Gesture::Hit { at, angle_rad, force }
            }
            other => other,
        })
    };
    let weak = hit(|n, _, _, force| *force = if n < 4 { 0.2 } else { 0.9 });
    assert_eq!(first(&weak), "4 of 15 holes are only part open.");
    let rings = weak.change[0].marks.iter().filter(|m| m.kind == MarkKind::Change);
    assert_eq!(rings.count(), 4);
    let turned = hit(|n, _, angle, _| *angle += if n % 2 == 0 { 0.5 } else { 0.0 });
    assert_eq!(first(&turned), "8 of 15 holes are turned, by up to 29 degrees.");
    let beside = hit(|_, at, _, _| at.y += 0.6);
    assert_eq!(first(&beside), "15 of 15 holes are beside the line, by up to 0.6 mm.");
    let spaces = hit(|n, at, _, _| at.x += if n % 2 == 0 { 0.5 } else { -0.5 });
    assert_eq!(first(&spaces), "The spaces are not equal. They go from 3.0 to 5.0 mm.");
    // The other topics are good.
    assert_eq!((spaces.change.len(), spaces.good.len()), (1, 3));
}

#[test]
fn stitches_tell_loose_tight_and_uneven() {
    let pull = |tension: fn(usize) -> f32| {
        play("practice_stitch", move |n, gesture| match gesture {
            Gesture::Pull { .. } => Gesture::Pull { tension: tension(n) },
            other => other,
        })
    };
    assert_eq!(first(&pull(|_| 0.7)), "14 of 14 stitches are loose.");
    assert_eq!(first(&pull(|_| 1.3)), "14 of 14 stitches are too tight.");
    let uneven = pull(|n| if n % 2 == 0 { 0.8 } else { 1.2 });
    assert_eq!(first(&uneven), "The tension changes: 7 stitches are loose and 7 are too tight.");
    assert_eq!(uneven.change[0].change, "Pull with the same force each time.");
    assert_eq!(uneven.change[0].marks.len(), 5, "more marks hide the leather");
}

#[test]
fn a_gap_on_the_edge_has_a_mark() {
    let mut work = start("practice_edge");
    // The player stops before the end of the edge.
    let all = gestures(&work, &Player::PERFECT);
    let part = all.len() * 82 / 100;
    for gesture in all.into_iter().take(part) {
        work.apply(gesture).unwrap();
    }
    assert!(work.can_go_next() && work.progress() < 1.0);
    work.apply(Gesture::NextStep).unwrap();
    finish(&mut work, &Player::PERFECT);
    let feedback = work.feedback();
    let gap = &feedback.change[0];
    assert_eq!((gap.kind, gap.step), (StepKind::Sand, "Sand the edge"));
    assert!(gap.text.contains("is not done"), "{}", gap.text);
    // The edge goes from the right to the left.
    assert!(gap.marks[0].line.iter().all(|p| p.x < -20.0 && p.y == 25.0), "{:?}", gap.marks);
}

/// `AGENTS.md`: sentences of 20 words or less. An item also gets feedback, with no strange number.
#[test]
fn items_get_short_sentences() {
    // These have all kinds of steps.
    let ids = ["key_fob", "folding_wallet", "zip_wallet", "knife_sheath", "gloves", "ankle_boots"];
    let mut kinds = Vec::new();
    for id in ids.into_iter().chain(["satchel", "rawhide_key_ring", "notebook_cover"]) {
        let item = catalog().item(id).unwrap();
        let mut work = ItemWork::start(id, &item.leathers[0].leather, "AB").unwrap();
        while let Some(step) = work.step() {
            kinds.push(step.action.kind());
            play_step(&mut work, &Player { error_mm: 0.7, tension: 1.2 });
            work.apply(Gesture::NextStep).unwrap();
        }
        let feedback = work.feedback();
        assert!(!feedback.change.is_empty(), "{id}");
        for finding in feedback.good.iter().chain(&feedback.change) {
            assert!(finding.loss.is_finite() && !finding.step.is_empty());
            for sentence in format!("{} {}", finding.text, finding.change).split(". ") {
                assert!(sentence.split_whitespace().count() <= 20, "{sentence}");
                assert!(!sentence.contains("NaN") && !sentence.contains("inf "), "{sentence}");
            }
        }
    }
    for kind in StepKind::ALL {
        assert!(kinds.contains(&kind), "no item in this test has {kind:?}");
    }
}

#[test]
fn the_feedback_reads_a_carved_design() {
    for (design, player, bad) in [
        ("heart", Player::PERFECT, None),
        ("basket", Player::PERFECT, None),
        ("heart", Player { error_mm: 0.8, tension: 1.0 }, Some("side to side")),
    ] {
        let mut work = ItemWork::start("coaster", "veg_tan", "AB").unwrap();
        let style = Style { design: Some(design.into()), ..Default::default() };
        while let Some(step) = work.step() {
            style.select(&mut work);
            let is_design = step.action.kind() == StepKind::Decorate;
            play_step(&mut work, if is_design { &player } else { &Player::PERFECT });
            work.apply(Gesture::NextStep).unwrap();
        }
        let feedback = work.feedback();
        match bad {
            None => {
                assert!(feedback.change.is_empty(), "{design}: {:?}", feedback.change);
                assert!(feedback.good.iter().any(|f| f.kind == StepKind::Decorate));
            }
            Some(text) => assert!(first(&feedback).contains(text), "{}", first(&feedback)),
        }
    }
}
