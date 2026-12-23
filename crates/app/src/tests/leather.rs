//! The leather screen with the real item.

use game_ui::nav::ModelView;
use leather_render::{Drawings, LeatherLook};

use super::*;

fn select(app: &mut App, item: &str, leather: &str) {
    *app.world_mut().resource_mut::<Choice>() =
        Choice { item: Some(item.into()), leather: Some(leather.into()) };
}

fn shown(app: &App) -> &Drawings {
    app.world().resource::<Drawings>()
}

/// True when the first piece has the look of this leather.
fn is_in(app: &App, leather: &str) -> bool {
    let look = LeatherLook::for_leather(leather_data::catalog().leather(leather).unwrap());
    shown(app).pieces.first().is_some_and(|piece| piece.look == look)
}

fn wait_for_model(app: &mut App) {
    let is_ready =
        |app: &App| !app.world().resource::<ModelView>().waits && !shown(app).pieces.is_empty();
    for _ in 0..2000 {
        app.update();
        if is_ready(app) {
            return settle(app);
        }
    }
    panic!("the model is not ready");
}

#[test]
fn the_leather_screen_shows_the_finished_item_in_the_selected_leather() {
    let mut app = game();
    select(&mut app, "card_holder", "veg_tan");
    go(&mut app, Place::Leather);
    wait_for_model(&mut app);
    assert!(is_in(&app, "veg_tan"));
    assert!(app.world().get_resource::<Bench>().is_none(), "no work starts");
    // Another leather comes at once, and the exact model comes later.
    select(&mut app, "card_holder", "pull_up");
    settle(&mut app);
    assert!(is_in(&app, "pull_up"));
    assert!(!app.world().resource::<ModelView>().waits);
    // The model goes away with the screen.
    go(&mut app, Place::Choose);
    assert!(shown(&app).pieces.is_empty());
    go(&mut app, Place::Leather);
    settle(&mut app);
    assert!(is_in(&app, "pull_up"), "the model is still ready");
    start(&mut app, "card_holder", "veg_tan");
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"));
}

#[test]
fn an_unsuitable_leather_also_shows_on_the_item() {
    let mut app = game();
    let data = leather_data::catalog();
    let bad = data.leathers.iter().find(|l| data.job("card_holder", &l.id).is_err()).unwrap();
    select(&mut app, "card_holder", &bad.id);
    go(&mut app, Place::Leather);
    wait_for_model(&mut app);
    assert!(is_in(&app, &bad.id));
}
