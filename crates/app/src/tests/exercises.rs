//! The exercises in the full game.

use game_ui::view::{Exercises, StepView};

use super::*;

fn exercise(app: &mut App, id: &str) {
    command(app, Command::Exercise(id.into()));
}

fn play(app: &mut App, player: Player) {
    command(app, Command::Play { until: Some("end".into()), player });
}

fn best(app: &App, id: &str) -> Option<u8> {
    let view = &app.world().resource::<Exercises>().0;
    view.iter().find(|e| e.id == id).unwrap().best
}

/// The parts of the save without the result of the exercises.
fn other_parts(app: &App) -> Vec<Option<String>> {
    let parts = ["shelf", "bench", "bench/key_fob/veg_tan"];
    parts.map(|name| save(app).part(name).map(String::from)).into()
}

#[test]
fn each_exercise_can_be_done_and_leaves_nothing_on_the_shelf() {
    let mut app = game();
    let exercises = app.world().resource::<Exercises>().0.iter();
    let ids: Vec<_> = exercises.map(|e| (e.id.clone(), e.picture.is_some())).collect();
    assert_eq!(ids.len(), 10);
    for (id, has_picture) in ids {
        assert!(has_picture, "{id}");
        exercise(&mut app, &id);
        assert_eq!((place(&app), work(&app).item()), (Place::Bench, id.as_str()));
        let view = app.world().resource::<StepView>();
        assert!(view.number == 1 && view.count <= 3 && !view.can_go_back, "{id}: {view:?}");
        play(&mut app, Player::PERFECT);
        assert_eq!(place(&app), Place::Result, "{id}");
        let result = app.world().resource::<ResultView>();
        assert!(result.quality >= 95, "{id}: {}", result.quality);
        let shown = result.exercise.as_ref().unwrap();
        assert!(shown.good.is_some() && shown.changes.is_empty(), "{id}: {shown:?}");
        assert_eq!(shown.best_before, None);
        assert!(best(&app, &id).is_some());
        go(&mut app, Place::Exercises);
        assert!(!app.world().contains_resource::<Bench>());
        assert!(save(&app).part(&format!("bench/{id}/veg_tan")).is_none(), "{id}");
    }
    assert!(app.world().resource::<Shelf>().items.is_empty());
    assert_eq!(notice(&app), "");
}

#[test]
fn a_wrong_exercise_says_what_to_change_and_the_best_result_stays() {
    let mut app = game();
    let id = "practice_stitch";
    exercise(&mut app, id);
    play(&mut app, Player { error_mm: 0.0, tension: 0.8 });
    let result = app.world().resource::<ResultView>().clone();
    let shown = result.exercise.unwrap();
    assert!(!shown.changes.is_empty());
    assert!(shown.changes.iter().all(|c| !c.text.is_empty() && !c.change.is_empty()));
    // The button opens the bench.
    go(&mut app, Place::Bench);
    act(&mut app, UiAction::MakeAgain);
    assert_eq!((place(&app), step(&app)), (Place::Bench, "stitch"));
    play(&mut app, Player::PERFECT);
    let better = app.world().resource::<ResultView>().clone();
    assert_eq!(better.exercise.unwrap().best_before, Some(result.quality));
    assert!(better.quality > result.quality);
    let app = restart(app);
    assert_eq!(best(&app, id), Some(better.quality));
}

#[test]
fn an_open_exercise_stays_after_a_restart_but_not_after_the_player_leaves() {
    let mut app = game();
    exercise(&mut app, "practice_stitch");
    send(&mut app, Gesture::Pull { tension: 0.9 });
    let before = work(&app).clone();
    let mut app = restart(app);
    assert_eq!(place(&app), Place::Bench);
    assert!(*work(&app) == before);
    go(&mut app, Place::Choose);
    exercise(&mut app, "practice_stitch");
    assert_eq!(work(&app).progress(), 0.0);
}

#[test]
fn an_exercise_does_not_change_an_item_of_the_game() {
    for shop in [false, true] {
        let mut app = game();
        app.world_mut().resource_mut::<Stages>().shop = shop;
        settle(&mut app);
        start(&mut app, "key_fob", "veg_tan");
        play_to(&mut app, "cut");
        let before = work(&app).clone();
        go(&mut app, Place::Exercises);
        let parts = other_parts(&app);
        let items = app.world().resource::<Save>().0.shop().clone();
        exercise(&mut app, "practice_holes");
        play(&mut app, Player { error_mm: 0.4, tension: 1.0 });
        assert_eq!(place(&app), Place::Result);
        assert_eq!(app.world().resource::<ResultView>().price, None);
        go(&mut app, Place::Choose);
        assert_eq!(other_parts(&app), parts, "shop: {shop}");
        assert!(*save(&app).shop() == items, "shop: {shop}");
        start(&mut app, "key_fob", "veg_tan");
        assert!(*work(&app) == before, "shop: {shop}");
    }
}
