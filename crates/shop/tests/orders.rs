//! The orders of the customers, and the levels of the workshop.

mod common;

use std::collections::BTreeSet;

use common::*;
use leather_data::ColorUse;
use shop::*;

#[test]
fn customers_are_complete() {
    let c = catalog();
    let mut ids = BTreeSet::new();
    for customer in &customers().customers {
        assert!(ids.insert(&customer.id), "{} is there two times", customer.id);
        assert!(!customer.name.is_empty() && !customer.work.is_empty());
        let letters = &customer.letters;
        assert!((1..=3).contains(&letters.len()), "{letters}");
        assert!(letters.chars().all(|c| c.is_ascii_uppercase()), "{letters}");
    }
    for item in c.facts().items.keys() {
        assert!(!customers().reason(item, 1).is_empty());
    }
}

#[test]
fn a_new_player_has_one_small_order_and_then_three_customers_come() {
    let c = catalog();
    let mut shop = Shop::new(&c, 5);
    let [first] = shop.orders() else { panic!("{:?}", shop.orders()) };
    let first = first.clone();
    assert_eq!((&*first.customer, &*first.item, &*first.leather), ("rosa", "key_fob", "veg_tan"));
    assert!(first.wishes.is_empty() && first.effort == Effort::Easy);
    assert_eq!(shop.act(&c, ShopAction::AddCustomer), Err(ShopError::NoPlace), "nobody disturbs");
    play_order(&mut shop, &c, &first, 50, Details::default());
    assert_eq!(shop.waiting().count(), 3);
    assert!(shop.orders().iter().all(|order| order.item != "key_fob" && order.customer != "rosa"));
}

#[test]
fn the_customers_suit_the_level_of_the_workshop() {
    let c = catalog();
    let mut wishes = [0; 3];
    for level in 1..=c.last_level() {
        for seed in 0..12 {
            let mut shop = shop_at_level(&c, level, seed);
            for turn in 0..12 {
                let orders = shop.orders().to_vec();
                assert_eq!(orders.len(), c.prices().orders.places(shop.level()));
                let can_start = |order: &&Order| {
                    tools_cost(&shop, &c, order) == 0 && order.effort == Effort::Easy
                };
                assert!(orders.iter().any(|order| can_start(&order)), "{orders:?}");
                let is_hard = |order: &Order| order.effort == Effort::Hard;
                assert_eq!(orders.iter().any(is_hard), shop.level() > 1, "{orders:?}");
                let people: BTreeSet<_> = orders.iter().map(|order| &order.customer).collect();
                let items: BTreeSet<_> = orders.iter().map(|order| &order.item).collect();
                assert_eq!((people.len(), items.len()), (orders.len(), orders.len()));
                for order in &orders {
                    let item = &c.facts().items[&order.item];
                    assert!(c.item_level(&order.item) <= Some(shop.level()), "{order:?}");
                    assert!(c.facts().leathers[&order.leather] <= shop.open_tier(&c), "{order:?}");
                    let needs = &item.leathers[&order.leather];
                    wishes[order.wishes.len()] += 1;
                    assert!(order.effort != Effort::Easy || order.wishes.is_empty());
                    for wish in &order.wishes {
                        let possible = match wish {
                            Wish::Letters(_) => needs.letters,
                            Wish::Part(part) => needs.parts.contains(part),
                            Wish::Design(id) | Wish::Goal(Goal::Riddle(Answer::Design(id))) => {
                                needs.designs.contains(id)
                            }
                            Wish::Color(what, _)
                            | Wish::Goal(
                                Goal::Surprise(what) | Goal::Riddle(Answer::Color(what, _)),
                            ) => needs.colors.contains(what),
                            Wish::Goal(Goal::Clean(work)) => needs.clean.contains(work),
                            Wish::Goal(Goal::Row(count) | Goal::Perfect(count)) => {
                                let beats = craft::beats_of(&order.item, &order.leather);
                                (15..=250).contains(count) && count * 2 <= beats
                            }
                        };
                        assert!(possible, "{order:?}");
                    }
                }
                let ready: Vec<_> =
                    orders.iter().filter(|o| tools_cost(&shop, &c, o) == 0).collect();
                play_order(&mut shop, &c, ready[turn % ready.len()], 70, Details::default());
            }
        }
    }
    assert!(wishes.iter().all(|count| *count > 300), "{wishes:?}");
}

