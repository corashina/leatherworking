//! The goals and today's challenge in the full game.

use game_ui::goals::{GoalReached, GoalView, GoalsView};
use game_ui::rush::{DailyGain, RushResult};
use tool_models::ToolFinish;

use super::progress::{full_game, reload_page};
use super::rewards::make_fob;
use super::rush::{make_piece, points, timed, view, wait_for};
use super::trade::{CAREFUL, coins, play};
use super::*;
use crate::daily::{Daily, Today};

const DAY: u32 = 20_000;

#[derive(Resource, Default)]
struct Reached(Vec<GoalReached>);

fn goals(app: &App) -> &GoalsView {
    app.world().resource::<GoalsView>()
}

fn goal<'a>(app: &'a App, text: &str) -> &'a GoalView {
    let mut all = goals(app).groups.iter().flat_map(|group| &group.goals);
    all.find(|goal| goal.text.contains(text)).unwrap_or_else(|| panic!("{text}: {:?}", goals(app)))
}

fn badges(app: &App) -> usize {
    goals(app).count().0
}

/// The game of a player, with a clock of the test and a day of the test.
fn arcade() -> App {
    let mut app = timed(full_game());
    set_day(&mut app, DAY);
    app
}

fn set_day(app: &mut App, day: u32) {
    app.world_mut().resource_mut::<Today>().0 = day;
    settle(app);
}

fn play_round(app: &mut App, start: UiAction, pieces: usize) -> RushResult {
    go(app, Place::Rush);
    act(app, start);
    wait_for(app, |app| view(app).word.1 == "Go!");
    for _ in 0..pieces {
        make_piece(app, Player::PERFECT);
    }
    wait_for(app, |app| place(app) == Place::Rush);
    settle(app);
    view(app).result.clone().unwrap()
}

#[test]
fn a_finished_item_gives_badges_with_coins_and_they_stay() {
    let mut app = full_game();
    assert_eq!(goals(&app).count(), (0, 48));
    assert!(!goals(&app).near.iter().any(|goal| goal.done > 0));
    let before = coins(&app);
    app.init_resource::<Reached>().add_systems(
        Last,
        |mut new: MessageReader<GoalReached>, mut all: ResMut<Reached>| {
            all.0.extend(new.read().cloned());
        },
    );
    make_fob(&mut app);
    // More badges at the same time would be too much for the first item.
    let text = "Make a combo of 30".to_string();
    let note = GoalReached { text, badge: 1, coins: 10, look: None };
    assert_eq!(app.world().resource::<Reached>().0, [note]);
    assert_eq!((badges(&app), coins(&app)), (1, before + 10));
    let near = goals(&app).near.first().expect("the item was a step to a goal");
    assert!(near.done > near.before && near.done < near.all, "{near:?}");
    assert_eq!(goal(&app, "different items").value, 1);

    let (count, purse) = (badges(&app), coins(&app));
    go(&mut app, Place::Choose);
    reload_page(&mut app);
    assert_eq!((badges(&app), coins(&app)), (count, purse), "no badge comes two times");
    assert_eq!(goal(&app, "different items").value, 1);
}

