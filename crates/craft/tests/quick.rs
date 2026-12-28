//! The game can finish a step that the player knows, at the player's own quality.

use craft::robot::{Player, gestures, play_step};
use craft::*;

/// The start of the first step that uses this tool.
fn at_tool(item: &str, tool: &str) -> ItemWork {
    let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
    while work.tool() != Some(tool) {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    work
}

/// Works until this part of the step is done.
fn play_part(work: &mut ItemWork, player: &Player, part: f32) {
    for _ in 0..100 {
        for gesture in gestures(work, player) {
            if work.progress() >= part {
                work.apply(Gesture::Lift).unwrap();
                return;
            }
            work.apply(gesture).unwrap();
        }
    }
    panic!("no progress");
}

/// A player with a small error in each kind of tool.
const CAREFUL: Player = Player { error_mm: 0.4, tension: 1.1 };
const TOOLS: [&str; 5] =
    ["scratch_awl", "craft_knife", "stitching_chisel_4mm", "harness_needles", "glue_brush"];

#[test]
fn a_new_kind_of_step_needs_all_work_of_the_player() {
    for tool in ["scratch_awl", "craft_knife", "wood_burnisher"] {
        let mut work = at_tool("key_fob", tool);
        play_part(&mut work, &CAREFUL, 0.9);
        assert!(!work.can_finish(0), "{tool}");
    }
}

/// The wet leather of a mate cup is large.
#[test]
fn a_large_new_surface_needs_only_a_good_start() {
    let mut work = at_tool("mate_cup_cover", "water_sponge");
    while work.step().unwrap().id != "shape" {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    play_part(&mut work, &Player::PERFECT, 0.3);
    assert!(!work.can_finish(0));
    play_part(&mut work, &Player::PERFECT, 0.8);
    assert!(work.can_finish(0));
}

/// The rim has more than 100 holes. After 20 good ones the player knows how to do it.
#[test]
fn a_long_new_step_needs_only_a_good_start() {
    for tool in ["stitching_chisel_4mm", "harness_needles"] {
        let mut work = at_tool("card_holder", tool);
        play_part(&mut work, &CAREFUL, 0.05);
        assert!(!work.can_finish(0), "{tool} {}", work.progress());
        play_part(&mut work, &CAREFUL, 0.4);
        assert!(work.can_finish(0), "{tool}");
    }
}

#[test]
fn the_second_coat_comes_only_after_a_good_first_one() {
    // With very light pressure, the colour is weak.
    for (pressure, wanted) in [(0.8, true), (0.2, false)] {
        let mut work = at_tool("luggage_tag", "wool_dauber");
        let piece = work.active_piece().unwrap().to_string();
        assert_eq!(work.piece_for_next_coat(), None);
        // The tag has three pieces with two coats each.
        let coat = gestures(&work, &Player::PERFECT);
        for gesture in coat {
            if work.progress() < 0.16 {
                assert_eq!(work.piece_for_next_coat(), None);
            }
            let Gesture::Cover { at, .. } = gesture else { break };
            work.apply(Gesture::Cover { at, pressure }).unwrap();
        }
        assert_eq!(work.piece_for_next_coat(), wanted.then_some(piece), "{:?}", work.score_now());
    }
    // One coat is sufficient for an edge without paint.
    let mut work = at_tool("key_fob", "wood_burnisher");
    play_part(&mut work, &CAREFUL, 0.8);
    assert_eq!(work.piece_for_next_coat(), None);
}

#[test]
fn more_skill_needs_less_work() {
    for tool in TOOLS {
        let mut work = at_tool("card_holder", tool);
        assert!(!work.can_finish(MOST_SKILL), "{tool}: the player did nothing yet");
        play_part(&mut work, &CAREFUL, 0.16);
        assert!(work.can_finish(MOST_SKILL), "{tool}: {}", work.progress());
        play_part(&mut work, &CAREFUL, 0.55);
        assert!(work.can_finish(1), "{tool}: {}", work.progress());
        play_step(&mut work, &CAREFUL);
        assert!(!work.can_finish(MOST_SKILL), "{tool}: nothing is left");
    }
}

#[test]
fn bad_work_does_not_finish_by_itself() {
    let mut work = at_tool("card_holder", "scratch_awl");
    play_part(&mut work, &Player { error_mm: 1.4, tension: 1.0 }, 0.6);
    assert!(work.score_now().unwrap() < 70);
    assert!(!work.can_finish(MOST_SKILL));
}

#[test]
fn patterns_have_no_quick_finish() {
    let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
    let first = gestures(&work, &Player::PERFECT).remove(0);
    work.apply(first).unwrap();
    assert!(work.progress() > 0.1 && !work.can_finish(MOST_SKILL));
}

#[test]
fn the_rest_has_the_quality_of_the_player() {
    for tool in TOOLS {
        for player in [Player::PERFECT, CAREFUL] {
            let mut alone = at_tool("card_holder", tool);
            play_step(&mut alone, &player);
            let alone = alone.score_now().unwrap();

            let mut work = at_tool("card_holder", tool);
            play_part(&mut work, &player, 0.3);
            let hand = work.same_hand();
            play_step(&mut work, &hand);
            let score = work.score_now().unwrap();
            assert!(score.abs_diff(alone) <= 8, "{tool}: {score}, not {alone}");
        }
    }
}

/// The pattern of the key fob on a sheet with a flaw at its right end.
fn on_a_flaw(space_mm: f32) -> ItemWork {
    let mut work = ItemWork::start("key_fob", "veg_tan", "AB").unwrap();
    let sheet = work.job().sheet();
    let place = &sheet.pieces[0];
    let good = GoodPlace { piece: place.piece.clone(), at: place.at, turned: place.turned };
    let hide = Hide {
        id: 1,
        width_mm: sheet.width_mm + space_mm,
        height_mm: sheet.height_mm + space_mm,
        good: vec![good],
        flaws: vec![Flaw { at: place.at, radius_mm: 3.0 }],
        used: Vec::new(),
    };
    work.set_hide(hide).unwrap();
    play_step(&mut work, &Player::PERFECT);
    work
}

#[test]
fn the_player_avoids_a_flaw_only_when_a_better_place_is_near() {
    let mut work = on_a_flaw(60.0);
    let flaw = work.hide().unwrap().flaws[0].at;
    assert!(work.can_go_next() && work.has_flaw_under_pattern());
    assert_eq!(work.flaw_to_avoid(), Some(flaw));
    let place = work.hide().unwrap().good[0].clone();
    let at = leather_core::Point { x: place.at.x, y: place.at.y + 40.0 };
    work.apply(Gesture::Place { piece: place.piece, at, turn_deg: 0.0 }).unwrap();
    assert!(!work.has_flaw_under_pattern());
    assert_eq!((work.flaw_to_avoid(), work.score_now()), (None, Some(100)));

    // This sheet has space only for the pattern.
    let work = on_a_flaw(0.0);
    assert!(work.has_flaw_under_pattern() && work.flaw_to_avoid().is_none());
}
