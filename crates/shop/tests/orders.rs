//! The orders of the customers.

mod common;

use std::collections::BTreeSet;

use common::*;
use leather_data::ColorUse;
use shop::*;

/// Refuses orders until the list has one that `wanted` accepts.
fn find_order(shop: &mut Shop, c: &Catalog, wanted: impl Fn(&Order) -> bool) -> Order {
    for count in 0..2000 {
        if let Some(order) = shop.orders().iter().find(|order| wanted(order)) {
            return order.clone();
        }
        // Each of them in turn: two open orders are never for the same item.
        let order = shop.orders()[count % shop.orders().len()].id;
        shop.act(c, ShopAction::RefuseOrder { order }).unwrap();
    }
    panic!("this order never comes");
}

/// A shop where the player made two good items of each tier before this one.
fn shop_at_tier(c: &Catalog, tier: u8, seed: u64) -> Shop {
    let mut save = SaveGame::new(c, seed);
    for tier in 1..tier {
        let item = c.facts().items.iter().find(|(_, item)| item.tier == tier).unwrap().0;
        for _ in 0..2 {
            save.add_old_item(c, item, "veg_tan", parts(80), Details::default(), "text".into());
        }
    }
    assert_eq!(save.shop().open_tier(), tier);
    save.shop().clone()
}

fn is_easy(shop: &Shop, c: &Catalog, order: &Order) -> bool {
    let mut leathers = c.facts().items[&order.item].leathers.keys();
    leathers.any(|leather| {
        order.leather().is_none_or(|wish| wish == leather)
            && shop.check_start(c, &order.item, leather).is_ok()
    })
}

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
fn orders_are_for_open_items_and_one_can_always_start() {
    let c = catalog();
    for tier in 1..=LAST_TIER {
        for seed in 0..20 {
            let mut shop = shop_at_tier(&c, tier, seed);
            for turn in 0..30 {
                let orders = shop.orders().to_vec();
                assert_eq!(orders.len(), c.prices().orders.open);
                assert!(orders.iter().any(|order| is_easy(&shop, &c, order)), "{orders:?}");
                let people: BTreeSet<_> = orders.iter().map(|order| &order.customer).collect();
                let items: BTreeSet<_> = orders.iter().map(|order| &order.item).collect();
                assert_eq!((people.len(), items.len()), (orders.len(), orders.len()));
                for order in &orders {
                    let item = &c.facts().items[&order.item];
                    assert!(item.tier <= tier && (1..=3).contains(&order.wishes.len()));
                    for (leather, needs) in &item.leathers {
                        // The customer names the leather, or all leathers can have the work.
                        let suits = order.leather().is_none_or(|wish| wish == leather);
                        for wish in order.wishes.iter().filter(|_| suits) {
                            let possible = match wish {
                                Wish::Letters(_) => needs.letters,
                                Wish::Part(part) => needs.parts.contains(part),
                                Wish::Color(what, _) => needs.colors.contains(what),
                                Wish::Design(id) => needs.designs.contains(id),
                                Wish::Leather(_) | Wish::Grade(_) => true,
                            };
                            assert!(possible, "{order:?} in {leather}");
                        }
                    }
                    if let Some(leather) = order.leather() {
                        assert!(item.leathers.contains_key(leather), "{order:?}");
                        assert!(c.facts().leathers[leather] <= tier, "{order:?}");
                    }
                }
                let order = orders[turn % orders.len()].id;
                shop.act(&c, ShopAction::RefuseOrder { order }).unwrap();
            }
        }
    }
}

#[test]
fn a_refusal_costs_nothing_and_changes_only_that_order() {
    let c = catalog();
    let mut shop = Shop::new(&c, 5);
    let before = shop.orders().to_vec();
    shop.act(&c, ShopAction::ChooseOrder { order: Some(before[1].id) }).unwrap();
    assert_eq!(shop.chosen_order(), Some(&before[1]));
    let event = shop.act(&c, ShopAction::RefuseOrder { order: before[1].id });
    assert_eq!(event, Ok(ShopEvent::OrderRefused { order: before[1].id }));
    let after = shop.orders();
    assert_eq!((&after[0], &after[2]), (&before[0], &before[2]));
    assert_ne!((&after[1].item, &after[1].customer), (&before[1].item, &before[1].customer));
    assert_eq!((shop.coins(), shop.chosen_order()), (50, None));
    let refused = shop.act(&c, ShopAction::RefuseOrder { order: before[1].id });
    assert_eq!(refused, Err(ShopError::NoOrder));
    let chosen = shop.act(&c, ShopAction::ChooseOrder { order: Some(before[1].id) });
    assert_eq!(chosen, Err(ShopError::NoOrder));
}