#[test]
fn all_kinds_of_wishes_come_and_work_that_meets_them_gets_three_stars() {
    let c = catalog();
    let mut kinds = BTreeSet::new();
    for seed in 0..40 {
        for order in shop_at_level(&c, 12, seed).orders() {
            let mut shop = rich(&shop_at_level(&c, 12, seed), &c);
            buy_tools(&mut shop, &c, order);
            for wish in &order.wishes {
                kinds.insert(match wish {
                    Wish::Goal(goal) => format!("{:?}", goal.kind()),
                    other => format!("{other:?}").split('(').next().unwrap().to_owned(),
                });
            }
            let mut none = shop.clone();
            let event = play_order(&mut shop, &c, order, 90, all_wishes(order));
            let ShopEvent::Delivered { stars: 3, price, met, .. } = event else {
                panic!("{order:?} {event:?}")
            };
            assert!(price == order.price && met.iter().all(|met| *met), "{order:?}");
            // The score of 90 meets the wish for a part.
            let missed = order.wishes.iter().filter(|w| !matches!(w, Wish::Part(_))).count();
            let event = play_order(&mut none, &c, order, 90, Details::default());
            let ShopEvent::Delivered { stars, price, .. } = event else { panic!() };
            assert_eq!(usize::from(stars), 3 - missed, "{order:?}");
            assert_eq!(price < order.price, missed > 0);
        }
    }
    let all = "Clean Color Design Letters Part Perfect Riddle Row Surprise";
    assert_eq!(kinds.into_iter().collect::<Vec<_>>().join(" "), all);
}

fn rich(shop: &Shop, c: &Catalog) -> Shop {
    let mut shop = shop.clone();
    shop.act(c, ShopAction::TakeGift(Gift::Coins(5000))).unwrap();
    shop
}

#[test]
fn the_quality_gives_the_stars_and_the_coins() {
    let c = catalog();
    let orders = &c.prices().orders;
    let stars = |quality| orders.stars(quality, 0);
    assert_eq!([0, 59, 60, 79, 80, 100].map(stars), [1, 1, 2, 2, 3, 3]);
    assert_eq!(
        [(100, 1), (100, 2), (70, 1), (0, 2)].map(|(q, m)| orders.stars(q, m)),
        [2, 1, 1, 1]
    );
    assert_eq!([1, 2, 3].map(|stars| orders.pay(100, stars)), [50, 75, 100]);
    let price = |effort| c.order_price("card_holder", "veg_tan", effort).unwrap();
    assert!(
        price(Effort::Easy) < price(Effort::Normal) && price(Effort::Normal) < price(Effort::Hard)
    );
}

