//! Plays the orders of the customers.

use game_ui::view::{OrderOffer, OrderView, OrdersView, ShopView};
use leather_data::StepKind;
use shop::{Grade, Wish};

use super::trade::{CAREFUL, coins, make, play, restart_shop, sell, shop_game};
use super::*;
use crate::trade::sheet_offer;

fn slips(app: &App) -> &[OrderView] {
    &app.world().resource::<OrdersView>().orders
}

/// The second group is open, so the customers come.
fn game_with_customers() -> App {
    let mut app = shop_game();
    for _ in 0..2 {
        make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
        sell(&mut app);
    }
    assert!(app.world().resource::<Stages>().orders);
    app
}

/// Refuses orders until one is `wanted`. Gives its id.
fn find(app: &mut App, wanted: impl Fn(&shop::Order) -> bool) -> String {
    for count in 0..300 {
        if let Some(order) = save(app).shop().orders().iter().find(|order| wanted(order)) {
            return order.id.to_string();
        }
        // Each of them in turn: two open orders are never for the same item.
        let slips = slips(app);
        let old = slips[count % slips.len()].id.clone();
        app.world_mut().write_message(UiAction::RefuseOrder(old));
        app.update();
        app.update();
    }
    panic!("this order never comes");
}

/// A key fob with letters, in the leather that the player has.
fn key_fob_with_letters(order: &shop::Order) -> bool {
    key_fob_with_free_leather(order) && order.letters().is_some()
}

fn key_fob_with_free_leather(order: &shop::Order) -> bool {
    order.item == "key_fob"
        && order.leather().is_none_or(|leather| leather == "veg_tan")
        && !order.wishes.iter().any(|wish| matches!(wish, Wish::Grade(_)))
}

fn make_order(app: &mut App, id: &str) {
    go(app, Place::Choose);
    act(app, UiAction::MakeOrder(id.into()));
}

fn offer(app: &App) -> Option<OrderOffer> {
    app.world().resource::<ResultView>().order.clone()
}

#[test]
fn the_player_makes_an_order_with_the_letters_of_the_customer() {
    let mut app = game_with_customers();
    assert_eq!(slips(&app).len(), 3);
    let id = find(&mut app, key_fob_with_letters);
    let order = save(&app).shop().orders().iter().find(|o| o.id.to_string() == id).unwrap();
    let (letters, name) =
        (order.letters().unwrap().to_string(), order.customer().unwrap().name.clone());
    make_order(&mut app, &id);
    assert_eq!(notice(&app), "");
    let choice = app.world().resource::<Choice>().clone();
    assert_eq!(choice.item.as_deref(), Some("key_fob"));
    assert_eq!(choice.leather.as_deref(), Some("veg_tan/scrap"));
    let line = app.world().resource::<Catalog>().order.clone().unwrap().1;
    assert!(line.contains(&name) && line.contains(&letters), "{line}");

    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    assert_eq!(work(&app).initials(), letters);
    let offer = offer(&app).expect("the customer wants it");
    assert_eq!((&offer.order, &offer.customer), (&id, &name));
    assert!(offer.wishes.iter().any(|wish| wish.text.contains(&letters) && wish.met == Some(true)));
    let shop_price = app.world().resource::<ResultView>().price.unwrap();
    assert!(offer.price > shop_price);

    let before = coins(&app);
    app.world_mut().resource_mut::<Screens>().go(Place::Orders);
    act(&mut app, offer.action());
    assert_eq!(coins(&app), before + offer.price);
    let view = app.world().resource::<OrdersView>();
    assert_eq!((view.coins, view.done, view.orders.len()), (before + offer.price, 1, 3));
    assert!(view.thanks.as_ref().unwrap().starts_with(&name), "{:?}", view.thanks);
    assert!(!app.world().contains_resource::<Bench>());
    let shelf = app.world().resource::<Shelf>();
    assert!(shelf.items.is_empty());
    assert_eq!((&shelf.sold[0].buyer, shelf.sold[0].price), (&name, offer.price));
    assert_eq!(app.world().resource::<Catalog>().order, None);
    go(&mut app, Place::Choose);
    assert_eq!(app.world().resource::<OrdersView>().thanks, None);
    act(&mut app, offer.action());
    assert_eq!(notice(&app), "This item is sold.");
}

#[test]
fn an_order_stays_after_a_restart_and_the_name_is_on_the_bench() {
    let mut app = shop_game();
    let id = find(&mut app, key_fob_with_letters);
    // The item is on the bench before the player selects the order.
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    play(&mut app, "cut", CAREFUL);
    make_order(&mut app, &id);
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    let order = save(&app).shop().chosen_order().unwrap().clone();
    assert_eq!((step(&app), work(&app).initials()), ("cut", order.letters().unwrap()));
    let mut app = restart_shop(app);
    assert_eq!(save(&app).shop().chosen_order(), Some(&order));
    let name = &order.customer().unwrap().name;
    assert_eq!(app.world().resource::<StepView>().item, format!("Key fob for {name}"));
    go(&mut app, Place::Orders);
    assert!(slips(&app).iter().any(|slip| slip.chosen && slip.id == id));
    act(&mut app, UiAction::PutBackOrder);
    assert!(slips(&app).iter().all(|slip| !slip.chosen));
    assert_eq!(slips(&app).len(), 3);
}

