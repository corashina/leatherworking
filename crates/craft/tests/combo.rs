//! The combo, the multiplier and the points.

use craft::robot::{Player, gestures, play_step};
use craft::*;
use leather_data::{StepKind, catalog};

fn start(item: &str) -> ItemWork {
    let leathers = catalog().leathers.iter().map(|l| l.id.as_str());
    leathers.filter_map(|l| ItemWork::start(item, l, "AB").ok()).next().expect("a leather fits")
}

/// The game and the score together.
struct Play {
    work: ItemWork,
    run: Run,
    gains: Vec<Gain>,
}

impl Play {
    fn new(work: ItemWork) -> Self {
        Self { run: Run::start(&work), work, gains: Vec::new() }
    }

    fn apply(&mut self, gesture: Gesture) -> Vec<Gain> {
        let change = self.work.apply(gesture.clone()).unwrap();
        let gains = self.run.follow(&self.work, &gesture, change, true);
        self.gains.extend(&gains);
        gains
    }

    fn step(&mut self, player: &Player) {
        while self.work.progress() < 1.0 {
            for gesture in gestures(&self.work, player) {
                self.apply(gesture);
            }
        }
    }

    fn finish(&mut self, player: &Player) {
        while self.work.step().is_some() {
            self.step(player);
            self.apply(Gesture::NextStep);
        }
    }

