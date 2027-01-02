//! The start without a wait, the steps that go on by themselves, and the quick finish.

use std::time::Duration;

use bevy::time::TimeUpdateStrategy;
use craft::ecs::{LiveScore, Picked, QuickFinish};
use game_ui::Do;
use game_ui::guide::{GuideView, Sign, StepResult};
use leather_core::ecs::Example;

use super::progress::click;
use super::*;
use crate::levels::Progress;
use crate::rush::Rush;

/// The game of a new player, with the shop. Each frame has the same time.
fn quick_game() -> App {
    let mut app = game();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)));
    let mut stages = app.world_mut().resource_mut::<Stages>();
    (stages.levels, stages.shop, stages.quick) = (true, true, true);
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    app
}

fn view(app: &App) -> &GuideView {
    app.world().resource::<GuideView>()
}

fn wait(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / 0.05) as usize {
        app.update();
    }
}

/// Waits until this step is open.
fn wait_for(app: &mut App, wanted: &str) {
    for _ in 0..200 {
        if step(app) == wanted {
            return;
        }
        app.update();
    }
    panic!("{} is still open, not {wanted}", step(app));
}

fn take(app: &mut App, tool: &str) {
    act(app, UiAction::TakeTool(tool.into()));
}

/// Works like the robot until this part of the step is done.
fn work_on(app: &mut App, part: f32, player: Player) {
    for gesture in craft::robot::gestures(work(app), &player) {
        if work(app).progress() >= part {
            break;
        }
        send(app, gesture);
    }
    send(app, Gesture::Lift);
}

/// Completes the step and waits for the next one.
fn do_step(app: &mut App) {
    command(app, Command::Play { until: None, player: Player::PERFECT });
}

#[test]
fn a_new_player_starts_with_the_knife_on_the_line() {
    let mut app = quick_game();
    assert_eq!((place(&app), work(&app).item(), step(&app)), (Place::Bench, "key_fob", "cut"));
    assert_eq!(notice(&app), "");
    // The arrow shows the knife, without a sentence.
    let bubble = view(&app).bubble.clone().unwrap();
    assert_eq!((&*bubble.title, &*bubble.text), ("Craft knife", ""));
    assert_eq!((view(&app).sign, &*view(&app).job), (None, ""));
    assert!(!app.world().resource::<Example>().pose.visible);

    // The see-through knife shows the movement until the player works.
    take(&mut app, "craft_knife");
    assert!(view(&app).bubble.is_none() && !view(&app).example);
    assert_eq!(view(&app).sign, Some(Sign::Trace));
    assert!(app.world().resource::<Example>().pose.visible);
    work_on(&mut app, 0.2, Player::PERFECT);
    settle(&mut app);
    assert!(!app.world().resource::<Example>().pose.visible);
    assert_eq!(view(&app).sign, None, "the player knows it now");

    // The same place after a restart, and the levels after the player leaves.
    let before = work(&app).clone();
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    assert!(*work(&app) == before);
    play_to(&mut app, "end");
    assert_eq!(place(&app), Place::Result);
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    assert_eq!(place(&app), Place::Choose, "the player is not new");
}

#[test]
fn a_complete_step_goes_on_by_itself() {
    let mut app = quick_game();
    take(&mut app, "craft_knife");
    work_on(&mut app, 0.5, Player::PERFECT);
    wait(&mut app, 3.0);
    assert_eq!(step(&app), "cut", "it is not complete");
    do_step(&mut app);
    assert_eq!(step(&app), "cut", "the player sees the result first");
    wait_for(&mut app, "stamp");
    assert_eq!(app.world().resource::<StepResult>().count, 1);
    // A step that the player can leave out waits.
    wait(&mut app, 3.0);
    assert_eq!(step(&app), "stamp");
}

#[test]
fn a_setting_stops_the_steps_that_go_on() {
    let mut app = quick_game();
    app.world_mut().resource_mut::<Settings>().quick_steps = false;
    do_step(&mut app);
    wait(&mut app, 3.0);
    assert_eq!(step(&app), "cut");
    act(&mut app, UiAction::NextStep);
    assert_eq!(step(&app), "stamp");
}