#[test]
fn an_order_uses_the_leather_of_the_customer_and_goes_to_the_customer() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 4);
    let order = save.shop().orders()[0].clone();
    let scrap = save.shop().scrap().clone();
    save.act(&c, ShopAction::StartOrder { order: order.id }).unwrap();
    assert_eq!(save.shop().order_on_bench(), Some(&order));
    assert_eq!(save.shop().waiting().count(), 0);
    let busy = save.act(&c, ShopAction::StartOrder { order: order.id });
    assert_eq!(busy, Err(ShopError::BenchFull));
    let other = save.act(&c, use_leather(scrap.id, square(0.0, 0.0, 20.0)));
    assert_eq!(other, Err(ShopError::NoSheet), "the leather of the player stays");
    let sheet = save.shop().job_sheets(Mode::Shop).next().unwrap().clone();
    assert_eq!((&*sheet.leather, sheet.grade), ("veg_tan", Grade::Select));
    // The save keeps the sheet.
    save = SaveGame::import(&c, &save.export()).unwrap();
    save.act(&c, use_leather(sheet.id, square(0.0, 0.0, 20.0))).unwrap();
    save.set_part(work_part(Mode::Shop), "records".into());
    let ShopEvent::Finished { made, .. } = save.act(&c, finish(85)).unwrap() else { panic!() };
    assert_eq!(save.part(&item_part(made)), Some("records"));
    assert_eq!(save.act(&c, ShopAction::Deliver { order: 99, made }), Err(ShopError::NoOrder));
    let event = save.act(&c, ShopAction::Deliver { order: order.id, made }).unwrap();
    let price = order.price;
    let expected = ShopEvent::Delivered {
        order: order.id,
        made,
        price,
        stars: 3,
        met: vec![],
        is_first: true,
        new_level: Some(2),
    };
    assert_eq!(event, expected);
    let shop = save.shop();
    assert_eq!((shop.coins(), shop.scrap()), (50 + price, &scrap));
    let item = &shop.made()[0];
    assert_eq!((item.sold_for, item.stars, item.happy), (Some(price), 3, true));
    assert_eq!(item.customer.as_ref(), Some(&order.customer));
    assert_eq!(shop.happy_customers().into_iter().collect::<Vec<_>>(), ["rosa"]);
    assert_eq!(save.part(&item_part(made)), None, "the records go away, as after a sale");
    assert!(save.shop().orders().iter().all(|open| open.id != order.id));
}

#[test]
fn an_order_that_the_player_stops_comes_back() {
    let c = catalog();
    let mut shop = shop_at_level(&c, 1, 3);
    let order = shop.orders()[0].clone();
    shop.act(&c, ShopAction::StartOrder { order: order.id }).unwrap();
    let sheet = shop.job_sheets(Mode::Shop).next().unwrap().id;
    shop.act(&c, use_leather(sheet, square(0.0, 0.0, 20.0))).unwrap();
    shop.act(&c, ShopAction::GiveUp { mode: Mode::Shop }).unwrap();
    assert_eq!((shop.orders()[0].clone(), shop.waiting().count()), (order.clone(), 3));
    play_order(&mut shop, &c, &order, 60, Details::default());
}

#[test]
fn a_customer_comes_during_the_work_and_one_leaves_after_three_orders() {
    let c = catalog();
    let mut shop = shop_at_level(&c, 3, 8);
    assert_eq!(shop.act(&c, ShopAction::AddCustomer), Err(ShopError::NoPlace));
    let mut seen = BTreeSet::new();
    for _ in 0..20 {
        let order = shop.orders().iter().find(|o| tools_cost(&shop, &c, o) == 0).unwrap().clone();
        let before = shop.orders().to_vec();
        shop.act(&c, ShopAction::StartOrder { order: order.id }).unwrap();
        let event = shop.act(&c, ShopAction::AddCustomer).unwrap();
        let ShopEvent::CustomerCame { order: new } = event else { panic!("{event:?}") };
        assert_eq!(shop.act(&c, ShopAction::AddCustomer), Err(ShopError::NoPlace));
        let waiting: Vec<u32> = shop.waiting().map(|order| order.id).collect();
        assert!(waiting.contains(&new) && !waiting.contains(&order.id));
        shop.act(&c, ShopAction::GiveUp { mode: Mode::Shop }).unwrap();
        play_order(&mut shop, &c, &order, 30, Details::default());
        for old in before.iter().filter(|old| old.id != order.id) {
            let now = shop.orders().iter().find(|now| now.id == old.id);
            assert_eq!(now.map_or(0, |now| now.stay), old.stay - 1, "{old:?}");
            if now.is_none() {
                seen.insert(old.id);
            }
        }
        assert_eq!(shop.orders().len(), c.prices().orders.places(shop.level()));
    }
    assert!(!seen.is_empty(), "some customers left");
}

