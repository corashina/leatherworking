//! Carve and stamp a design by hand.

use craft::robot::{Player, Style, finish, gestures, play_step};
use craft::{Change, Gesture, ItemWork, Target, Work};
use leather_core::Point;
use leather_data::{DESIGNS, DesignKind, Laid, StepKind, catalog, find_design};

const ITEM: &str = "coaster";

/// The item before its first `decorate` step.
fn before(item: &str) -> ItemWork {
    let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
    while work.step().unwrap().action.kind() != StepKind::Decorate {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    work
}

fn with(item: &str, design: &str) -> ItemWork {
    let mut work = before(item);
    Style { design: Some(design.into()), ..Default::default() }.select(&mut work);
    work
}

/// Works until the part `until` is open.
fn play_to(work: &mut ItemWork, until: Work) {
    while work.part().unwrap().work != until {
        play_step(work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
}

fn piece(work: &ItemWork) -> &'static str {
    work.pieces_in_work()[0]
}

#[test]
fn each_design_can_be_made_where_it_fits() {
    for item in &catalog().items {
        let job = catalog().job(&item.id, "veg_tan");
        let Ok(job) = job else { continue };
        if !job.steps().any(|s| s.action.kind() == StepKind::Decorate) {
            continue;
        }
        let start = before(&item.id);
        let Target::Design { space, laid: None, .. } = start.target() else { panic!() };
        assert!(!start.can_go_next());
        for design in DESIGNS.iter().filter(|d| d.fits(&space)) {
            let mut work = with(&item.id, design.id);
            let (id, on) = (work.step().unwrap().id.clone(), piece(&work));
            let mut tools = Vec::new();
            while work.step().is_some_and(|s| s.id == id) {
                if let Some(tool) = work.tool() {
                    assert!(work.tray().contains(&tool), "{} {}: {tool}", item.id, design.id);
                    tools.push(tool);
                }
                assert_eq!(work.active_piece(), Some(on));
                play_step(&mut work, &Player::PERFECT);
                let copy = ItemWork::from_text(&work.to_text()).unwrap();
                assert!(copy.has_same_past(&work));
                work.apply(Gesture::NextStep).unwrap();
            }
            assert_eq!(work.decorations(), [design.id], "{}", item.id);
            assert!(
                work.step_score(&id).unwrap() >= 90,
                "{} {:?}",
                design.id,
                work.step_score(&id)
            );
            for tool in design.tools() {
                assert!(tools.contains(&tool), "{} needs {tool}, has {tools:?}", design.id);
            }
            let carving = work.piece_view(on).carving;
            match design.kind {
                DesignKind::Picture => {
                    let has_ground = design.tools().contains(&"background_stamp");
                    assert!(!carving.cuts.is_empty() && carving.ground.is_empty() != has_ground);
                    assert!(!carving.pressed.is_empty() && carving.stamps.is_empty());
                }
                DesignKind::Pattern => assert!(carving.stamps.len() + carving.cuts.len() > 1),
            }
        }
    }
}

#[test]
fn the_player_can_skip_the_design() {
    let mut work = before(ITEM);
    let on = piece(&work);
    let step = work.step().unwrap().id.clone();
    work.apply(Gesture::Skip).unwrap();
    assert_ne!(work.step().unwrap().id, step);
    assert_eq!(work.piece_view(on).carving, Default::default());
    assert_eq!((work.decorations().len(), work.step_score(&step)), (0, None));
    let work = ItemWork::from_text(&work.to_text()).unwrap();
    assert!(!work.is_complete(&step));
}

#[test]
fn a_design_stays_in_its_space() {
    let mut work = before(ITEM);
    let Target::Design { space, .. } = work.target() else { panic!() };
    let far = Laid { at: Point { x: 900.0, y: -900.0 }, turn_deg: -30.0, scale: 7.0 };
    work.apply(Gesture::Design { id: "heart".into(), laid: far }).unwrap();
    let (low, high) = space.corners();
    for p in work.drawing().unwrap().cuts.iter().flat_map(|c| &c.path) {
        assert!(p.x > low.x - 0.1 && p.x < high.x + 0.1, "{p:?}");
        assert!(p.y > low.y - 0.1 && p.y < high.y + 0.1, "{p:?}");
    }
    let Target::Design { laid: Some((id, laid)), .. } = work.target() else { panic!() };
    assert_eq!((id.as_str(), laid.turn_deg, laid.scale), ("heart", 330.0, 1.0));
    assert!(ItemWork::from_text(&work.to_text()).is_ok());
    let wrong = Gesture::Design { id: "house".into(), laid };
    assert!(work.apply(wrong).is_err());
    // A saved design outside of the space is damaged.
    let text = work.to_text();
    let at = serde_json::to_string(&laid.at).unwrap();
    assert!(text.contains(&at), "{at} {text}");
    let damaged = text.replace(&at, "[43.0,20.0]");
    assert!(ItemWork::from_text(&damaged).is_err(), "{at}");
}

#[test]
fn a_new_design_changes_the_next_parts() {
    let mut work = with(ITEM, "heart");
    work.apply(Gesture::NextStep).unwrap();
    assert_eq!(work.part().unwrap().work, Work::Wet);
    let first = work.target();
    // `Back` opens the choice again. The design is still there.
    work.apply(Gesture::Back).unwrap();
    assert!(work.can_go_next());
    let Target::Design { space, .. } = work.target() else { panic!() };
    let laid = find_design("basket").unwrap().first_place(&space);
    work.apply(Gesture::Design { id: "basket".into(), laid }).unwrap();
    work.apply(Gesture::NextStep).unwrap();
    assert_ne!(work.target(), first);
    play_step(&mut work, &Player::PERFECT);
    work.apply(Gesture::NextStep).unwrap();
    assert_eq!(work.part().unwrap().work, Work::Pattern);
    assert_eq!(work.tool(), Some("basketweave_stamp"));
}

/// The lines of a star meet at small angles. Each stroke stays on the line that the player wants.
#[test]
fn a_crooked_stroke_stays_on_its_line() {
    for error_mm in [0.0, 1.0, -1.0] {
        let mut work = with(ITEM, "star");
        play_to(&mut work, Work::CutLines);
        for gesture in gestures(&work, &Player { error_mm, ..Player::PERFECT }) {
            work.apply(gesture).unwrap();
        }
        assert_eq!(work.progress(), 1.0, "{error_mm} mm, open: {:?}", work.open_lines());
    }
}

#[test]
fn a_crooked_line_stays_crooked() {
    let mut work = with(ITEM, "star");
    play_to(&mut work, Work::CutLines);
    let on = piece(&work);
    let mut good = work.clone();
    play_step(&mut good, &Player::PERFECT);
    play_step(&mut work, &Player { error_mm: 1.0, ..Player::PERFECT });
    let cuts = work.piece_view(on).carving.cuts;
    assert_ne!(cuts, good.piece_view(on).carving.cuts);
    for w in [&mut work, &mut good] {
        finish(w, &Player::PERFECT);
    }
    let made = work.piece_view(on).carving;
    assert_eq!(made.cuts, cuts);
    // The bevel stamp stays in the crooked cut.
    let away = |p: &Point| {
        cuts.iter().map(|c| leather_core::distance_to_path(*p, c)).fold(f32::INFINITY, f32::min)
    };
    assert!(made.pressed.iter().flatten().all(|p| away(p) < 0.05));
    let score = |w: &ItemWork| w.part_scores().surface.unwrap();
    assert!(score(&work) < score(&good));
}

#[test]
fn the_player_can_finish_the_lines_and_the_rows() {
    let mut work = with(ITEM, "sun");
    play_to(&mut work, Work::CutLines);
    let Target::Paths(paths) = work.target() else { panic!() };
    assert!(paths.len() > 4);
    let mut lines = 0;
    for gesture in gestures(&work, &Player { error_mm: 0.4, ..Player::PERFECT }) {
        let is_end = gesture == Gesture::Lift;
        work.apply(gesture).unwrap();
        lines += usize::from(is_end);
        assert!(!is_end || work.can_finish_row() == (lines >= 3));
        if lines == 3 {
            break;
        }
    }
    assert_eq!(work.apply(Gesture::FinishRow), Ok(Change::Marked));
    assert!(work.progress() >= 1.0 && !work.can_finish_row());
    assert!(ItemWork::from_text(&work.to_text()).is_ok());
    let Ok(Change::PartDone(score)) = work.apply(Gesture::NextStep) else { panic!() };
    assert!((80..=92).contains(&score), "{score}");

    let mut work = with(ITEM, "basket");
    play_to(&mut work, Work::Pattern);
    for gesture in gestures(&work, &Player::PERFECT).into_iter().take(5) {
        work.apply(gesture).unwrap();
    }
    work.apply(Gesture::FinishRow).unwrap();
    assert!(work.can_go_next());
}

#[test]
fn bad_lines_cannot_be_finished() {
    let mut work = with(ITEM, "mountains");
    play_to(&mut work, Work::CutLines);
    for gesture in gestures(&work, &Player { error_mm: 2.0, ..Player::PERFECT }) {
        assert!(!work.can_finish_row());
        work.apply(gesture).unwrap();
    }
}

/// Removes the records of the design, as in a save from before this step.
fn old_text(work: &ItemWork, step: &str) -> String {
    let mut text: serde_json::Value = serde_json::from_str(&work.to_text()).unwrap();
    text["log"].as_array_mut().unwrap().retain(|log| log["id"] != step);
    text.to_string()
}

#[test]
fn an_old_save_gets_a_skipped_step() {
    for item in ["coaster", "folding_wallet"] {
        let mut work = before(item);
        let step = work.step().unwrap().id.clone();
        work.apply(Gesture::Skip).unwrap();
        let open = ItemWork::from_text(&old_text(&work, &step)).unwrap();
        assert_eq!(open, work);
        finish(&mut work, &Player::PERFECT);
        let done = ItemWork::from_text(&old_text(&work, &step)).unwrap();
        assert_eq!(done, work);
    }
    // This collar was in work at its old step with one pattern stamp.
    let mut text: serde_json::Value =
        serde_json::from_str(&before("dog_collar").to_text()).unwrap();
    let last = text["log"].as_array_mut().unwrap().last_mut().unwrap();
    last["id"] = "stamp".into();
    let work = ItemWork::from_text(&text.to_string()).unwrap();
    assert_eq!(work, before("dog_collar"));
}
