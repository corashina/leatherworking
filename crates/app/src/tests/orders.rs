//! Plays the orders of the customers.

use craft::ecs::LiveScore;
use game_ui::guide::{CustomerSays, CustomerView, LevelResult};
use game_ui::nav::Do;
use game_ui::view::{OrderOffer, OrderView, OrdersView, Sale, ShopView};
use leather_data::StepKind;
use shop::{Answer, Goal, GoalKind, Grade, Wish};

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

/// Makes a key fob for a customer with this kind of goal. `player` makes it.
fn make_for(app: &mut App, kind: GoalKind, player: Player) -> shop::Order {
    let id = find(app, |order| {
        key_fob_with_free_leather(order) && order.goal.as_ref().is_some_and(|g| g.kind() == kind)
    });
    make_order(app, &id);
    let order = save(app).shop().chosen_order().unwrap().clone();
    make(app, "key_fob", "veg_tan/scrap", player);
    order
}

fn goal_is_met(app: &App) -> bool {
    offer(app).unwrap().goal.unwrap().met.unwrap()
}

#[test]
fn good_work_reaches_the_goals_of_skill_and_careless_work_does_not() {
    let careless = Player { error_mm: 1.9, tension: 1.5 };
    for kind in [GoalKind::Row, GoalKind::Perfect, GoalKind::Clean] {
        for (player, wanted) in [(Player::PERFECT, true), (careless, false)] {
            // Most work on a key fob is easy, so careless players also get a long row.
            if kind == GoalKind::Row && !wanted {
                continue;
            }
            let mut app = game_with_customers();
            app.world_mut().resource_mut::<Stages>().levels = true;
            make_for(&mut app, kind, player);
            assert_eq!(goal_is_met(&app), wanted, "{kind:?} {player:?}");
            let marks = &app.world().resource::<LevelResult>().order;
            let offer = offer(&app).unwrap();
            assert_eq!((marks.len(), marks.last()), (offer.wishes.len() + 1, Some(&wanted)));
        }
    }
}

#[test]
fn a_riddle_and_a_surprise_are_solved_with_a_colour() {
    for kind in [GoalKind::Riddle, GoalKind::Surprise] {
        for is_right in [true, false] {
            let mut app = game_with_customers();
            let id = find(&mut app, |order| {
                let of_metal = matches!(
                    &order.goal,
                    Some(
                        Goal::Surprise(ColorUse::Metal)
                            | Goal::Riddle(Answer::Color(ColorUse::Metal, _))
                    )
                );
                key_fob_with_free_leather(order)
                    && of_metal
                    && order.goal.as_ref().unwrap().kind() == kind
            });
            make_order(&mut app, &id);
            act(
                &mut app,
                UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() },
            );
            let order = save(&app).shop().chosen_order().unwrap().clone();
            let metal = work(&app).job().steps().find(|s| s.action.kind() == StepKind::SetHardware);
            play(&mut app, &metal.unwrap().id, CAREFUL);
            let note = app.world().resource::<StepView>().note.clone().unwrap_or_default();
            assert!(note.contains(&order.customer().unwrap().name), "{note}");
            let answer = match order.goal.unwrap() {
                Goal::Riddle(Answer::Color(_, id)) => id,
                _ => "copper".into(),
            };
            let colors = leather_data::catalog().colors_for(ColorUse::Metal);
            // The first colour is the usual one.
            let wrong = colors.iter().skip(1).find(|color| color.id != answer).unwrap().id.clone();
            match (is_right, kind) {
                (true, _) => act(&mut app, UiAction::SelectColor(answer)),
                (false, GoalKind::Riddle) => act(&mut app, UiAction::SelectColor(wrong)),
                _ => {}
            }
            play(&mut app, "end", CAREFUL);
            assert_eq!(goal_is_met(&app), is_right, "{kind:?}");
        }
    }
}