#[test]
fn hard_orders_fill_the_level_faster_and_a_new_level_brings_new_items() {
    let c = catalog();
    let mut shop = shop_at_level(&c, 2, 1);
    assert_eq!(shop.level_stars(&c), Some((0, 8)));
    let order = shop.orders().iter().find(|order| order.effort == Effort::Hard).unwrap().clone();
    buy_tools(&mut shop, &c, &order);
    let event = play_order(&mut shop, &c, &order, 90, all_wishes(&order));
    // Three stars count three times. The level needs eight.
    let ShopEvent::Delivered { stars: 3, new_level: Some(3), .. } = event else {
        panic!("{event:?}")
    };
    assert_eq!((shop.level(), shop.level_stars(&c)), (3, Some((1, 12))));
    let last = shop_at_level(&c, c.last_level(), 1);
    assert_eq!(last.level_stars(&c), None);
    for level in 1..=c.last_level() {
        assert!(!c.prices().levels[usize::from(level) - 1].items.is_empty());
        assert_eq!(c.tier_at(level), level.div_ceil(2), "two levels for each group");
    }
    assert_eq!(c.item_level("jacket"), Some(12));
}

#[test]
fn the_player_meets_all_customers() {
    let c = catalog();
    let count = customers().customers.len();
    let first = c.prices().orders.people;
    assert!(first + usize::from(c.last_level()) > count, "the last levels have all of them");
    let mut met = BTreeSet::new();
    for seed in 0..30 {
        for order in shop_at_level(&c, 12, seed).orders() {
            met.insert(order.customer.clone());
        }
        for order in shop_at_level(&c, 1, seed).orders() {
            assert!(customers().index(&order.customer).unwrap() < first);
        }
    }
    assert_eq!(met.len(), count);
}

#[test]
fn only_leather_that_keeps_a_design_has_designs() {
    let c = catalog();
    let coaster = &c.facts().items["coaster"].leathers;
    assert!(coaster["veg_tan"].designs.contains(&"star".to_owned()));
    for (item, facts) in &c.facts().items {
        for (leather, needs) in &facts.leathers {
            let leather = leather_data::catalog().leather(leather).unwrap();
            let can_carve = leather.stamp == leather_data::Stamp::Yes;
            assert!(needs.designs.is_empty() || can_carve, "{item} in {}", leather.id);
        }
    }
}

#[test]
fn the_orders_stay_in_the_save() {
    let c = catalog();
    let text = {
        let shop = shop_at_level(&c, 6, 9);
        let mut file: serde_json::Value =
            serde_json::from_str(&SaveGame::new(&c, 9).export()).unwrap();
        file["shop"] = serde_json::to_value(&shop).unwrap();
        file.to_string()
    };
    let mut save = SaveGame::import(&c, &text).unwrap();
    let mut loaded = SaveGame::import(&c, &save.export()).unwrap();
    assert_eq!(loaded.shop(), save.shop());
    // The next customer is also the same.
    let order = save.shop().orders().iter().find(|o| tools_cost(save.shop(), &c, o) == 0);
    let order = order.unwrap().id;
    for save in [&mut save, &mut loaded] {
        save.act(&c, ShopAction::StartOrder { order }).unwrap();
        save.act(&c, ShopAction::AddCustomer).unwrap();
    }
    assert_eq!(loaded.shop(), save.shop());
}