#[test]
fn a_customer_pays_more_for_each_wish_and_never_less_than_the_shop() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 4);
    let letters = Details { letters: Some("AB".into()), ..Details::default() };
    let made = save.add_old_item(&c, "key_fob", "veg_tan", parts(80), letters, "text".into());
    let mut shop = save.shop().clone();
    let price = shop.offer(&c, made).unwrap();
    let mut prices = BTreeSet::new();
    for _ in 0..200 {
        let order = find_order(&mut shop, &c, |order| order.item == "key_fob");
        let offer = shop.order_offer(&c, order.id, made).unwrap();
        for (wish, met) in order.wishes.iter().zip(&offer.met) {
            let expected = match wish {
                Wish::Leather(leather) => leather == "veg_tan",
                // The letters are not the letters of this customer. The leather is standard.
                Wish::Letters(_) | Wish::Grade(_) | Wish::Color(..) | Wish::Design(_) => false,
                Wish::Part(_) => true,
            };
            assert_eq!(*met, expected, "{wish:?}");
        }
        assert!(offer.price >= price);
        assert_eq!(offer.price == price, offer.met.iter().all(|met| !met), "{offer:?}");
        prices.insert(offer.price);
        shop.act(&c, ShopAction::RefuseOrder { order: order.id }).unwrap();
    }
    assert!(prices.len() > 2, "{prices:?}");
}

#[test]
fn the_letters_of_the_customer_count() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 4);
    let made =
        save.add_old_item(&c, "key_fob", "veg_tan", parts(80), Details::default(), "".into());
    let mut shop = save.shop().clone();
    let has_letters = |order: &Order| order.item == "key_fob" && order.letters().is_some();
    let order = find_order(&mut shop, &c, has_letters);
    let letters = order.customer().unwrap().letters.clone();
    assert_eq!(order.letters(), Some(letters.as_str()));
    let without = shop.order_offer(&c, order.id, made).unwrap().price;
    shop.act(&c, start("key_fob", "veg_tan")).unwrap();
    shop.act(&c, use_leather(shop.scrap().id, square(0.0, 0.0, 20.0))).unwrap();
    let details = Details { letters: Some(letters), ..Details::default() };
    let done = ShopAction::Finish { mode: Mode::Shop, parts: parts(80), details };
    let ShopEvent::Finished { made, .. } = shop.act(&c, done).unwrap() else { panic!() };
    let with = shop.order_offer(&c, order.id, made).unwrap();
    // Scrap has a lower price, but the letters pay for it.
    assert!(with.met.contains(&true) && with.price + 2 > without, "{with:?} {without}");
}

#[test]
fn a_colour_counts_only_on_the_correct_work() {
    let c = catalog();
    let wants_metal =
        |order: &Order| order.item == "key_fob" && order.color(ColorUse::Metal).is_some();
    let price = |what: Option<ColorUse>| {
        let mut shop = Shop::new(&c, 4);
        let order = find_order(&mut shop, &c, wants_metal);
        let id = order.color(ColorUse::Metal).unwrap().to_owned();
        let mut save = SaveGame::new(&c, 4);
        let colors = what.map(|what| (what, id)).into_iter().collect();
        let details = Details { colors, ..Details::default() };
        let made = save.add_old_item(&c, "key_fob", "veg_tan", parts(80), details, "".into());
        let mut shop = save.shop().clone();
        assert_eq!(find_order(&mut shop, &c, wants_metal), order);
        shop.order_offer(&c, order.id, made).unwrap().price
    };
    let none = price(None);
    assert!(price(Some(ColorUse::Metal)) > none);
    assert_eq!(price(Some(ColorUse::Thread)), none);
}

