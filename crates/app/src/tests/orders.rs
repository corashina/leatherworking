//! Plays the orders of the customers.

use craft::ecs::LiveScore;
use game_ui::guide::{CustomerCame, CustomerSays, CustomerView, LevelResult};
use game_ui::view::{Delivery, OrderView, OrdersView};
use leather_data::StepKind;
use shop::{Answer, CleanWork, Effort, Goal, Mode, Order, Wish};

use super::progress::{edit, full_game, reload_page};
use super::trade::{CAREFUL, coins, play, restart_shop, shop_game};
use super::*;

pub fn orders(app: &App) -> &OrdersView {
    app.world().resource::<OrdersView>()
}

/// A customer with this order comes into the workshop. Gives its id.
fn want(app: &mut App, item: &str, wishes: &[Wish]) -> String {
    let order = Order {
        id: 900,
        customer: "hugo".into(),
        item: item.into(),
        leather: "veg_tan".into(),
        effort: Effort::Easy,
        wishes: wishes.into(),
        price: 30,
        stay: 2,
    };
    let order = serde_json::to_value(order).unwrap();
    edit(app, |shop| {
        let open = shop["orders"]["open"].as_array_mut().unwrap();
        open.truncate(2);
        open.push(order.clone());
        // The first customer of a new player comes alone.
        shop["orders"]["last_id"] = 900.into();
    });
    assert!(orders(app).order("900").is_some());
    "900".into()
}

fn make_order(app: &mut App, id: &str) {
    go(app, Place::Choose);
    act(app, UiAction::MakeOrder(id.into()));
    assert_eq!((place(app), notice(app)), (Place::Bench, ""));
}

fn delivery(app: &App) -> Option<Delivery> {
    app.world().resource::<ResultView>().order.clone()
}

/// Makes this order. Gives the answer of the customer.
pub fn finish_order(app: &mut App, id: &str, player: Player) -> Delivery {
    make_order(app, id);
    play(app, "end", player);
    assert_eq!(place(app), Place::Result, "at {}: {}", step(app), notice(app));
    delivery(app).expect("the customer takes it")
}

#[test]
fn three_customers_wait_and_one_of_them_can_be_served_at_once() {
    let mut app = shop_game();
    let view = orders(&app).clone();
    assert_eq!((view.level, view.places), (1, 3));
    // The first customer is alone until the first item is ready.
    assert_eq!(view.orders.len(), 1);
    let first = &view.orders[0];
    assert_eq!((&*first.name, &*first.item), ("Rosa", "key_fob"));
    assert!(first.wishes.is_empty() && first.to_buy.is_none() && first.bust.is_some());
    let before = coins(&app);
    let done = finish_order(&mut app, &first.id, CAREFUL);
    assert_eq!((done.name.as_str(), done.wishes.len()), ("Rosa", 0));
    assert!(done.price > 0);
    // The first badges bring coins too.
    assert!(coins(&app) >= before + done.price);
    // The item goes with the customer.
    let shelf = app.world().resource::<Shelf>();
    assert!(shelf.items.is_empty());
    assert_eq!((&*shelf.sold[0].buyer, shelf.sold[0].price), ("Rosa", done.price));

    go(&mut app, Place::Choose);
    let view = orders(&app);
    assert_eq!(view.orders.len(), 3);
    assert!(view.orders.iter().any(|order| order.to_buy.is_none()));
    assert!(!app.world().contains_resource::<Bench>());
}

#[test]
fn the_item_has_the_letters_of_the_customer() {
    let mut app = shop_game();
    let id = want(&mut app, "key_fob", &[Wish::Letters("HM".into())]);
    let done = finish_order(&mut app, &id, CAREFUL);
    assert_eq!(done.wishes[0].met, Some(true), "{done:?}");
    assert!(done.wishes[0].text.contains("HM"));
}

#[test]
fn an_order_continues_after_a_restart_and_the_name_is_on_the_bench() {
    let mut app = shop_game();
    let id = want(&mut app, "key_fob", &[Wish::Letters("HM".into())]);
    make_order(&mut app, &id);
    play(&mut app, "cut", CAREFUL);
    let before = work(&app).clone();
    let mut app = restart_shop(app);
    assert_eq!(app.world().resource::<StepView>().item, "Key fob for Hugo");
    assert!(*work(&app) == before);
    go(&mut app, Place::Choose);
    let slip = orders(&app).order(&id).unwrap().clone();
    assert!(slip.started.is_some_and(|part| part > 0.0), "{slip:?}");
    make_order(&mut app, &id);
    assert!(*work(&app) == before, "the work is the same");
    // A different order says what the player loses.
    go(&mut app, Place::Choose);
    let other = orders(&app).orders.iter().find(|order| order.id != id).unwrap().clone();
    assert_eq!(other.replaces.as_deref(), Some("Key fob"));
    make_order(&mut app, &other.id);
    assert_eq!(save(&app).shop().order_on_bench().unwrap().id.to_string(), other.id);
    assert_eq!(orders(&app).order(&id).unwrap().started, None);
}