#[test]
fn an_order_that_the_data_does_not_know_is_replaced() {
    let c = catalog();
    let mut file: serde_json::Value = serde_json::from_str(&SaveGame::new(&c, 9).export()).unwrap();
    file["shop"] = serde_json::to_value(shop_at_level(&c, 2, 9)).unwrap();
    file["shop"]["orders"]["open"][0]["customer"] = "x".into();
    // An order of the version with a list of levels.
    file["shop"]["orders"]["open"][1] = serde_json::json!({
        "id": 7, "customer": "rosa", "item": "key_fob", "goal": { "row": 20 },
        "wishes": [{ "leather": "pull_up" }, { "grade": "select" }]
    });
    let loaded = SaveGame::import(&c, &file.to_string()).unwrap();
    assert_eq!(loaded.shop().orders().len(), 3);
    assert!(loaded.shop().orders().iter().all(|order| order.customer().is_some()));
}

/// All that was open in an old save stays open.
#[test]
fn an_old_save_gets_a_level() {
    let c = catalog();
    let old = |tier: u8, items: &[&str]| {
        let mut save = SaveGame::new(&c, 2);
        for item in items {
            let text = "text".into();
            save.add_old_item(&c, item, "veg_tan", parts(70), Details::default(), text);
        }
        let mut file: serde_json::Value = serde_json::from_str(&save.export()).unwrap();
        let shop = file["shop"].as_object_mut().unwrap();
        shop.remove("level");
        shop.remove("stars");
        shop.remove("orders");
        shop.insert("open_tier".into(), tier.into());
        SaveGame::import(&c, &file.to_string()).unwrap().shop().clone()
    };
    assert_eq!([1, 2, 3, 4, 5, 6].map(|tier| old(tier, &[]).level()), [1, 3, 5, 7, 9, 11]);
    let shop = old(2, &["key_fob", "glasses_case"]);
    assert_eq!((shop.level(), shop.orders().len()), (4, 3));
    assert!(shop.coins() == 50 && shop.made().len() == 2);
    // The level does not fall at the next load.
    let again: Shop = serde_json::from_value(serde_json::to_value(&shop).unwrap()).unwrap();
    assert_eq!(again, shop);
}

#[test]
fn the_usual_colour_is_not_a_surprise() {
    let usual = leather_data::catalog().colors_for(ColorUse::Thread)[0].id.clone();
    let details =
        Details { colors: [(ColorUse::Thread, usual)].into_iter().collect(), ..Details::default() };
    assert!(!Goal::Surprise(ColorUse::Thread).is_met(&details));
}

#[test]
fn each_colour_and_design_has_a_riddle_that_does_not_tell_the_answer() {
    let mut texts = BTreeSet::new();
    let mut check = |answer: Answer, name: &str| {
        let text = customers().riddle(&answer).unwrap_or_else(|| panic!("no riddle: {answer:?}"));
        assert!(text.len() <= 40 && texts.insert(text), "{text}");
        let says = |word: &str| text.to_lowercase().contains(&word.to_lowercase());
        assert!(!name.split(' ').any(says), "{text} tells {name}");
    };
    let mut ids = BTreeSet::new();
    for what in ColorUse::ALL {
        for color in leather_data::catalog().colors_for(what).iter().skip(1) {
            if ids.insert(&color.id) {
                check(Answer::Color(what, color.id.clone()), &color.name);
            }
        }
    }
    for design in &leather_data::DESIGNS {
        check(Answer::Design(design.id.into()), design.name);
    }
}

#[test]
fn customers_say_only_short_things() {
    for customer in &customers().customers {
        assert!(!customer.likes.is_empty());
        let Lines { hello, cheer, happy } = &customer.lines;
        for line in cheer.iter().chain([hello, happy]) {
            assert!((3..=42).contains(&line.len()), "{}: {line}", customer.name);
        }
    }
}

#[test]
fn each_player_reaches_the_last_level() {
    let c = catalog();
    let mut slower = usize::MAX;
    for quality in [0, 65, 85] {
        let runs: Vec<usize> =
            (0..8).map(|seed| play_to_level(&mut Shop::new(&c, seed), &c, 12, quality)).collect();
        let most = runs.iter().copied().max().unwrap();
        println!("quality {quality}: orders: {runs:?}");
        assert!(most < slower && most <= 80, "{runs:?}");
        slower = most;
    }
}