/// An own item needs leather from the shop. The player does not have to plan it.
#[test]
fn one_click_buys_the_leather_and_starts() {
    let mut app = after_a_key_fob();
    let coins = |app: &App| app.world().resource::<Save>().0.shop().coins();
    let before = coins(&app);
    click(&mut app, Do::NextLevel("bookmark".into()));
    assert_eq!(place(&app), Place::Leather);
    assert_eq!(notice(&app), "", "the button says it");
    let buy = app.world().resource::<Catalog>().to_buy.clone().unwrap();
    assert!(buy.can_pay && buy.needs_leather);
    let (item, leather) = ("bookmark".into(), "veg_tan".into());
    click(&mut app, Do::Send(UiAction::BuyAndStart { item, leather, offers: buy.offers }));
    assert_eq!((place(&app), work(&app).item()), (Place::Bench, "bookmark"));
    assert_eq!((coins(&app), notice(&app)), (before - buy.price, ""));
}

/// A customer has a key fob, so the player knows its steps.
fn after_a_key_fob() -> App {
    let mut app = quick_game();
    play_to(&mut app, "end");
    // The gift of the first customer would change the leather of the next item.
    super::progress::edit(&mut app, |shop| shop["sheets"] = serde_json::json!([]));
    app
}

#[test]
fn one_click_starts_a_level_and_the_known_patterns_go_to_their_places() {
    let mut app = after_a_key_fob();
    // The game placed the pattern of the first item, so this one is the first for the player.
    click(&mut app, Do::PickLevel("key_fob".into()));
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"));
    assert_eq!(view(&app).sign, Some(Sign::Click));
    wait(&mut app, 3.0);
    assert_eq!(step(&app), "choose", "the player does it one time");
    do_step(&mut app);
    wait_for(&mut app, "mark");
    play_to(&mut app, "end");
    act(&mut app, UiAction::Sell);
    go(&mut app, Place::Choose);

    let praised = app.world().resource::<StepResult>().count;
    // The line draws itself too, and it gives the combo a start.
    click(&mut app, Do::PickLevel("key_fob".into()));
    wait_for(&mut app, "mark");
    wait_for(&mut app, "cut");
    let combo = app.world().resource::<LiveScore>().run.combo;
    assert!((15..=20).contains(&combo), "{combo}");
    assert_eq!(app.world().resource::<StepResult>().count, praised, "no praise for the game");
    // The player goes back to draw it by hand.
    act(&mut app, UiAction::StepBack);
    wait(&mut app, 3.0);
    assert_eq!((step(&app), work(&app).progress()), ("mark", 0.0));
    act(&mut app, UiAction::StepBack);
    // The player goes back to move the pattern, and it does not go away again.
    act(&mut app, UiAction::StepBack);
    wait(&mut app, 3.0);
    assert_eq!((step(&app), work(&app).progress()), ("choose", 0.0));

    // The button still opens the leathers.
    go(&mut app, Place::Choose);
    click(&mut app, Do::ChooseLeather("coaster".into()));
    assert_eq!(place(&app), Place::Leather);
}

#[test]
fn the_game_finishes_a_known_step_at_the_quality_of_the_player() {
    let mut app = after_a_key_fob();
    click(&mut app, Do::PickLevel("key_fob".into()));
    play_to(&mut app, "cut");
    app.world_mut().resource_mut::<Settings>().quick_steps = false;
    take(&mut app, "craft_knife");
    let careful = Player { error_mm: 0.5, tension: 1.0 };
    work_on(&mut app, 0.2, careful);
    settle(&mut app);
    assert!(!view(&app).can_finish, "the player did only a small part");
    act(&mut app, UiAction::QuickFinish);
    assert!(!app.world().resource::<QuickFinish>().on);

    work_on(&mut app, 0.6, careful);
    settle(&mut app);
    assert_eq!((view(&app).can_finish, view(&app).sign), (true, Some(Sign::Finish)));
    let score = work(&app).score_now().unwrap();
    let combo = |app: &App| {
        let run = &app.world().resource::<LiveScore>().run;
        (run.combo, run.best_combo)
    };
    let (points, by_hand) = (app.world().resource::<LiveScore>().run.points, combo(&app));
    act(&mut app, UiAction::QuickFinish);
    assert!(app.world().resource::<QuickFinish>().on);
    assert!(app.world().resource::<Example>().pose.visible, "the tool shows");
    wait(&mut app, 2.0);
    assert!(work(&app).can_go_next() && !app.world().resource::<QuickFinish>().on);
    assert!(!view(&app).can_finish);
    assert_eq!(combo(&app), by_hand, "only the player makes a combo");
    assert!(app.world().resource::<LiveScore>().run.points > points);
    // The tools of the player help a little.
    let new = work(&app).score_now().unwrap();
    assert!(new + 5 >= score && new <= score + 15, "{new}, not {score}");
    assert!(app.world().resource::<Picked>().tool.is_some());
}