#[test]
fn start_over_keeps_the_order() {
    let mut app = shop_game();
    let id = want(&mut app, "key_fob", &[]);
    make_order(&mut app, &id);
    play(&mut app, "cut", CAREFUL);
    act(&mut app, UiAction::StartOver);
    assert_eq!((place(&app), step(&app), notice(&app)), (Place::Bench, "choose", ""));
    assert_eq!(app.world().resource::<StepView>().item, "Key fob for Hugo");
    play(&mut app, "end", CAREFUL);
    assert!(delivery(&app).is_some());
}

#[test]
fn the_bench_tells_the_colour_and_the_design() {
    let note = |app: &App| app.world().resource::<StepView>().note.clone().unwrap_or_default();
    let mut app = shop_game();
    let copper = Wish::Color(ColorUse::Metal, "copper".into());
    let id = want(&mut app, "key_fob", &[copper]);
    make_order(&mut app, &id);
    assert!(!note(&app).contains("wants"), "{}", note(&app));
    let metal = work(&app).job().steps().find(|s| s.action.kind() == StepKind::SetHardware);
    play(&mut app, &metal.unwrap().id, CAREFUL);
    assert!(note(&app).contains("Hugo wants copper metal."), "{}", note(&app));
    act(&mut app, UiAction::SelectColor("copper".into()));
    play(&mut app, "end", CAREFUL);
    assert_eq!(delivery(&app).unwrap().wishes[0].met, Some(true));

    let star = Wish::Design("star".into());
    let id = want(&mut app, "coaster", &[star]);
    make_order(&mut app, &id);
    play(&mut app, "decorate", CAREFUL);
    assert!(note(&app).contains("Hugo wants the star design."), "{}", note(&app));
    act(&mut app, UiAction::SelectDesign("star".into()));
    play(&mut app, "end", CAREFUL);
    assert_eq!(work(&app).decorations(), ["star"]);
    assert_eq!(delivery(&app).unwrap().wishes[0].met, Some(true));
}

#[test]
fn a_missed_wish_costs_one_star_and_some_coins() {
    let mut app = full_game();
    let id = want(&mut app, "key_fob", &[]);
    let happy = finish_order(&mut app, &id, Player::PERFECT);
    assert_eq!((happy.stars, happy.price), (3, 30));
    let gold = Wish::Color(ColorUse::Metal, "copper".into());
    let id = want(&mut app, "key_fob", &[gold]);
    let calm = finish_order(&mut app, &id, Player::PERFECT);
    assert_eq!((calm.stars, calm.wishes[0].met), (2, Some(false)));
    assert!(calm.price < 30);
    let result = app.world().resource::<LevelResult>();
    assert_eq!(result.order, [false]);
    assert_eq!(result.stars.iter().filter(|star| star.earned).count(), 2);
}

#[test]
fn practice_and_own_items_do_not_use_the_order() {
    let mut app = shop_game();
    let id = want(&mut app, "key_fob", &[Wish::Letters("HM".into())]);
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "veg_tan".into() });
    assert_eq!(app.world().resource::<StepView>().item, "Key fob (practice)");
    play(&mut app, "end", CAREFUL);
    assert_eq!(delivery(&app), None);

    go(&mut app, Place::Choose);
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    assert_eq!(app.world().resource::<StepView>().item, "Key fob");
    play(&mut app, "end", CAREFUL);
    assert_eq!((delivery(&app), work(&app).initials()), (None, "AB"));
    assert!(app.world().resource::<ResultView>().price.is_some(), "the player can sell it");
    assert!(save(&app).shop().orders().iter().any(|order| order.id.to_string() == id));
}

