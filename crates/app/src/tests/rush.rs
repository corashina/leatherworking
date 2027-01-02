//! Rush mode in the full game.

use std::time::Duration;

use bevy::time::TimeUpdateStrategy;
use craft::ecs::{Coat, LiveScore, Picked, Quick};
use craft::rush::{FINAL_S, START_S};
use game_ui::guide::{GuideView, NextPlace};
use game_ui::rush::{RushClock, RushView};
use game_ui::{Panel, UiAction::StartRush};

use super::*;

pub const FRAME_MS: u64 = 25;

/// The game with a clock that does not depend on the speed of the computer.
pub fn timed(mut app: App) -> App {
    let frame = Duration::from_millis(FRAME_MS);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
    app
}

pub fn view(app: &App) -> &RushView {
    app.world().resource::<RushView>()
}

fn left(app: &App) -> f32 {
    app.world().resource::<RushClock>().left_s
}

pub fn points(app: &App) -> u32 {
    app.world().resource::<RushClock>().points
}

fn live(app: &App) -> &LiveScore {
    app.world().resource::<LiveScore>()
}

fn wait(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 1000.0) as u64 / FRAME_MS {
        app.update();
    }
}

/// Starts a round, and waits until the player can work.
fn begin(app: &mut App) {
    act(app, StartRush);
    wait_for(app, |app| view(app).word.1 == "Go!");
}

pub fn wait_for(app: &mut App, is_done: impl Fn(&App) -> bool) {
    for _ in 0..4000 {
        if is_done(app) {
            return;
        }
        app.update();
    }
    panic!("it does not come: {:?}", view(app));
}

/// The robot makes this piece, and the next one comes.
pub fn make_piece(app: &mut App, player: Player) {
    let pieces = view(app).pieces;
    command(app, Command::Play { until: None, player });
    wait_for(app, |app| view(app).pieces == pieces + 1);
    wait_for(app, |app| place(app) == Place::Rush || work(app).step().is_some());
}

fn play_round(app: &mut App, pieces: usize) {
    begin(app);
    for _ in 0..pieces {
        make_piece(app, Player::PERFECT);
    }
    wait_for(app, |app| place(app) == Place::Rush);
    settle(app);
}

#[test]
fn a_round_gives_points_and_the_best_one_stays_after_a_restart() {
    let mut app = timed(game());
    begin(&mut app);
    assert_eq!(place(&app), Place::Bench);
    let first = work(&app).item().to_string();
    assert!(!view(&app).verb.is_empty() && !view(&app).hint.is_empty());
    make_piece(&mut app, Player::PERFECT);
    let gain = view(&app).gain.1.clone();
    assert_eq!((gain.word.as_str(), gain.is_fast), ("Perfect!", true));
    let run = live(&app).run.clone();
    assert_eq!(points(&app), gain.points + run.points, "the beats also give points");
    assert_ne!(work(&app).item(), first, "a different piece");
    assert!(left(&app) > START_S - 2.0, "the piece gave time: {}", left(&app));
    for _ in 0..4 {
        make_piece(&mut app, Player::PERFECT);
    }
    assert_eq!((view(&app).level, view(&app).in_level), (2, (1, 4)));

    wait_for(&mut app, |app| place(app) == Place::Rush);
    settle(&mut app);
    assert!(!app.world().contains_resource::<Bench>());
    let result = view(&app).result.clone().unwrap();
    assert!((result.pieces, result.perfect) == (5, 5) && result.stars >= 1, "{result:?}");
    assert!(result.best_combo >= 5, "{result:?}");
    assert!(!live(&app).chain && live(&app).run.combo == 0);
    assert!(!result.is_new_best() && result.seconds > START_S);
    let best = view(&app).best.unwrap();
    assert_eq!((best.points, best.pieces), (result.points, 5));

    play_round(&mut app, 1);
    let second = view(&app).result.clone().unwrap();
    assert_eq!((second.pieces, second.best_before), (1, Some(best.points)));
    assert_eq!(view(&app).best, Some(best), "a weaker round does not change the best");
    assert_eq!(notice(&app), "");
    let app = restart(app);
    assert_eq!((place(&app), view(&app).best), (Place::Choose, Some(best)));
}

#[test]
fn the_combo_goes_on_from_piece_to_piece() {
    let mut app = timed(game());
    begin(&mut app);
    assert!(live(&app).chain && live(&app).run.combo == 0);
    let mut before = 0;
    for _ in 0..4 {
        make_piece(&mut app, Player::PERFECT);
        let combo = live(&app).run.combo;
        assert!(combo > before, "{combo}");
        before = combo;
    }
    assert_eq!(live(&app).run.combo, live(&app).run.beats());
    let save = app.world().resource::<Save>().0.export();
    assert!(!save.contains("rush_"), "the save has no pieces: {save}");
}

#[test]
fn a_piece_that_is_complete_before_the_start_does_not_stop_the_round() {
    let mut app = timed(game());
    act(&mut app, StartRush);
    command(&mut app, Command::Play { until: None, player: Player::PERFECT });
    assert_eq!((work(&app).progress(), view(&app).pieces), (1.0, 0));
    wait_for(&mut app, |app| view(app).pieces == 1);
}

#[test]
fn a_round_does_not_change_other_work() {
    let mut app = timed(game());
    start(&mut app, "card_holder", "pull_up");
    play_to(&mut app, "cut");
    let before = work(&app).clone();
    go(&mut app, Place::Rush);
    play_round(&mut app, 2);
    begin(&mut app);
    assert_eq!(save(&app).part("bench"), None, "an open round is not in the save");
    let mut app = restart(app);
    assert_eq!(place(&app), Place::Choose);
    assert!(app.world().resource::<Shelf>().items.is_empty());
    start(&mut app, "card_holder", "pull_up");
    assert!(*work(&app) == before, "the work is the same");
}