#[test]
fn the_bench_tells_the_colour_and_the_customer_pays_for_it() {
    let mut app = game_with_customers();
    let wants = |order: &shop::Order| {
        key_fob_with_free_leather(order) && order.color(ColorUse::Metal).is_some()
    };
    let id = find(&mut app, wants);
    make_order(&mut app, &id);
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    let order = save(&app).shop().chosen_order().unwrap().clone();
    let color = order.color(ColorUse::Metal).unwrap().to_string();
    let note = |app: &App| app.world().resource::<StepView>().note.clone().unwrap_or_default();
    assert!(!note(&app).contains("wants"), "{}", note(&app));
    let metal = work(&app).job().steps().find(|s| s.action.kind() == StepKind::SetHardware);
    play(&mut app, &metal.unwrap().id, CAREFUL);
    let line = format!("{} wants ", order.customer().unwrap().name);
    assert!(note(&app).contains(&line) && note(&app).contains("metal"), "{}", note(&app));
    act(&mut app, UiAction::SelectColor(color));
    play(&mut app, "end", CAREFUL);
    let offer = offer(&app).unwrap();
    assert!(offer.wishes.iter().any(|w| w.text.contains("metal") && w.met == Some(true)));
}

#[test]
fn the_bench_tells_the_design_and_the_customer_pays_for_it() {
    let mut app = game_with_customers();
    let wants = |order: &shop::Order| {
        order.item == "coaster"
            && order.leather() == Some("veg_tan")
            && order.design().is_some_and(|design| design != "heart")
            && !order.wishes.iter().any(|wish| matches!(wish, Wish::Grade(_)))
    };
    let id = find(&mut app, wants);
    make_order(&mut app, &id);
    act(&mut app, UiAction::Start { item: "coaster".into(), leather: "veg_tan/scrap".into() });
    let order = save(&app).shop().chosen_order().unwrap().clone();
    let design = order.design().unwrap().to_string();
    let note = |app: &App| app.world().resource::<StepView>().note.clone().unwrap_or_default();
    play(&mut app, "decorate", CAREFUL);
    let line = format!("{} wants the ", order.customer().unwrap().name);
    assert!(note(&app).contains(&line) && note(&app).contains(" design."), "{}", note(&app));
    act(&mut app, UiAction::SelectDesign(design.clone()));
    play(&mut app, "end", CAREFUL);
    assert_eq!(work(&app).decorations(), [design.as_str()]);
    let offer = offer(&app).unwrap();
    assert!(offer.wishes.iter().any(|w| w.text.ends_with(" design") && w.met == Some(true)));
}

#[test]
fn practice_does_not_use_the_order() {
    let mut app = shop_game();
    let id = find(&mut app, key_fob_with_letters);
    make_order(&mut app, &id);
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "veg_tan".into() });
    assert_eq!(app.world().resource::<StepView>().item, "Key fob (practice)");
    play(&mut app, "end", CAREFUL);
    assert_eq!(offer(&app), None);
}

#[test]
fn an_item_from_the_shelf_can_go_to_a_customer() {
    let mut app = shop_game();
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    act(&mut app, UiAction::PutOnShelf);
    go(&mut app, Place::Orders);
    let id = find(&mut app, |order| order.item == "key_fob");
    let slip = slips(&app).iter().find(|slip| slip.id == id).unwrap().clone();
    let offer = slip.offer.expect("the shelf has one");
    assert_eq!(offer.wishes.len(), slip.wishes.len());
    // The combo of the key fob gave coins too.
    let before = coins(&app);
    act(&mut app, offer.action());
    assert_eq!(coins(&app), before + offer.price);
    assert!(slips(&app).iter().all(|slip| slip.id != id));
}

#[test]
fn an_order_selects_the_best_leather_or_tells_what_to_buy() {
    let mut app = shop_game();
    let wants = |leather: &'static str, grade: bool| {
        move |order: &shop::Order| {
            order.leather() == Some(leather)
                && order.wishes.iter().any(|wish| matches!(wish, Wish::Grade(_))) == grade
        }
    };
    // The player has no pull-up leather. The first screen tells where to get it.
    let id = find(&mut app, wants("pull_up", false));
    make_order(&mut app, &id);
    let choice = app.world().resource::<Choice>().clone();
    assert_eq!(choice.leather.as_deref(), Some("pull_up"));
    let check = choice.check(app.world().resource::<Catalog>());
    assert!(format!("{check:?}").contains("The shop sells it"), "{check:?}");
    // Free scrap is there, but this customer wants better leather.
    let panel = |grade| UiAction::Buy(sheet_offer("veg_tan", "panel", grade));
    act(&mut app, panel(Grade::Standard));
    act(&mut app, panel(Grade::Select));
    assert!(app.world().resource::<ShopView>().coins < 50);
    let id = find(&mut app, wants("veg_tan", true));
    make_order(&mut app, &id);
    let choice = app.world().resource::<Choice>().clone();
    assert_eq!(choice.leather.as_deref(), Some("veg_tan/select"));
    assert!(choice.check(app.world().resource::<Catalog>()).is_ok());
}

#[test]
fn without_the_shop_nobody_orders() {
    let mut app = game();
    assert!(slips(&app).is_empty());
    let id = save(&app).shop().orders()[0].id.to_string();
    let item = save(&app).shop().orders()[0].item.clone();
    act(&mut app, UiAction::MakeOrder(id));
    start(&mut app, &item, "veg_tan");
    assert_eq!(work(&app).initials(), "AB");
    assert!(!app.world().resource::<StepView>().item.contains(" for "));
    play_to(&mut app, "end");
    assert_eq!(offer(&app), None);
}

#[test]
fn the_customers_come_after_the_first_group() {
    let mut app = shop_game();
    let orders = |app: &App| app.world().resource::<Stages>().orders;
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    assert_eq!((orders(&app), offer(&app)), (false, None));
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    assert!(orders(&app));
    assert!(notice(&app).ends_with("Customers now order items from you."), "{}", notice(&app));
}