#[test]
fn make_it_buys_the_missing_tools() {
    let mut app = shop_game();
    edit(&mut app, |shop| (shop["level"], shop["coins"]) = (3.into(), 500.into()));
    let id = want(&mut app, "card_holder", &[]);
    let to_buy = orders(&app).order(&id).unwrap().to_buy.clone().unwrap();
    assert!(to_buy.can_pay && to_buy.text.contains("stitching chisel"), "{to_buy:?}");
    make_order(&mut app, &id);
    assert_eq!(coins(&app), 500 - to_buy.price);
    assert_eq!((work(&app).item(), work(&app).leather()), ("card_holder", "veg_tan"));
    play(&mut app, "end", CAREFUL);
    assert!(delivery(&app).is_some());

    // Without the coins, the card says how many are missing, and nothing is bought.
    let mut app = shop_game();
    edit(&mut app, |shop| (shop["level"], shop["coins"]) = (3.into(), 5.into()));
    let id = want(&mut app, "card_holder", &[]);
    let to_buy = orders(&app).order(&id).unwrap().to_buy.clone().unwrap();
    assert!(!to_buy.can_pay && to_buy.text.contains("more coins"), "{to_buy:?}");
    act(&mut app, UiAction::MakeOrder(id));
    assert_eq!((place(&app), coins(&app)), (Place::Choose, 5));
}

#[test]
fn without_the_shop_nobody_orders() {
    let mut app = game();
    assert!(orders(&app).orders.is_empty());
    start(&mut app, "key_fob", "veg_tan");
    assert_eq!(work(&app).initials(), "AB");
    assert!(!app.world().resource::<StepView>().item.contains(" for "));
    play_to(&mut app, "end");
    assert_eq!(delivery(&app), None);
}

#[test]
fn good_work_reaches_the_goals_of_skill_and_careless_work_does_not() {
    let careless = Player { error_mm: 1.9, tension: 1.5 };
    // Most work on a key fob is easy, so careless players also get a long row.
    for (goal, player, wanted) in [
        (Goal::Row(20), Player::PERFECT, true),
        (Goal::Perfect(10), Player::PERFECT, true),
        (Goal::Clean(CleanWork::Cut), Player::PERFECT, true),
        (Goal::Perfect(40), careless, false),
        (Goal::Clean(CleanWork::Cut), careless, false),
    ] {
        let mut app = full_game();
        let id = want(&mut app, "key_fob", &[Wish::Goal(goal.clone())]);
        let done = finish_order(&mut app, &id, player);
        assert_eq!(done.wishes[0].met, Some(wanted), "{goal:?} {player:?}");
        assert_eq!(app.world().resource::<LevelResult>().order, [wanted]);
    }
}

#[test]
fn a_riddle_and_a_surprise_are_solved_with_a_colour() {
    let riddle = Goal::Riddle(Answer::Color(ColorUse::Metal, "copper".into()));
    let surprise = Goal::Surprise(ColorUse::Metal);
    for (goal, color, wanted) in [
        (&riddle, Some("copper"), true),
        (&riddle, Some("old_brass"), false),
        (&surprise, Some("copper"), true),
        (&surprise, None, false),
    ] {
        let mut app = shop_game();
        let id = want(&mut app, "key_fob", &[Wish::Goal(goal.clone())]);
        make_order(&mut app, &id);
        let metal = work(&app).job().steps().find(|s| s.action.kind() == StepKind::SetHardware);
        play(&mut app, &metal.unwrap().id, CAREFUL);
        let note = app.world().resource::<StepView>().note.clone().unwrap_or_default();
        assert!(note.contains("Hugo"), "{note}");
        if let Some(color) = color {
            act(&mut app, UiAction::SelectColor(color.into()));
        }
        play(&mut app, "end", CAREFUL);
        assert_eq!(delivery(&app).unwrap().wishes[0].met, Some(wanted), "{goal:?} {color:?}");
    }
}

#[test]
fn a_customer_who_is_happy_for_the_first_time_brings_a_parcel() {
    let mut app = full_game();
    let sheets = save(&app).shop().sheets().len();
    let id = want(&mut app, "key_fob", &[]);
    let done = finish_order(&mut app, &id, Player::PERFECT);
    assert!(done.is_happy() && done.face.is_some());
    let happy_line = &shop::customers().get("hugo").unwrap().lines.happy;
    assert!(done.words.contains(happy_line), "{done:?}");
    let find = app.world().resource::<LevelResult>().finds[0].clone();
    assert_eq!(find.title, "From Hugo");
    assert_eq!(save(&app).shop().sheets().len(), sheets + 1, "{find:?}");
    // The second time, the customer remembers the player.
    let id = want(&mut app, "key_fob", &[]);
    assert!(orders(&app).order(&id).unwrap().reason.starts_with("Good to see you again!"));
    finish_order(&mut app, &id, Player::PERFECT);
    let finds = &app.world().resource::<LevelResult>().finds;
    assert!(finds.iter().all(|find| !find.title.starts_with("From")), "{finds:?}");
}