#[test]
fn a_customer_who_is_happy_for_the_first_time_brings_a_parcel() {
    let mut app = game_with_customers();
    let order = make_for(&mut app, GoalKind::Row, Player::PERFECT);
    let sheets = save(&app).shop().sheets().len();
    let before = coins(&app);
    let offer = offer(&app).unwrap();
    act(&mut app, offer.action());
    let sale = |app: &App| app.world().resource::<ResultView>().sale.clone();
    let Some(Sale { price, thanks, face, happy, gift }) = sale(&app) else { panic!("no sale") };
    assert_eq!((price, happy, face.is_some()), (offer.price, true, true));
    let happy_line = &order.customer().unwrap().lines.happy;
    assert!(thanks.as_ref().unwrap().contains(happy_line), "{thanks:?}");
    let gift = gift.expect("a parcel");
    assert_eq!(save(&app).shop().sheets().len(), sheets + 1, "{gift:?}");
    assert_eq!(coins(&app), before + offer.price);
    settle(&mut app);
    assert_eq!(sale(&app).unwrap().gift, Some(gift), "the parcel stays on the screen");
    go(&mut app, Place::Orders);
    let people = &app.world().resource::<OrdersView>().people;
    let happy: Vec<_> = people.iter().filter(|person| person.happy).map(|p| &p.name).collect();
    assert_eq!(happy, [&order.customer().unwrap().name]);
}

#[test]
fn the_customer_looks_at_the_work_and_talks() {
    let mut app = game_with_customers();
    app.init_resource::<Heard>().add_systems(
        Last,
        |mut new: MessageReader<CustomerSays>, mut all: ResMut<Heard>| {
            all.0.extend(new.read().map(|line| (line.text.clone(), line.happy)));
        },
    );
    let card = |app: &App| app.world().resource::<CustomerView>().clone();
    assert!(!card(&app).on);
    let id = find(&mut app, |order| {
        key_fob_with_free_leather(order) && matches!(order.goal, Some(Goal::Row(_)))
    });
    make_order(&mut app, &id);
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    let order = save(&app).shop().chosen_order().unwrap().clone();
    let Some(Goal::Row(all)) = order.goal else { panic!() };
    let customer = order.customer().unwrap();
    let first = card(&app);
    assert_eq!((&first.name, first.done, first.all, first.met), (&customer.name, 0, all, false));
    assert!(first.on && first.face.is_some());
    assert_eq!(app.world().resource::<Heard>().0, [(customer.lines.hello.clone(), false)]);
    let last = work(&app).job().steps().last().unwrap().id.clone();
    play(&mut app, &last, Player::PERFECT);
    assert!(app.world().resource::<LiveScore>().run.best_combo >= all);
    assert!(card(&app).met && card(&app).done == all);
    let heard = &app.world().resource::<Heard>().0;
    assert_eq!(heard.iter().filter(|line| line.0 == customer.lines.happy).count(), 1, "{heard:?}");
    play(&mut app, "end", Player::PERFECT);
    assert!(!card(&app).on);
}

#[derive(Resource, Default)]
struct Heard(Vec<(String, bool)>);

#[test]
fn one_click_starts_an_order_when_the_leather_is_ready() {
    let mut app = game_with_customers();
    app.world_mut().resource_mut::<Stages>().quick = true;
    let id = find(&mut app, key_fob_with_free_leather);
    go(&mut app, Place::Orders);
    assert!(slips(&app).iter().find(|slip| slip.id == id).unwrap().starts);
    super::progress::click(&mut app, Do::Send(UiAction::MakeOrder(id.clone())));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !app.world().contains_resource::<Bench>() {
        assert!(std::time::Instant::now() < end, "the work does not start");
        app.update();
    }
    settle(&mut app);
    assert_eq!((place(&app), work(&app).item()), (Place::Bench, "key_fob"));
    assert_eq!(save(&app).shop().chosen_order().unwrap().id.to_string(), id);
}