#[test]
fn the_player_works_only_while_the_clock_runs() {
    let mut app = timed(game());
    app.world_mut().resource_mut::<Stages>().levels = true;
    act(&mut app, StartRush);
    let can_work = |app: &App| app.world().resource::<Picked>().in_hand(Some("knife")).is_some();
    assert!(!can_work(&app) && left(&app) == START_S, "not before the start");
    wait_for(&mut app, |app| view(app).word.1 == "Go!");
    settle(&mut app);
    assert!(can_work(&app), "the tool comes by itself");
    assert!(app.world().resource::<Quick>().0);
    assert!(app.world().resource::<GuideView>().has_tool());
    assert!(app.world().resource::<NextPlace>().0.is_some(), "the ring shows the place");

    let before = left(&app);
    app.world_mut().resource_mut::<Screens>().open(Panel::Menu);
    wait(&mut app, 3.0);
    assert_eq!(left(&app), before, "the clock stands still");
    app.world_mut().resource_mut::<Screens>().close(Panel::Menu);
    wait(&mut app, 1.0);
    assert!((before - left(&app) - 1.0).abs() < 0.1);

    wait_for(&mut app, |app| view(app).word.1 == "Final piece!");
    settle(&mut app);
    assert!(!can_work(&app), "not before the start of the final piece");
    assert!(view(&app).is_final && left(&app) == FINAL_S);
    wait_for(&mut app, |app| view(app).word.1 == "Go!");
    settle(&mut app);
    assert!(can_work(&app));

    wait_for(&mut app, |app| view(app).word.1 == "Time!");
    settle(&mut app);
    assert!(!can_work(&app), "not after the end");
}

fn coat(app: &App) -> Coat {
    *app.world().resource::<Coat>()
}

#[test]
fn a_special_piece_has_its_colour_and_a_gift_gives_a_power() {
    let mut app = timed(game());
    // Each full round has another rule. In the third one after the first, many gifts come.
    app.world_mut().resource_mut::<crate::rush::Best>().rounds = 3;
    settle(&mut app);
    assert_eq!(view(&app).next.as_ref().unwrap().name, "Gift day");
    act(&mut app, StartRush);
    assert_eq!(view(&app).word.1, "Gift day!");
    assert!(!view(&app).note.is_empty());
    wait_for(&mut app, |app| view(app).word.1 == "Go!");
    for _ in 0..6 {
        let is_gift = view(&app).special.is_some();
        assert_eq!(coat(&app), if is_gift { Coat::Red } else { Coat::None });
        make_piece(&mut app, Player::PERFECT);
        if is_gift {
            assert!(view(&app).power.is_some());
            let clock = *app.world().resource::<RushClock>();
            assert!(clock.power_s > 1.0 && clock.power_s <= clock.power_full_s, "{clock:?}");
            wait(&mut app, clock.power_s + 1.0);
            assert_eq!(view(&app).power, None);
            go(&mut app, Place::Rush);
            assert_eq!(coat(&app), Coat::None);
            return;
        }
    }
    panic!("no gift came");
}

#[test]
fn the_final_piece_ends_the_round() {
    let mut app = timed(game());
    begin(&mut app);
    wait_for(&mut app, |app| view(app).word.1 == "Final piece!");
    wait_for(&mut app, |app| view(app).word.1 == "Go!");
    command(&mut app, Command::Play { until: None, player: Player::PERFECT });
    wait_for(&mut app, |app| place(app) == Place::Rush);
    settle(&mut app);
    let result = view(&app).result.clone().unwrap();
    assert!(result.did_final && result.pieces == 1 && result.points > 5_000, "{result:?}");
    assert_eq!(view(&app).next.as_ref().unwrap().name, "Gold rush");
}

#[test]
fn a_round_that_the_player_leaves_does_not_count() {
    let mut app = timed(game());
    app.world_mut().resource_mut::<Stages>().levels = true;
    begin(&mut app);
    make_piece(&mut app, Player::PERFECT);
    go(&mut app, Place::Rush);
    assert!(!view(&app).on && view(&app).result.is_none() && view(&app).best.is_none());
    assert!(!app.world().contains_resource::<Bench>());
    // A level after it has its usual rules, and no clock.
    start(&mut app, "key_fob", "veg_tan");
    let time = left(&app);
    wait(&mut app, 2.0);
    assert!(!view(&app).on && !app.world().resource::<Quick>().0 && left(&app) == time);
    assert!(app.world().resource::<Picked>().on, "the player selects the tools");
    assert!(!app.world().resource::<GuideView>().tools.is_empty());
}

#[test]
fn a_new_round_from_the_pause_starts_at_zero() {
    let mut app = timed(game());
    begin(&mut app);
    make_piece(&mut app, Player::PERFECT);
    wait(&mut app, 5.0);
    app.world_mut().resource_mut::<Screens>().open(Panel::Menu);
    act(&mut app, StartRush);
    assert!(app.world().resource::<Screens>().bench_is_active(), "the menu is closed");
    assert_eq!((points(&app), view(&app).pieces, left(&app)), (0, 0, START_S));
}

#[test]
fn a_damaged_best_round_does_not_stop_the_game() {
    let old = game();
    let text = save(&old).export();
    assert!(load(&text).world().resource::<RushView>().best.is_none(), "an old save has no part");
    let mut app = load(&text);
    app.world_mut().resource_mut::<Save>().0.set_part("rush", "{\"points\":".into());
    let mut app = timed(restart(app));
    assert!(notice(&app).contains("cannot read"));
    play_round(&mut app, 1);
    assert!(view(&app).best.is_some());
}