    /// Goes on without the score until a step of this kind is open.
    fn at(item: &str, kind: StepKind) -> Self {
        let mut work = start(item);
        while work.step().unwrap().action.kind() != kind {
            play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
        Self::new(work)
    }

    fn pull(&mut self, tension: f32) -> Beat {
        beat(&self.apply(Gesture::Pull { tension }))
    }
}

fn beat(gains: &[Gain]) -> Beat {
    let [Gain::Beat(beat)] = gains else { panic!("one beat, not {gains:?}") };
    *beat
}

/// The items are divided into parts, so that the tests run at the same time.
fn check_items(part: usize) {
    let items = catalog().items.iter().map(|item| item.id.as_str());
    for item in items.skip(part).step_by(4) {
        let mut play = Play::new(start(item));
        play.finish(&Player::PERFECT);
        let (run, best) = (&play.run, play.work.perfect_points());
        println!("{item}: {} beats, {} of {best} points", run.beats(), run.points);
        assert_eq!(run.beats(), run.best_combo, "{item}: no beat ends the combo");
        assert!((0.93 * best as f32..=best as f32).contains(&(run.points as f32)), "{item}");
    }
}

#[test]
fn a_perfect_player_gets_all_points_of_each_item_1() {
    check_items(0);
}

#[test]
fn a_perfect_player_gets_all_points_of_each_item_2() {
    check_items(1);
}

#[test]
fn a_perfect_player_gets_all_points_of_each_item_3() {
    check_items(2);
}

#[test]
fn a_perfect_player_gets_all_points_of_each_item_4() {
    check_items(3);
}

#[test]
fn a_careless_player_gets_much_less() {
    let points = |player: &Player| {
        let mut play = Play::new(start("card_holder"));
        play.finish(player);
        play.run.points
    };
    let careless = points(&Player { error_mm: 1.5, tension: 1.3 });
    assert!(careless > 0 && careless * 2 < points(&Player::PERFECT), "{careless}");
}

#[test]
fn good_work_in_a_row_raises_the_multiplier() {
    let mut play = Play::at("folding_wallet", StepKind::Stitch);
    let beats: Vec<Beat> = (0..15).map(|_| play.pull(1.0)).collect();
    assert_eq!(beats.iter().map(|b| b.combo).collect::<Vec<_>>(), (1..=15).collect::<Vec<_>>());
    assert_eq!((beats[3].multiplier, beats[3].points), (1, 100));
    assert_eq!((beats[4].multiplier, beats[4].points), (2, 200));
    assert_eq!((beats[14].multiplier, beats[14].points), (3, 300));
}

#[test]
fn a_mistake_ends_the_combo_but_keeps_the_points() {
    let mut play = Play::at("folding_wallet", StepKind::Stitch);
    (0..6).for_each(|_| _ = play.pull(1.0));
    let points = play.run.points;
    // A fair stitch keeps the combo.
    let fair = play.pull(1.2);
    assert_eq!((fair.grade, fair.combo, fair.ended), (Grade::Good, 6, 0));
    let wrong = play.pull(1.45);
    assert_eq!((wrong.grade, wrong.combo, wrong.ended), (Grade::Off, 0, 6));
    assert!(play.run.points > points);
    assert_eq!((play.run.best_combo, play.run.multiplier()), (6, 1));
}

#[test]
fn work_after_back_is_not_paid_again() {
    let mut play = Play::at("folding_wallet", StepKind::Stitch);
    (0..4).for_each(|_| _ = play.pull(1.0));
    let before = play.run.clone();
    play.apply(Gesture::Back);
    let again = play.pull(1.0);
    assert_eq!((again.points, again.combo, again.grade), (0, 4, Grade::Perfect));
    (0..3).for_each(|_| _ = play.pull(1.0));
    assert_eq!((play.run.points, play.run.combo), (before.points, before.combo));
    assert_eq!(play.pull(1.0).combo, 5, "new work is paid");
}

#[test]
fn a_step_is_paid_one_time_and_a_clean_one_is_doubled() {
    let mut play = Play::at("key_fob", StepKind::Cut);
    play.step(&Player::PERFECT);
    let gains = play.apply(Gesture::NextStep);
    let [Gain::Clear(clear)] = gains[..] else { panic!("{gains:?}") };
    assert!(clear.clean && clear.points == 20 * u32::from(clear.score), "{clear:?}");
    let points = play.run.points;
    // Back through the empty step into the cut.
    while play.work.step().unwrap().action.kind() != StepKind::Cut {
        play.apply(Gesture::Back);
    }
    play.step(&Player::PERFECT);
    play.apply(Gesture::NextStep);
    assert_eq!(play.run.points, points);
}

#[test]
fn finish_row_gives_points_but_no_combo() {
    let mut play = Play::at("folding_wallet", StepKind::Stitch);
    (0..5).for_each(|_| _ = play.pull(1.0));
    let gains = play.apply(Gesture::FinishRow);
    assert!(gains.len() > 1);
    let is_auto =
        |g: &Gain| matches!(g, Gain::Beat(b) if b.auto && b.combo == 5 && b.points == 200);
    assert!(gains.iter().all(is_auto), "{gains:?}");
}

#[test]
fn a_line_gives_beats_while_the_tool_moves() {
    let mut play = Play::at("card_holder", StepKind::Cut);
    let passes = gestures(&play.work, &Player { error_mm: 0.5, tension: 1.0 });
    let mut with_beat = 0;
    for gesture in passes {
        let gains = play.apply(gesture);
        assert!(gains.len() <= 2, "the beats come one by one: {gains:?}");
        with_beat += usize::from(!gains.is_empty());
        for gain in gains {
            let Gain::Beat(beat) = gain else { panic!("{gain:?}") };
            assert!(beat.flows && beat.grade == Grade::Great, "{beat:?}");
        }
    }
    assert!(with_beat >= 5, "{with_beat}");
}

#[test]
fn the_score_continues_after_a_load() {
    let mut play = Play::at("folding_wallet", StepKind::Stitch);
    (0..7).for_each(|_| _ = play.pull(1.0));
    let text = serde_json::to_string(&play.run).unwrap();
    let mut run: Run = serde_json::from_str(&text).unwrap();
    let work = ItemWork::from_text(&play.work.to_text()).unwrap();
    run.resume(&work);
    assert_eq!(run, play.run);
    let mut play = Play { work, run, gains: Vec::new() };
    assert_eq!(play.pull(1.0).combo, 8);
    // An older save has no score. The work in it gives no points.
    let empty: Run = serde_json::from_str("{}").unwrap();
    assert_eq!((empty.points, empty.combo), (0, 0));
    assert_eq!(Run::start(&play.work).points, 0);
}

#[test]
fn the_combo_can_go_on_with_the_next_item() {
    let mut play = Play::at("folding_wallet", StepKind::Stitch);
    (0..7).for_each(|_| _ = play.pull(1.0));
    let points = play.run.points;
    let next = Play::at("card_holder", StepKind::Stitch);
    play.work = next.work;
    play.run.go_on(&play.work);
    let first = play.pull(1.0);
    assert_eq!((first.combo, play.run.points), (8, points + first.points));
    play.run.reset();
    assert_eq!((play.run.points, play.run.multiplier()), (0, 1));
    assert_eq!(play.pull(1.0).combo, 1);
}

#[test]
fn each_quality_has_a_grade() {
    let grades = [100.0, 90.0, 89.0, 65.0, 64.0, 35.0, 34.0, 0.0].map(Grade::of);
    use Grade::*;
    assert_eq!(grades, [Perfect, Perfect, Great, Great, Good, Good, Off, Off]);
    assert_eq!((multiplier(0), multiplier(59), multiplier(500)), (1, 4, 5));
    assert_eq!(
        (next_multiplier(4), next_multiplier(5), next_multiplier(60)),
        (Some(5), Some(15), None)
    );
}