#[test]
fn a_customer_pays_for_the_correct_design() {
    let c = catalog();
    let wants_design = |order: &Order| order.item == "coaster" && order.design().is_some();
    let price = |design: Option<&str>| {
        let mut save = SaveGame::new(&c, 4);
        let designs = design.map(String::from).into_iter().collect();
        let details = Details { designs, ..Details::default() };
        let made = save.add_old_item(&c, "coaster", "veg_tan", parts(80), details, "".into());
        let mut shop = save.shop().clone();
        let order = find_order(&mut shop, &c, wants_design);
        (order.design().unwrap().to_owned(), shop.order_offer(&c, order.id, made).unwrap().price)
    };
    let (wanted, none) = price(None);
    assert!(price(Some(&wanted)).1 > none);
    let other = leather_data::DESIGNS.iter().find(|design| design.id != wanted).unwrap();
    assert_eq!(price(Some(other.id)).1, none);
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
fn a_delivery_pays_once_and_a_new_order_comes() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 4);
    let mut made_items = Vec::new();
    for item in ["key_fob", "key_fob", "card_holder"] {
        let text = "records".into();
        made_items.push(save.add_old_item(
            &c,
            item,
            "veg_tan",
            parts(90),
            Details::default(),
            text,
        ));
    }
    let mut order = None;
    while order.is_none() {
        order = save.shop().orders().iter().find(|order| order.item == "key_fob").cloned();
        let first = save.shop().orders()[0].id;
        if order.is_none() {
            save.act(&c, ShopAction::RefuseOrder { order: first }).unwrap();
        }
    }
    let order = order.unwrap();
    let [first, second, other] = made_items[..] else { panic!() };
    save.act(&c, ShopAction::ChooseOrder { order: Some(order.id) }).unwrap();
    let deliver = |made| ShopAction::Deliver { order: order.id, made };
    let before = save.clone();
    assert_eq!(save.act(&c, deliver(other)), Err(ShopError::OtherItem));
    assert_eq!(save.act(&c, deliver(99)), Err(ShopError::NoItem));
    assert_eq!(save, before);

    let OrderOffer { price, met } = save.shop().order_offer(&c, order.id, first).unwrap();
    let all_met = !met.contains(&false);
    let event = save.act(&c, deliver(first));
    assert_eq!(event, Ok(ShopEvent::Delivered { order: order.id, made: first, price, all_met }));
    let shop = save.shop();
    assert_eq!((shop.coins(), shop.chosen_order()), (50 + price, None));
    let made = &shop.made()[0];
    assert_eq!((made.sold_for, made.customer.as_ref()), (Some(price), Some(&order.customer)));
    assert_eq!(save.part(&item_part(first)), None, "the records go away, as after a sale");
    assert!(shop.orders().len() == 3 && shop.orders().iter().all(|open| open.id != order.id));
    assert_eq!(save.act(&c, deliver(second)), Err(ShopError::NoOrder));
    let again = ShopAction::Deliver { order: save.shop().orders()[0].id, made: first };
    assert_eq!(save.act(&c, again), Err(ShopError::AlreadySold));
}

#[test]
fn skill_changes_the_price_more_than_all_wishes() {
    let c = catalog();
    let o = &c.prices().orders;
    // An order has three wishes or less.
    let mut bonuses = [
        o.leather_bonus,
        o.letters_bonus,
        o.grade_bonus,
        o.part_bonus,
        o.color_bonus,
        o.design_bonus,
    ];
    bonuses.sort_by(|a, b| b.total_cmp(a));
    let most: f32 = 1.0 + bonuses[..3].iter().sum::<f32>();
    let curve = &c.prices().quality_factor;
    let skill = factor_at(curve, 95) / factor_at(curve, 50);
    assert!(most < skill, "{most} {skill}");
}

#[test]
fn the_orders_stay_in_the_save() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 9);
    let order = save.shop().orders()[2].id;
    save.act(&c, ShopAction::ChooseOrder { order: Some(order) }).unwrap();
    let mut loaded = SaveGame::import(&c, &save.export()).unwrap();
    assert_eq!(loaded.shop(), save.shop());
    // The next order is also the same.
    for save in [&mut save, &mut loaded] {
        save.act(&c, ShopAction::RefuseOrder { order }).unwrap();
    }
    assert_eq!(loaded.shop(), save.shop());
}

#[test]
fn an_order_that_the_data_does_not_know_is_replaced() {
    let c = catalog();
    let save = SaveGame::new(&c, 9);
    let customer = save.shop().orders()[0].customer.clone();
    let text = save.export().replace(&format!("\"customer\":\"{customer}\""), "\"customer\":\"x\"");
    let loaded = SaveGame::import(&c, &text).unwrap();
    assert_eq!(loaded.shop().orders().len(), 3);
    assert!(loaded.shop().orders().iter().all(|order| order.customer().is_some()));
}
