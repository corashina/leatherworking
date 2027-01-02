//! The guide must be correct in each step of each item.

use craft::robot::{Player, gestures, play_step};
use craft::*;
use leather_data::catalog;

/// Each item in the first leather that fits.
fn works() -> impl Iterator<Item = ItemWork> {
    catalog().items.iter().map(|item| {
        let leathers = catalog().leathers.iter();
        let start = |l: &leather_data::Leather| ItemWork::start(&item.id, &l.id, "AB").ok();
        leathers.filter_map(start).next().expect("one leather fits")
    })
}

/// Calls `check` at the start of each part of each step.
fn each_part(mut work: ItemWork, mut check: impl FnMut(&ItemWork)) {
    while work.step().is_some() {
        check(&work);
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
}

#[test]
fn the_tray_always_has_the_correct_tool() {
    for work in works() {
        let mut trays: Vec<Vec<&str>> = Vec::new();
        let item = work.item().to_string();
        let (mut last, mut changes) = (None, 0);
        each_part(work, |work| {
            let tray = work.tray();
            if last != work.tool() && work.tool().is_some() {
                (last, changes) = (work.tool(), changes + 1);
            }
            assert!(tray.len() <= TRAY, "{item}: {tray:?}");
            assert!(tray.len() >= 4, "{item}: {tray:?}");
            if let Some(tool) = work.tool() {
                assert!(tray.contains(&tool), "{item}: {tool} is not in {tray:?}");
                assert!(tray.iter().all(|tool| work.all_tools().contains(tool)), "{item}");
                let correct = tray.iter().filter(|t| work.fit(t) == Fit::Correct).count();
                assert_eq!(correct, 1, "{item}");
            }
            if trays.last() != Some(&tray) {
                trays.push(tray);
            }
        });
        // The player uses a tray for three tools or more, then a new one comes.
        assert!(trays.len() * 3 <= changes, "{item}: {} trays, {changes} tools", trays.len());
    }
}

#[test]
fn the_mallet_only_helps_the_chisel() {
    let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
    while work.tool() != Some("stitching_chisel_4mm") {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    assert_eq!(work.fit("stitching_chisel_4mm"), Fit::Correct);
    assert_eq!(work.fit("mallet"), Fit::Helper);
    assert_eq!(work.fit("glue_brush"), Fit::Wrong);
}

#[test]
fn the_amount_goes_from_nothing_to_all() {
    for work in works() {
        let item = work.item().to_string();
        each_part(work, |work| {
            let before = work.amount().unwrap();
            assert_eq!(before.done, 0, "{item} {:?}: {before:?}", work.step());
            let mut done = work.clone();
            play_step(&mut done, &Player::PERFECT);
            let after = done.amount().unwrap();
            assert!(after.all > 0 && after.done == after.all, "{item}: {after:?}");
            assert_eq!((before.all, before.unit), (after.all, after.unit), "{item}");
        });
    }
}

#[test]
fn a_hole_is_counted_one_time() {
    let mut work = ItemWork::start("key_fob", "veg_tan", "AB").unwrap();
    while work.tool() != Some("round_hole_punch") {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    assert_eq!(work.amount(), Some(Amount { done: 0, all: 4, unit: Unit::Holes }));
    let first = gestures(&work, &Player::PERFECT).remove(0);
    work.apply(first).unwrap();
    assert_eq!(work.amount(), Some(Amount { done: 1, all: 4, unit: Unit::Holes }));
}

#[test]
fn the_example_works_and_does_not_change_the_item() {
    for work in works() {
        let item = work.item().to_string();
        each_part(work, |work| {
            let example = work.example();
            assert!(!example.is_empty(), "{item}: {:?}", work.step());
            let mut copy = work.clone();
            for gesture in example {
                copy.apply(gesture).unwrap();
            }
            assert!(copy.progress() > 0.0, "{item}: {:?}", work.step());
        });
    }
}

#[test]
fn the_example_continues_where_the_player_stopped() {
    let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
    while work.tool() != Some("stitching_chisel_4mm") {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    for gesture in gestures(&work, &Player::PERFECT).into_iter().take(7) {
        work.apply(gesture).unwrap();
    }
    let next = work.next_hit().unwrap();
    let [Gesture::Hit { at, .. }] = work.example()[..] else { panic!("one hit") };
    assert!(at.distance(next.at) < 0.01);
}

/// The place where the work goes on, as the screen shows it.
fn shown_place(work: &ItemWork) -> Option<leather_core::Point> {
    let next = work.next_place().map(|next| next.at);
    next.or_else(|| work.open_surface()).or_else(|| work.open_pattern(&work.sheet()))
}

#[test]
fn the_player_always_sees_where_the_work_goes_on() {
    for work in works() {
        let item = work.item().to_string();
        each_part(work, |work| {
            // For a design, the cards show what to do.
            if matches!(work.target(), Target::Design { .. }) {
                return;
            }
            let id = &work.step().unwrap().id;
            let all = gestures(work, &Player::PERFECT);
            // The player stops at different places.
            for part in 0..6 {
                let mut work = work.clone();
                for gesture in all.iter().take(all.len() * part / 6) {
                    work.apply(gesture.clone()).unwrap();
                }
                work.apply(Gesture::Lift).unwrap();
                // `bench` puts the pieces of other leathers aside.
                let is_aside =
                    matches!(work.target(), Target::Layout { .. })
                        && work.sheet().pieces.iter().all(|on_sheet| {
                            work.placed().iter().any(|(id, ..)| *id == on_sheet.piece)
                        });
                let is_shown = shown_place(&work).is_some();
                assert!(is_shown || is_aside || work.can_go_next(), "{item} {id}: {part} of 6");
            }
        });
    }
}

#[test]
fn work_at_the_shown_place_completes_a_surface() {
    let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
    while work.open_surface().is_none() {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    for _ in 0..2000 {
        let Some(at) = work.open_surface() else { break };
        let before = work.progress();
        work.apply(Gesture::Cover { at, pressure: 0.7 }).unwrap();
        assert!(work.progress() > before, "{at:?} has work already");
    }
    assert!(work.can_go_next());
}