#[test]
fn an_exercise_trains_the_hand_without_the_quick_finish() {
    let mut app = after_a_key_fob();
    click(&mut app, Do::Send(UiAction::StartExercise("practice_straight_cut".into())));
    assert_eq!(place(&app), Place::Bench);
    work_on(&mut app, 0.8, Player::PERFECT);
    settle(&mut app);
    assert!(work(&app).can_finish(1) && !view(&app).can_finish);
}

#[test]
fn in_a_round_the_player_does_all_of_the_work() {
    let mut app = quick_game();
    act(&mut app, UiAction::StartRush);
    app.world_mut().resource_mut::<Screens>().go(Place::Bench);
    wait(&mut app, 2.0);
    assert!(app.world().resource::<Rush>().is_on() && work(&app).item() != "key_fob");
    let kind = work(&app).step().unwrap().action.kind();
    for _ in 0..4 {
        app.world_mut().resource_mut::<Progress>().train(kind, 100);
    }
    work_on(&mut app, 0.6, Player::PERFECT);
    settle(&mut app);
    assert!(work(&app).can_finish(craft::MOST_SKILL), "it is possible on the bench of a level");
    let done = work(&app).progress();
    act(&mut app, UiAction::QuickFinish);
    wait(&mut app, 1.0);
    assert!(!app.world().resource::<QuickFinish>().on);
    assert_eq!(work(&app).progress(), done);
    assert!(!app.world().resource::<Example>().pose.visible, "no example during the clock");
}

#[test]
fn the_second_coat_comes_by_itself() {
    let mut app = quick_game();
    for wanted in ["stamp", "dye"] {
        do_step(&mut app);
        act(&mut app, UiAction::NextStep);
        wait_for(&mut app, wanted);
    }
    take(&mut app, "wool_dauber");
    work_on(&mut app, 0.3, Player::PERFECT);
    wait(&mut app, 2.0);
    assert!(work(&app).progress() < 0.45, "the first coat is for the player");
    let combo = |app: &App| app.world().resource::<LiveScore>().run.combo;
    let before = combo(&app);
    work_on(&mut app, 0.5, Player::PERFECT);
    settle(&mut app);
    assert!(app.world().resource::<QuickFinish>().keeps_combo);
    wait_for(&mut app, "bevel");
    assert!(combo(&app) > before + 12, "both coats count: {before}, {}", combo(&app));
}

/// The way goes on with the coins of the player, also when the workshop has a new level.
#[test]
fn a_customer_can_be_served_after_each_order() {
    use super::orders::orders;
    let mut app = quick_game();
    for count in 0..6 {
        play_to(&mut app, "end");
        assert!(app.world().resource::<ResultView>().order.is_some(), "{count}");
        go(&mut app, Place::Choose);
        let can_pay = |order: &&game_ui::view::OrderView| {
            order.to_buy.as_ref().is_none_or(|list| list.can_pay)
        };
        // The player likes the most difficult one.
        let order = orders(&app).orders.iter().filter(can_pay).max_by_key(|order| order.effort);
        let order = order.expect("one order can start").clone();
        click(&mut app, Do::Send(UiAction::MakeOrder(order.id.clone())));
        assert_eq!((place(&app), work(&app).item()), (Place::Bench, &*order.item));
        assert_eq!(notice(&app), "");
    }
    assert!(orders(&app).level >= 2);
}
