//! The character wears finished items.

use character::Wardrobe;

use super::trade::restart_shop;
use super::*;

fn make_belt(app: &mut App) {
    start(app, "belt", "veg_tan");
    play_to(app, "end");
    act(app, UiAction::PutOnShelf);
}

fn wear(app: &mut App) -> u32 {
    go(app, Place::Character);
    let wardrobe = app.world().resource::<Wardrobe>();
    let belt = wardrobe.items().first().expect("the belt is on the shelf").clone();
    let mut look = app.world().resource::<PlayerLook>().0.clone();
    wardrobe.put_on(&mut look, belt.id);
    app.world_mut().resource_mut::<PlayerLook>().0 = look;
    settle(app);
    belt.id
}

/// The items that the character wears and that have a form.
fn worn(app: &mut App) -> usize {
    let mut worn = app.world_mut().query::<&character::worn::WornItems>();
    worn.single(app.world()).expect("one character").0.len()
}

#[test]
fn the_character_wears_a_belt_also_after_a_restart() {
    let mut app = game();
    make_belt(&mut app);
    let belt = wear(&mut app);
    assert_eq!(worn(&mut app), 1);
    let mut app = restart(app);
    assert_eq!(app.world().resource::<PlayerLook>().0.worn, [belt]);
    go(&mut app, Place::Character);
    assert_eq!(worn(&mut app), 1);
}

#[test]
fn a_sold_item_goes_away_from_the_character() {
    let mut app = game();
    make_belt(&mut app);
    let mut app = restart_shop(app);
    wear(&mut app);
    assert_eq!(worn(&mut app), 1);
    let shelf = app.world().resource::<Shelf>().items.clone();
    go(&mut app, Place::Shelf);
    act(&mut app, UiAction::SellItem(shelf[0].id.clone()));
    go(&mut app, Place::Character);
    assert_eq!(notice(&app), "");
    assert!(app.world().resource::<Wardrobe>().items().is_empty());
    assert_eq!(worn(&mut app), 0);
}