#[test]
fn an_old_save_gets_its_badges() {
    let mut app = full_game();
    make_fob(&mut app);
    go(&mut app, Place::Choose);
    let mut game = app.world_mut().resource_mut::<Save>();
    game.0.remove_part("goals");
    game.0.set_part("rush", r#"{"points":60000,"pieces":21,"rounds":4}"#.into());
    reload_page(&mut app);
    assert_eq!(notice(&app), "");
    assert_eq!(goal(&app, "in one round").badges, 2);
    assert_eq!(goal(&app, "pieces").value, 21);
    assert_eq!(goal(&app, "different items").value, 1);
    assert!(goal(&app, "stars").value >= 2);
}

#[test]
fn free_mode_counts_only_rush_and_gives_no_badges() {
    let mut app = full_game();
    act(&mut app, UiAction::SetFreeMode(true));
    super::free::open(&mut app, "key_fob", "goatskin");
    play(&mut app, "end", CAREFUL);
    go(&mut app, Place::Choose);
    assert_eq!((goal(&app, "different items").value, goal(&app, "stars").value), (0, 0));
    assert_eq!(goal(&app, "combo").value, 0);
    // A round is the same in both modes, but the coins are only for the normal game.
    let mut app = timed(app);
    play_round(&mut app, UiAction::StartDaily, 2);
    assert_eq!((goal(&app, "pieces").value, badges(&app)), (2, 0));
    go(&mut app, Place::Choose);
    act(&mut app, UiAction::SetFreeMode(false));
    assert_eq!((goal(&app, "different items").value, goal(&app, "leathers").value), (0, 0));
    assert_eq!(goal(&app, "challenge").badges, 1, "the badges waited for the normal game");
}

#[test]
fn the_challenge_has_the_same_pieces_for_the_full_day() {
    let mut app = arcade();
    let daily = view(&app).daily.clone();
    assert_eq!((daily.rules.len(), daily.best, daily.stamps), (2, None, 0));
    assert!(daily.tomorrow.contains(" and ") && !daily.reward.is_empty());
    let first_piece = |app: &mut App| {
        go(app, Place::Rush);
        act(app, UiAction::StartDaily);
        assert!(view(app).is_daily);
        (work(app).item().to_string(), work(app).leather().to_string())
    };
    let first = first_piece(&mut app);
    assert!(!view(&app).note.is_empty(), "the player reads the two rules");
    assert_eq!(first_piece(&mut app), first);
    let other = (1..6).any(|n| {
        set_day(&mut app, DAY + n);
        first_piece(&mut app) != first
    });
    assert!(other, "a different day has different pieces");
}

#[test]
fn a_challenge_gives_a_stamp_and_then_the_player_races_the_best_round() {
    let mut app = arcade();
    let before = coins(&app);
    let first = play_round(&mut app, UiAction::StartDaily, 3);
    assert_eq!(first.daily, Some(DailyGain { stamp_coins: Some(10), reward: None }));
    assert_eq!(first.best_before, None);
    assert_eq!((view(&app).daily.best, view(&app).daily.stamps), (Some(first.points), 1));
    assert!(view(&app).best.is_none(), "the usual rounds have their own best round");
    assert_eq!(view(&app).again(), UiAction::StartDaily);
    assert_eq!(goal(&app, "challenge").badges, 1);
    // The stamp, and 10 coins for each first badge.
    assert!(coins(&app) >= before + 20);

    act(&mut app, UiAction::StartDaily);
    wait_for(&mut app, |app| view(app).word.1 == "Go!");
    make_piece(&mut app, Player::PERFECT);
    let lead = view(&app).gain.1.lead.expect("there is a round to race");
    let now = points(&app) as i32;
    assert!(lead.abs() < now / 2, "the same piece gives about the same points: {lead} of {now}");
    wait_for(&mut app, |app| place(app) == Place::Rush);
    settle(&mut app);
    let second = view(&app).result.clone().unwrap();
    assert_eq!((second.best_before, second.daily), (Some(first.points), Some(default())));
    assert_eq!(view(&app).daily.stamps, 1, "one stamp for each day");

    reload_page(&mut app);
    assert_eq!((view(&app).daily.best, view(&app).daily.stamps), (Some(first.points), 1));
    set_day(&mut app, DAY + 3);
    assert_eq!((view(&app).daily.best, view(&app).daily.stamps), (None, 1));
}

#[test]
fn a_full_card_gives_a_look_for_the_tools() {
    let mut app = arcade();
    let text = r#"{"stamps":4,"stamp_day":19990}"#;
    app.world_mut().resource_mut::<Save>().0.set_part("daily", text.into());
    reload_page(&mut app);
    set_day(&mut app, DAY);
    assert_eq!(view(&app).daily.reward, "White ice");
    let result = play_round(&mut app, UiAction::StartDaily, 1);
    let reward = result.daily.unwrap().reward.expect("the card is full");
    assert!(reward.title.contains("White ice"), "{reward:?}");
    assert_eq!((view(&app).daily.stamps, view(&app).daily.stamps_all), (5, 5));
    assert_eq!(app.world().resource::<ToolFinish>().0.map(|look| look.id), Some("ice"));
    assert!(view(&app).daily.reward.contains("coins"), "the next card gives coins");
    assert_eq!(app.world().resource::<Daily>().stamps, 5);
}

#[test]
fn the_tab_has_a_point_only_when_the_challenge_is_new() {
    let mut app = arcade();
    let has_point = |app: &App| app.world().resource::<Stages>().new_daily;
    assert!(!has_point(&app), "a new player does not know rush mode");
    play_round(&mut app, UiAction::StartRush, 1);
    assert!(has_point(&app));
    play_round(&mut app, UiAction::StartDaily, 1);
    assert!(!has_point(&app));
    set_day(&mut app, DAY + 1);
    assert!(has_point(&app));
}

#[test]
fn a_usual_round_counts_for_the_goals_but_gives_no_stamp() {
    let mut app = arcade();
    let result = play_round(&mut app, UiAction::StartRush, 2);
    assert_eq!(result.daily, None);
    assert_eq!(goal(&app, "pieces").value, 2);
    assert_eq!(goal(&app, "in one round").value.max(result.points), result.points);
    assert_eq!((view(&app).daily.best, view(&app).daily.stamps), (None, 0));
    let near = goals(&app).near_rush.as_ref().unwrap();
    assert!(near.done > 0, "{near:?}");
}

#[test]
fn damaged_parts_do_not_stop_the_game() {
    let mut app = full_game();
    let mut game = app.world_mut().resource_mut::<Save>();
    game.0.set_part("goals", "{\"values\":".into());
    game.0.set_part("daily", "[]".into());
    reload_page(&mut app);
    assert!(notice(&app).contains("cannot read"));
    assert_eq!((badges(&app), view(&app).daily.stamps), (0, 0));
}