#[derive(Resource, Default)]
struct Heard(Vec<(String, bool)>);

#[test]
fn the_customer_looks_at_the_work_and_talks() {
    let mut app = shop_game();
    app.init_resource::<Heard>().add_systems(
        Last,
        |mut new: MessageReader<CustomerSays>, mut all: ResMut<Heard>| {
            all.0.extend(new.read().map(|line| (line.text.clone(), line.happy)));
        },
    );
    let card = |app: &App| app.world().resource::<CustomerView>().clone();
    assert!(!card(&app).on);
    let id = want(&mut app, "key_fob", &[Wish::Letters("HM".into()), Wish::Goal(Goal::Row(20))]);
    make_order(&mut app, &id);
    let first = card(&app);
    assert_eq!((&*first.name, first.done, first.all, first.met), ("Hugo", 0, 20, false));
    assert_eq!((first.wishes.len(), &*first.goal), (1, "20 in a row"));
    assert!(first.on && first.face.is_some());
    let lines = &shop::customers().get("hugo").unwrap().lines;
    assert_eq!(app.world().resource::<Heard>().0, [(lines.hello.clone(), false)]);
    let last = work(&app).job().steps().last().unwrap().id.clone();
    play(&mut app, &last, Player::PERFECT);
    assert!(app.world().resource::<LiveScore>().run.best_combo >= 20);
    assert!(card(&app).met && card(&app).done == 20);
    let heard = &app.world().resource::<Heard>().0;
    assert_eq!(heard.iter().filter(|line| line.0 == lines.happy).count(), 1, "{heard:?}");
    play(&mut app, "end", Player::PERFECT);
    assert!(!card(&app).on);
}

#[derive(Resource, Default)]
struct Bell(usize);

#[test]
fn a_new_customer_comes_one_time_during_the_work() {
    let mut app = full_game();
    app.init_resource::<Bell>().add_systems(
        Last,
        |mut new: MessageReader<CustomerCame>, mut bell: ResMut<Bell>| {
            bell.0 += new.read().count();
        },
    );
    let id = want(&mut app, "key_fob", &[]);
    assert_eq!(orders(&app).orders.len(), 3);
    make_order(&mut app, &id);
    play(&mut app, "cut", CAREFUL);
    assert_eq!(app.world().resource::<Bell>().0, 0);
    let last = work(&app).job().steps().last().unwrap().id.clone();
    play(&mut app, &last, CAREFUL);
    assert_eq!(app.world().resource::<Bell>().0, 1);
    go(&mut app, Place::Choose);
    let waiting = |app: &App| save(app).shop().waiting().count();
    assert_eq!(waiting(&app), 3);
    let is_new = |order: &&OrderView| order.is_new;
    assert_eq!(orders(&app).orders.iter().filter(is_new).count(), 1);
    // The same work does not bring a second one, also after a reload.
    reload_page(&mut app);
    make_order(&mut app, &id);
    play(&mut app, "end", CAREFUL);
    assert_eq!((app.world().resource::<Bell>().0, waiting(&app)), (1, 3));
}

/// The stars of the customers bring the workshop to a new level, also with weak work.
#[test]
fn orders_fill_the_level_of_the_workshop() {
    for (player, most) in [(CAREFUL, 2), (Player { error_mm: 2.5, tension: 1.8 }, 3)] {
        let mut app = full_game();
        for count in 1..=most {
            go(&mut app, Place::Choose);
            let id = orders(&app).orders.iter().find(|order| order.to_buy.is_none());
            let id = id.expect("one order can start").id.clone();
            finish_order(&mut app, &id, player);
            let result = app.world().resource::<LevelResult>();
            if let Some(new) = &result.new_level {
                assert_eq!((new.level, new.items.len()), (2, 2));
                assert_eq!(new.thing.as_deref(), Some("a small plant"));
                assert!(new.customer.is_some() && new.places.is_none());
                break;
            }
            assert!(count < most, "the level does not go up: {result:?}");
            assert!(result.goals[0].text.ends_with("for workshop 2"), "{:?}", result.goals);
        }
        go(&mut app, Place::Choose);
        assert_eq!((orders(&app).level, orders(&app).places), (2, 3));
        assert_eq!(save(&app).shop().job(Mode::Shop), None);
    }
}
