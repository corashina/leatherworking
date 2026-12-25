use craft::robot::{Player, finish, play_step};
use craft::*;
use leather_core::{Point, polygon_contains};
use leather_data::{Action, ColorUse, StepKind, catalog};

const ITEMS: [&str; 3] = ["key_fob", "card_holder", "folding_wallet"];
const LEATHERS: [&str; 3] = ["veg_tan", "pull_up", "carpincho"];

fn jobs() -> impl Iterator<Item = (&'static str, &'static str)> {
    ITEMS.iter().flat_map(|i| LEATHERS.iter().map(|l| (*i, *l)))
}

fn start(item: &str, leather: &str) -> ItemWork {
    ItemWork::start(item, leather, "AB").unwrap()
}

/// Works with no error until a step of this kind is open.
fn until(work: &mut ItemWork, kind: StepKind) {
    while work.step().expect("the step exists").action.kind() != kind {
        play_step(work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
}

fn used(s: PartScores) -> Vec<u8> {
    [s.stitches, s.cuts, s.edges, s.holes, s.assembly, s.surface].into_iter().flatten().collect()
}

#[test]
fn a_perfect_player_finishes_each_item() {
    for (item, leather) in jobs() {
        let mut work = start(item, leather);
        assert_eq!(finish(&mut work, &Player::PERFECT), Change::ItemDone);
        assert_eq!((work.step(), work.progress()), (None, 1.0));
        let scores = work.part_scores();
        assert!(used(scores).iter().all(|s| *s >= 95), "{item} {leather}: {scores:?}");
        assert_eq!(scores.stitches.is_none(), item == "key_fob");
        let size = work.to_text().len();
        println!("{item} {leather}: {size} bytes");
        assert!(size < 100_000, "{item} {leather}: {size} bytes");
    }
}

#[test]
fn a_careless_player_scores_less() {
    for (item, leather) in jobs() {
        let mut work = start(item, leather);
        finish(&mut work, &Player { error_mm: 1.5, tension: 1.3 });
        let scores = work.part_scores();
        assert!((30..=70).contains(&scores.cuts.unwrap()), "{item} {leather}: {scores:?}");
        assert!(scores.edges.unwrap() < 80 && scores.holes.unwrap() < 50, "{scores:?}");
    }
}

#[test]
fn skip_also_skips_the_steps_that_need_it() {
    let mut work = start("card_holder", "carpincho");
    until(&mut work, StepKind::Stamp);
    work.apply(Gesture::Skip).unwrap();
    assert_eq!(work.step().unwrap().id, "fold_tops");
    assert_eq!(work.step_score("glue_patch"), None);
    // The player changes his mind.
    work.apply(Gesture::Back).unwrap();
    assert_eq!(work.step().unwrap().id, "stamp_patch");
    assert_eq!(finish(&mut work, &Player::PERFECT), Change::ItemDone);
    assert!(work.step_score("glue_patch").is_some());
}

#[test]
fn the_letters_can_change_until_the_first_one_is_stamped() {
    // One leather holds the stamp. The other one has a patch.
    for leather in ["veg_tan", "carpincho"] {
        let mut work = start("card_holder", leather);
        until(&mut work, StepKind::Stamp);
        assert_eq!(work.set_initials("12"), Err(Refused::WrongGesture));
        work.set_initials("rv").unwrap();
        let mut skipped = work.clone();
        let HitTarget { at, angle_rad, .. } = work.next_hit().unwrap();
        work.apply(Gesture::Hit { at, angle_rad, force: 1.0 }).unwrap();
        assert_eq!(
            (work.set_initials("AB"), work.set_initials("RV")),
            (Err(Refused::WrongGesture), Ok(()))
        );
        assert_eq!(work.stamped_letters(), None, "only one letter is there");
        finish(&mut work, &Player::PERFECT);
        assert_eq!(work.stamped_letters(), Some("RV"));
        skipped.apply(Gesture::Skip).unwrap();
        finish(&mut skipped, &Player::PERFECT);
        assert_eq!(skipped.stamped_letters(), None);
    }
}

#[test]
fn a_required_step_cannot_be_skipped() {
    let mut work = start("key_fob", "veg_tan");
    assert_eq!(work.apply(Gesture::Skip), Err(Refused::NotOptional));
    assert_eq!(work.step().unwrap().id, "choose");
}

#[test]
fn a_step_must_be_complete_before_the_next() {
    let mut work = start("key_fob", "veg_tan");
    until(&mut work, StepKind::Cut);
    assert!(matches!(work.apply(Gesture::NextStep), Err(Refused::TooEarly(t)) if !t.is_empty()));
    assert_eq!(work.apply(Gesture::Pull { tension: 1.0 }), Err(Refused::WrongGesture));
}

#[test]
fn back_removes_later_records_of_the_piece() {
    let mut work = start("card_holder", "veg_tan");
    until(&mut work, StepKind::Cut);
    let before_cut = work.clone();
    play_step(&mut work, &Player::PERFECT);
    work.apply(Gesture::NextStep).unwrap();
    assert!(work.piece_view("back").cut_free);
    // The step is empty: the last piece of the step before is open again.
    work.apply(Gesture::Back).unwrap();
    assert_eq!((work.step().unwrap().id.as_str(), work.active_piece()), ("cut", Some("back")));
    assert!(work.piece_view("back").cut_so_far.is_empty() && !work.piece_view("back").cut_free);
    assert!(work.piece_view("pocket_low").cut_free);
    for _ in 0..3 {
        work.apply(Gesture::Back).unwrap();
    }
    assert_eq!(work, before_cut);
}

#[test]
fn back_stops_at_glue() {
    let mut work = start("card_holder", "veg_tan");
    assert_eq!(work.apply(Gesture::Back), Err(Refused::CannotGoBack));
    until(&mut work, StepKind::MarkStitchLine);
    let before = work.clone();
    assert_eq!(work.apply(Gesture::Back), Err(Refused::CannotGoBack));
    assert_eq!(work, before);
}

#[test]
fn finish_row_uses_the_players_quality() {
    let mut work = start("card_holder", "veg_tan");
    until(&mut work, StepKind::Stitch);
    for _ in 0..5 {
        assert!(!work.can_finish_row());
        work.apply(Gesture::Pull { tension: 1.1 }).unwrap();
    }
    assert!(work.can_finish_row());
    work.apply(Gesture::FinishRow).unwrap();
    assert_eq!(work.progress(), 1.0);
    work.apply(Gesture::NextStep).unwrap();
    assert!((75..=85).contains(&work.step_score("stitch_rim").unwrap()));
}

#[test]
fn finish_row_works_for_holes_and_stops_at_the_end_of_the_seam() {
    let mut work = start("folding_wallet", "veg_tan");
    until(&mut work, StepKind::PunchSeam);
    for _ in 0..5 {
        let hit = work.next_hit().unwrap();
        let at = Point { x: hit.at.x + 0.4, y: hit.at.y };
        work.apply(Gesture::Hit { at, angle_rad: hit.angle_rad, force: 0.9 }).unwrap();
    }
    assert!(matches!(work.apply(Gesture::FinishRow), Ok(Change::HoleMade(_))));
    assert!((work.progress() - 0.5).abs() < 0.01);
    assert_eq!(work.active_piece(), Some("slot_r"));
    assert!(!work.can_finish_row());
    play_step(&mut work, &Player { error_mm: 0.4, tension: 1.0 });
    work.apply(Gesture::NextStep).unwrap();
    assert!((75..=85).contains(&work.step_score("punch_slot_bases").unwrap()));
}

#[test]
fn finish_row_needs_five_good_stitches() {
    let mut work = start("card_holder", "veg_tan");
    until(&mut work, StepKind::Stitch);
    for tension in [1.0, 1.0, 1.0, 1.4, 1.0, 1.0, 1.0, 1.0] {
        work.apply(Gesture::Pull { tension }).unwrap();
        assert!(!work.can_finish_row());
    }
    assert!(matches!(work.apply(Gesture::FinishRow), Err(Refused::TooEarly(_))));
    work.apply(Gesture::Pull { tension: 1.0 }).unwrap();
    assert!(work.can_finish_row());
}

#[test]
fn text_round_trip_in_the_middle_of_each_step() {
    let player = Player { error_mm: 0.6, tension: 1.1 };
    for (item, leather) in jobs() {
        let mut work = start(item, leather);
        while work.step().is_some() {
            let gestures = robot::gestures(&work, &player);
            for g in &gestures[..gestures.len() / 2] {
                work.apply(g.clone()).unwrap();
            }
            work.apply(Gesture::Lift).ok();
            let mut copy = ItemWork::from_text(&work.to_text()).unwrap();
            assert_eq!(copy, work);
            for w in [&mut work, &mut copy] {
                play_step(w, &player);
                w.apply(Gesture::NextStep).unwrap();
            }
            assert_eq!(copy, work);
            assert_eq!(copy.part_scores(), work.part_scores());
        }
    }
}

#[test]
fn a_colour_stays_after_the_first_work_with_it() {
    let color = |what, id: &str| Gesture::Color { what, id: id.into() };
    let mut work = start("dog_collar", "veg_tan");
    assert!(!work.to_text().contains("colors"), "an old save has no colours");
    let refused = Err(Refused::WrongGesture);
    assert_eq!(work.apply(color(ColorUse::Dye, "black")), refused, "this is not the dye step");
    until(&mut work, StepKind::Dye);
    assert_eq!(work.open_color(), Some(ColorUse::Dye));
    assert_eq!(work.apply(color(ColorUse::Thread, "red")), refused);
    assert_eq!(work.apply(color(ColorUse::Dye, "gold")), refused);
    let before = work.clone();
    work.apply(color(ColorUse::Dye, "black")).unwrap();
    assert!(!work.has_same_past(&before), "all pieces need a new picture");
    assert_eq!(
        (work.color(ColorUse::Dye), work.color_for(ColorUse::Dye).id.as_str()),
        (None, "black")
    );
    play_step(&mut work, &Player::PERFECT);
    assert_eq!(work.apply(color(ColorUse::Dye, "red")), refused, "the leather has its colour");
    finish(&mut work, &Player::PERFECT);
    let copy = ItemWork::from_text(&work.to_text()).unwrap();
    let colors = ColorUse::ALL.map(|what| copy.color(what));
    assert_eq!(colors, [Some("black"), Some("natural"), None, Some("usual")]);
}

#[test]
fn a_skipped_dye_gives_no_colour() {
    let mut work = start("key_fob", "veg_tan");
    until(&mut work, StepKind::Dye);
    work.apply(Gesture::Color { what: ColorUse::Dye, id: "red".into() }).unwrap();
    work.apply(Gesture::Skip).unwrap();
    finish(&mut work, &Player::PERFECT);
    assert_eq!(work.color(ColorUse::Dye), None);
}

#[test]
fn damaged_text_gives_an_error() {
    let mut work = start("key_fob", "veg_tan");
    until(&mut work, StepKind::Fold);
    let text = work.to_text();
    for end in (0..text.len()).step_by(97).chain([text.len() - 1]) {
        assert!(ItemWork::from_text(&text[..end]).is_err(), "cut at {end}");
    }
    for (from, to) in [
        ("\"version\":1", "\"version\":99"),
        ("key_fob", "gold_fob"),
        ("veg_tan", "rawhide"),
        ("\"AB\"", "\"ABCDEFG\""),
        ("\"id\":\"cut\"", "\"id\":\"other\""),
        ("\"path\":0", "\"path\":7000"),
        ("\"target\":0", "\"target\":7000"),
        ("\"points\":[", "\"points\":[9000000000,9000000000,"),
        ("\"points\":[", "\"points\":[1,"),
    ] {
        assert!(text.contains(from), "{from}");
        assert!(ItemWork::from_text(&text.replace(from, to)).is_err(), "{to}");
    }
}

/// Any change of one character gives an error or a work that continues. It never stops the game.
#[test]
fn a_changed_character_never_stops_the_game() {
    let mut work = start("card_holder", "carpincho");
    until(&mut work, StepKind::SecureThread);
    let text = work.to_text();
    let mut good = 0;
    for (i, new) in (0..text.len()).step_by(211).zip("0915,[]{}\"-x".chars().cycle()) {
        let mut changed = text.clone();
        changed.replace_range(i..=i, &new.to_string());
        if let Ok(mut work) = ItemWork::from_text(&changed) {
            good += 1;
            for piece in work.job().pieces() {
                work.piece_view(&piece.id);
            }
            let _ = (work.target(), work.next_hit(), work.part_scores(), work.advice());
            let _ = (work.apply(Gesture::Back), work.apply(Gesture::NextStep));
        }
    }
    assert!(good > 0);
}

#[test]
fn carpincho_gets_no_bevel_and_no_direct_stamp() {
    for item in ITEMS {
        let mut work = start(item, "carpincho");
        while let Some(step) = work.step() {
            assert_ne!(step.action.kind(), StepKind::Bevel);
            if let Action::Stamp { piece, .. } = &step.action {
                assert_eq!(piece, "patch");
            }
            play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
        assert_eq!(work.piece_view("patch").stamp.unwrap().0, "AB");
        assert!(
            catalog()
                .job(item, "carpincho")
                .unwrap()
                .pieces()
                .all(|p| { p.id == "patch" || work.piece_view(&p.id).stamp.is_none() })
        );
    }
}

#[test]
fn bad_numbers_are_refused() {
    let good = Point::default();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let p = Point { x: bad, y: 0.0 };
        let piece = || "strap".to_string();
        for g in [
            Gesture::Place { piece: piece(), at: p, turn_deg: 0.0 },
            Gesture::Place { piece: piece(), at: good, turn_deg: bad },
            Gesture::Follow { at: p },
            Gesture::Hit { at: p, angle_rad: 0.0, force: 1.0 },
            Gesture::Hit { at: good, angle_rad: bad, force: 1.0 },
            Gesture::Hit { at: good, angle_rad: 0.0, force: bad },
            Gesture::Pull { tension: bad },
            Gesture::Cover { at: p, pressure: 1.0 },
            Gesture::Cover { at: good, pressure: bad },
            Gesture::Press { at: p, pressure: 1.0 },
            Gesture::Press { at: good, pressure: bad },
        ] {
            let mut work = start("key_fob", "veg_tan");
            assert_eq!(work.apply(g), Err(Refused::NotFinite));
        }
    }
}

#[test]
fn very_large_numbers_do_not_stop_the_game() {
    let far = Point { x: f32::MAX, y: f32::MIN };
    let mut work = start("card_holder", "veg_tan");
    while work.step().is_some() {
        for g in [
            Gesture::Place { piece: "body".into(), at: far, turn_deg: f32::MAX },
            Gesture::Follow { at: far },
            Gesture::Hit { at: far, angle_rad: f32::MAX, force: f32::MAX },
            Gesture::Cover { at: far, pressure: f32::MAX },
            Gesture::Press { at: far, pressure: f32::MAX },
        ] {
            let _ = work.apply(g);
        }
        let _ = work.apply(Gesture::Lift);
        assert_eq!(ItemWork::from_text(&work.to_text()).unwrap(), work);
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
}

#[test]
fn an_item_that_this_version_cannot_make_is_refused() {
    assert!(ItemWork::start("jacket", "harness", "A").is_err());
    assert!(ItemWork::start("key_fob", "rawhide", "A").is_err());
    assert!(ItemWork::start("key_fob", "veg_tan", "A1").is_err());
    assert!(ItemWork::start("key_fob", "veg_tan", "").is_err());
}

#[test]
fn a_cut_starts_anywhere_and_goes_in_the_two_directions() {
    let mut work = start("key_fob", "veg_tan");
    until(&mut work, StepKind::Cut);
    let Target::Paths(paths) = work.target() else { panic!("{:?}", work.target()) };
    let at = |mm: f32| leather_core::point_along(&paths[0].path, mm);
    let length = leather_core::path_length(&paths[0].path);
    let all: f32 = paths.iter().map(|p| leather_core::path_length(&p.path)).sum();
    let mut drag = |from: f32, to: f32| {
        let count = (to - from).abs().ceil() as usize;
        for i in 0..=count {
            let at = at(from + (to - from) * i as f32 / count as f32);
            work.apply(Gesture::Follow { at }).unwrap();
        }
        work.apply(Gesture::Lift).unwrap();
        assert_eq!(ItemWork::from_text(&work.to_text()).unwrap(), work);
        let lines = work.piece_view(&paths[0].piece).cut_so_far;
        (work.progress() * all, lines.iter().map(|l| leather_core::path_length(l)).collect())
    };
    let near = |(mm, lines): (f32, Vec<f32>), worked: &[f32]| {
        assert!((mm - worked.iter().sum::<f32>()).abs() < 0.5, "{mm} {worked:?}");
        assert!(lines.iter().zip(worked).all(|(a, b)| (a - b).abs() < 0.5), "{lines:?}");
        assert_eq!(lines.len(), worked.len());
    };
    // In the middle, then a part before it in the other direction, then the space between them.
    near(drag(60.0, 80.0), &[20.0]);
    near(drag(40.0, 20.0), &[20.0, 20.0]);
    near(drag(70.0, 90.0), &[20.0, 30.0]);
    near(drag(62.0, 38.0), &[70.0]);
    assert!(length > 95.0);
}

#[test]
fn the_view_shows_the_real_work() {
    let mut work = start("folding_wallet", "carpincho");
    finish(&mut work, &Player { error_mm: 0.5, tension: 1.0 });
    let job = catalog().job("folding_wallet", "carpincho").unwrap();
    let view = work.piece_view("outer");
    let rim: usize = ["rim_a", "rim_b"].iter().map(|s| job.hole_count(job.seam(s).unwrap())).sum();
    assert_eq!(view.holes.len(), rim);
    assert_eq!(view.stitches.len(), rim - 2 + 2 * 2);
    assert!(view.cut_free && view.skived[0].1 == 0.4);
    assert!(view.edge_finish.iter().all(|e| e.finished > 0.9 && e.beveled == 0.0));
    // The rim goes through the lining also.
    let lining = work.piece_view("lining");
    assert!(lining.holes.len() > rim);
    assert!(lining.holes.iter().all(|h| polygon_contains(&lining.outline, h.at)));
    let (best, practice) = work.advice();
    assert!(best.is_some() && practice.is_some() && best != practice);
}

/// A real mouse moves in long steps and does not stop at a corner.
#[test]
fn a_fast_drag_cuts_a_full_piece_and_the_next_piece_waits_for_the_lift() {
    let mut work = start("folding_wallet", "veg_tan");
    until(&mut work, StepKind::Cut);
    let Target::Paths(paths) = work.target() else { panic!("{:?}", work.target()) };
    for piece in ["outer", "lining", "slot_l"] {
        for path in paths.iter().filter(|p| p.piece == piece) {
            let length = leather_core::path_length(&path.path);
            for i in 0..=(length / 6.0).ceil() as usize {
                let at = leather_core::point_along(&path.path, i as f32 * 6.0);
                assert_eq!(work.active_piece(), Some(piece));
                work.apply(Gesture::Follow { at }).unwrap();
            }
        }
        assert!(work.piece_view(piece).cut_free, "{piece}");
        work.apply(Gesture::Lift).unwrap();
    }
    assert_eq!(work.active_piece(), Some("front_l"));
}

/// The tool goes to `next_place`, and the record has the same place after that.
#[test]
fn next_place_is_where_the_work_continues() {
    for (item, leather) in jobs() {
        let mut work = start(item, leather);
        while let Some(step) = work.step() {
            let next = work.next_place();
            match work.target() {
                Target::Layout { .. }
                | Target::Design { .. }
                | Target::Ground { .. }
                | Target::Edge(_)
                | Target::Area { .. } => {
                    assert_eq!(next, None);
                }
                Target::Press { .. } | Target::PressArea { .. } => assert_eq!(next, None),
                Target::Pulls { places, .. } => assert_eq!(next.as_ref(), places.first()),
                Target::Hits(hits) => assert_eq!(next.as_ref(), hits.first()),
                Target::Paths(paths) => {
                    let next = next.unwrap();
                    assert_eq!((&next.piece, next.at), (&paths[0].piece, paths[0].path[0]));
                    work.apply(Gesture::Follow { at: next.at }).unwrap();
                    let at = leather_core::point_along(&paths[0].path, 4.0);
                    work.apply(Gesture::Follow { at }).unwrap();
                    assert!(work.next_place().unwrap().at.distance(at) < 0.02);
                    work.apply(Gesture::Lift).unwrap();
                }
                Target::Stitches { .. } => {
                    let next = next.unwrap();
                    work.apply(Gesture::Pull { tension: 1.0 }).unwrap();
                    let view = work.piece_view(&next.piece);
                    assert_eq!(view.stitches.last().unwrap().1, next.at, "{item} {}", step.id);
                }
            }
            robot::play_step(&mut work, &Player::PERFECT);
            assert_eq!(work.next_place(), None, "{item} {}", step.id);
            work.apply(Gesture::NextStep).unwrap();
        }
    }
}

#[test]
fn placed_gives_the_patterns_of_the_layout_step_only() {
    let mut work = start("key_fob", "veg_tan");
    assert!(work.placed().is_empty());
    let Target::Layout { pieces } = work.target() else { panic!() };
    let good = work.sheet().pieces[0].clone();
    let turn_deg = if good.turned { 90.0 } else { 0.0 };
    let place = |at| Gesture::Place { piece: pieces[0].clone(), at, turn_deg };
    let beside = Point { x: -60.0, y: good.at.y };
    work.apply(place(beside)).unwrap();
    assert_eq!(work.placed(), [(pieces[0].clone(), beside, turn_deg)]);
    assert!(!work.can_go_next());
    assert_eq!(work.apply(Gesture::NextStep), Err(Refused::TooEarly(craft::OFF_SHEET)));
    work.apply(place(good.at)).unwrap();
    assert!(work.can_go_next());
    robot::play_step(&mut work, &Player::PERFECT);
    work.apply(Gesture::NextStep).unwrap();
    assert!(work.placed().is_empty());
}

#[test]
fn the_view_shows_where_the_edge_work_is() {
    let mut work = start("key_fob", "veg_tan");
    until(&mut work, StepKind::FinishEdge);
    // Only near the end of the strap, not at the start of the path.
    work.apply(Gesture::Cover { at: Point { x: 65.0, y: 0.0 }, pressure: 0.8 }).unwrap();
    let edge = &work.piece_view("strap").edge_finish[0];
    let n = edge.finished_parts.len();
    assert!(edge.finished > 0.0 && n > 100 && edge.sanded_parts.is_empty());
    let length = leather_core::path_length(&edge.path);
    for (i, part) in edge.finished_parts.iter().enumerate() {
        let p = leather_core::point_along(&edge.path, length * i as f32 / (n - 1) as f32);
        let near = p.distance(Point { x: 65.0, y: 0.0 }) <= 5.0;
        assert_eq!(*part, if near { 1.0 } else { 0.0 }, "{p:?}");
    }
    play_step(&mut work, &Player::PERFECT);
    let edge = &work.piece_view("strap").edge_finish[0];
    assert!(edge.finished_parts.iter().all(|p| *p == 1.0));
}

/// A sheet with more space than necessary. A used part and a flaw are at its right end.
fn hide_for(work: &ItemWork) -> Hide {
    let sheet = work.job().sheet();
    let (left, top) = (sheet.width_mm + 60.0, 40.0);
    let good =
        |p: &leather_data::Placed| GoodPlace { piece: p.piece.clone(), at: p.at, turned: p.turned };
    let used = [(left, 0.0), (left + 50.0, 0.0), (left + 50.0, top), (left, top)];
    Hide {
        id: 7,
        width_mm: left + 50.0,
        height_mm: sheet.height_mm + 60.0,
        good: sheet.pieces.iter().map(good).collect(),
        flaws: vec![Flaw { at: Point { x: left - 30.0, y: 20.0 }, radius_mm: 3.0 }],
        used: vec![used.map(|(x, y)| Point { x, y }).to_vec()],
    }
}

#[test]
fn the_player_lays_the_patterns_on_an_own_sheet() {
    let mut work = start("key_fob", "veg_tan");
    let hide = hide_for(&work);
    let mut bad = hide.clone();
    bad.used[0][0].x = f32::NAN;
    assert!(work.set_hide(bad).is_err());
    work.set_hide(hide.clone()).unwrap();
    assert_eq!(work.sheet().width_mm, hide.width_mm);
    play_step(&mut work, &Player::PERFECT);
    assert!(work.set_hide(hide.clone()).is_err(), "the patterns are on the first sheet");
    let score = |work: &ItemWork, x: f32| {
        let mut work = work.clone();
        let piece = hide.good[0].piece.clone();
        let turn_deg = if hide.good[0].turned { 90.0 } else { 0.0 };
        let at = Point { x, y: hide.good[0].at.y };
        work.apply(Gesture::Place { piece, at, turn_deg }).unwrap();
        work.apply(Gesture::NextStep).unwrap();
        let change = work.feedback().change.first().map_or("", |f| f.change);
        (work.step_score("choose").unwrap(), change)
    };
    let good = hide.good[0].at.x;
    let flaw = hide.flaws[0].at.x;
    assert_eq!(score(&work, good), (100, ""), "the rest of the sheet is not waste");
    assert!(score(&work, flaw).0 <= 85, "a flaw is on the piece");
    let (points, change) = score(&work, hide.width_mm - 25.0);
    assert!(points <= 75, "the leather is used");
    assert_eq!(change, "Keep the patterns on the free part.");
    assert!(score(&work, -40.0).0 <= 75, "the piece is not on the sheet");
    assert!(ItemWork::from_text(&work.to_text()).unwrap() == work);
    let old = start("key_fob", "veg_tan").to_text();
    assert!(!old.contains("hide"), "a save without a sheet does not change");
}

/// A large piece covers many flaws of a standard sheet, wherever it is.
#[test]
fn flaws_cost_less_on_a_large_item() {
    let score = |item: &str, flaws_per_dm2: f32| {
        let mut work = start(item, "veg_tan");
        let mut hide = hide_for(&work);
        let side_mm = 100.0 / flaws_per_dm2.sqrt();
        let count = |mm: f32| (mm / side_mm) as usize;
        let row = |y: usize| {
            (0..count(hide.width_mm)).map(move |x| {
                let at = |n: usize| (n as f32 + 0.5) * side_mm;
                Flaw { at: Point { x: at(x), y: at(y) }, radius_mm: 2.0 }
            })
        };
        hide.flaws = (0..count(hide.height_mm)).flat_map(row).collect();
        work.set_hide(hide).unwrap();
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
        let change = work.feedback().change.first().map_or("", |f| f.change);
        let points = work.step_score("choose").unwrap();
        assert_eq!(points < 90, change.ends_with("buy a better grade."), "{points} {change}");
        points
    };
    let (standard, select, prime) = (score("tote", 0.5), score("tote", 0.2), score("tote", 0.05));
    assert!(standard >= 60, "{standard}");
    assert!(standard < select && select < prime, "{standard} {select} {prime}");
}

#[test]
fn a_closed_line_goes_on_over_its_start() {
    let mut work = start("folding_wallet", "veg_tan");
    let closed = |work: &ItemWork| {
        let Target::Paths(paths) = work.target() else { return None };
        paths.into_iter().find(|p| p.closed && Some(&*p.piece) == work.active_piece())
    };
    while closed(&work).is_none() {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    let path = closed(&work).unwrap().path;
    let length = leather_core::path_length(&path);
    for forward in [true, false] {
        let mut work = work.clone();
        for i in 0..=length as i32 + 1 {
            let mm = length / 2.0 + if forward { i as f32 } else { -i as f32 };
            let at = leather_core::point_along(&path, mm.rem_euclid(length));
            work.apply(Gesture::Follow { at }).unwrap();
        }
        assert!(!work.open_lines().iter().any(|line| line[0] == path[0]), "{forward}");
        assert!(ItemWork::from_text(&work.to_text()).is_ok());
    }
}

/// The places of a step in an order without a pattern, but always the same.
fn mixed(work: &mut ItemWork, tension: f32) {
    let mut seed = 7;
    while work.progress() < 1.0 {
        let open = work.open_places();
        seed = (seed * 31 + 17) % 1009;
        let open = &open[seed % open.len()];
        work.apply(Gesture::GoTo { place: open.place }).unwrap();
        assert_eq!(work.next_place().as_ref(), Some(&open.target));
        let HitTarget { at, angle_rad, .. } = open.target;
        let hits = matches!(work.target(), Target::Hits(_));
        let hit = Gesture::Hit { at, angle_rad, force: 0.9 };
        work.apply(if hits { hit } else { Gesture::Pull { tension } }).unwrap();
        assert_eq!(&ItemWork::from_text(&work.to_text()).unwrap(), work);
    }
}

#[test]
fn holes_and_stitches_in_any_order_give_the_same_item() {
    let places = |mut stitches: Vec<(Point, Point, f32)>| {
        stitches.sort_by_key(|s| format!("{s:?}"));
        stitches
    };
    for (item, leather) in [("key_fob", "pull_up"), ("card_holder", "veg_tan")] {
        let (mut usual, mut other) = (start(item, leather), start(item, leather));
        while let Some(step) = usual.step() {
            play_step(&mut usual, &Player::PERFECT);
            if matches!(other.target(), Target::Hits(_) | Target::Stitches { .. }) {
                mixed(&mut other, 1.0);
            } else {
                play_step(&mut other, &Player::PERFECT);
            }
            usual.apply(Gesture::NextStep).unwrap();
            other.apply(Gesture::NextStep).unwrap();
            assert_eq!(usual.step_score(&step.id), other.step_score(&step.id), "{}", step.id);
            for piece in usual.job().pieces() {
                let (mut a, mut b) = (usual.piece_view(&piece.id), other.piece_view(&piece.id));
                a.stitches = places(a.stitches);
                b.stitches = places(b.stitches);
                a.round_holes.sort_by_key(|s| format!("{s:?}"));
                b.round_holes.sort_by_key(|s| format!("{s:?}"));
                assert_eq!(a, b, "{item} {} {}", step.id, piece.id);
            }
        }
    }
}

#[test]
fn the_work_goes_on_in_the_direction_of_the_player() {
    let mut work = start("card_holder", "veg_tan");
    until(&mut work, StepKind::Stitch);
    let pull = |work: &mut ItemWork, place: Option<usize>| {
        if let Some(place) = place {
            work.apply(Gesture::GoTo { place }).unwrap();
        }
        let next = work.next_place().unwrap();
        work.apply(Gesture::Pull { tension: 1.0 }).unwrap();
        next.at
    };
    let holes: Vec<Point> = work.open_places().iter().map(|open| open.target.at).collect();
    // Stitch 9 ends in hole 10. Then the player goes back: stitch 8 ends in its first hole.
    assert_eq!(pull(&mut work, Some(9)), holes[9]);
    assert_eq!(pull(&mut work, None), holes[10]);
    assert_eq!(pull(&mut work, Some(8)), holes[7]);
    for i in (4..=7).rev() {
        assert_eq!(pull(&mut work, None), holes[i - 1]);
    }
    // A place that is not open.
    let done = work.apply(Gesture::GoTo { place: 9 });
    assert_eq!(done, Err(Refused::WrongGesture));
    // The other stitches of the row come from the last five good ones.
    work.apply(Gesture::FinishRow).unwrap();
    assert_eq!(work.progress(), 1.0);
}

#[test]
fn a_braid_keeps_its_order() {
    let mut work = start("rawhide_key_ring", "rawhide");
    until(&mut work, StepKind::Braid);
    assert_eq!(work.open_places().len(), 1);
    assert_eq!(work.apply(Gesture::GoTo { place: 3 }), Err(Refused::WrongGesture));
}

#[test]
fn each_coat_of_dye_covers_the_full_piece() {
    let mut work = ItemWork::start("satchel", "veg_tan", "AB").unwrap();
    while work.step().unwrap().action.kind() != StepKind::Dye {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    play_step(&mut work, &Player::PERFECT);
    let view = work.piece_view("back");
    let dabs = |low: f32| {
        view.dabs
            .iter()
            .filter(|d| d.0 == StepKind::Dye && (low..low + 20.0).contains(&d.1.y))
            .count()
    };
    // The flap is the last part that gets the dye.
    let (middle, flap) = (dabs(-10.0), dabs(230.0));
    assert!(flap as f32 > 0.8 * middle as f32, "{flap} dabs on the flap, {middle} in the middle");
}
