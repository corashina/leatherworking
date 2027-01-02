#![allow(dead_code)]

use leather_core::Point;
use shop::*;

pub fn facts() -> Facts {
    Facts::from_data(leather_data::catalog())
}

pub fn catalog() -> Catalog {
    Catalog::new(Prices::built_in(), facts()).unwrap()
}

/// All parts have the same score.
pub fn parts(score: u8) -> PartScores {
    let s = Some(score);
    PartScores { stitches: s, cuts: s, edges: s, holes: s, assembly: s, surface: s }
}

pub fn square(x: f32, y: f32, side: f32) -> Vec<Point> {
    [(x, y), (x + side, y), (x + side, y + side), (x, y + side)].map(|(x, y)| Point { x, y }).into()
}

pub fn start(item: &str, leather: &str) -> ShopAction {
    ShopAction::Start { item: item.into(), leather: leather.into() }
}

pub fn use_leather(sheet: u32, outline: Vec<Point>) -> ShopAction {
    ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines: vec![outline] }
}

pub fn finish(score: u8) -> ShopAction {
    ShopAction::Finish { mode: Mode::Shop, parts: parts(score), details: Details::default() }
}

/// Makes a key fob from free scrap. Gives its id.
pub fn make_key_fob(shop: &mut Shop, catalog: &Catalog, score: u8) -> u32 {
    shop.act(catalog, start("key_fob", "veg_tan")).unwrap();
    shop.act(catalog, ShopAction::NewFreeSheet { mode: Mode::Shop }).unwrap();
    let sheet = shop.scrap().id;
    let outlines = pack(pieces_mm(catalog, "key_fob", "veg_tan"), shop.scrap().size_mm).unwrap();
    for outlines in outlines {
        shop.act(catalog, ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines }).unwrap();
    }
    match shop.act(catalog, finish(score)).unwrap() {
        ShopEvent::Finished { made, .. } => made,
        other => panic!("{other:?}"),
    }
}

pub fn pieces_mm<'a>(catalog: &'a Catalog, item: &str, leather: &str) -> &'a [SizeMm] {
    &catalog.facts().items[item].leathers[leather].pieces_mm
}

/// A shop at this level of the workshop, with new customers. It has only the start tools.
pub fn shop_at_level(c: &Catalog, level: u8, seed: u64) -> Shop {
    let mut file: serde_json::Value =
        serde_json::from_str(&SaveGame::new(c, seed).export()).unwrap();
    file["shop"]["level"] = level.into();
    file["shop"]["orders"]["open"] = serde_json::json!([]);
    SaveGame::import(c, &file.to_string()).unwrap().shop().clone()
}

/// Buys the tools of an order that are missing. The coins must be enough.
pub fn buy_tools(shop: &mut Shop, c: &Catalog, order: &Order) {
    for tool in shop.missing_tools(c, &order.item, &order.leather) {
        shop.act(c, ShopAction::BuyTool { tool, level: ToolLevel::Basic }).unwrap();
    }
}

/// The coins for the tools of an order that are missing.
pub fn tools_cost(shop: &Shop, c: &Catalog, order: &Order) -> u32 {
    let missing = shop.missing_tools(c, &order.item, &order.leather);
    missing.iter().map(|tool| c.tool_cost(tool, ToolLevel::Basic).unwrap()).sum()
}

/// Makes the item of an order from the leather of the customer. Gives the id of the item.
pub fn make_order(shop: &mut Shop, c: &Catalog, order: &Order, score: u8, details: Details) -> u32 {
    assert_eq!(
        shop.act(c, ShopAction::StartOrder { order: order.id }),
        Ok(ShopEvent::OrderStarted { order: order.id })
    );
    let sheets: Vec<_> = shop.job_sheets(Mode::Shop).cloned().collect();
    let layout = pack(pieces_mm(c, &order.item, &order.leather), sheets[0].size_mm).unwrap();
    assert_eq!(layout.len(), sheets.len(), "the customer brings enough leather");
    for (sheet, outlines) in sheets.iter().zip(layout) {
        let sheet = sheet.id;
        shop.act(c, ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines }).unwrap();
    }
    let done = ShopAction::Finish { mode: Mode::Shop, parts: parts(score), details };
    match shop.act(c, done).unwrap() {
        ShopEvent::Finished { made, order: for_order, .. } => {
            assert_eq!(for_order, Some(order.id));
            made
        }
        other => panic!("{other:?}"),
    }
}

/// Makes the order and gives it to the customer.
pub fn play_order(
    shop: &mut Shop,
    c: &Catalog,
    order: &Order,
    score: u8,
    details: Details,
) -> ShopEvent {
    let made = make_order(shop, c, order, score, details);
    shop.act(c, ShopAction::Deliver { order: order.id, made }).unwrap()
}

/// Work that meets this wish, and no other work.
pub fn add_wish(details: &mut Details, wish: &Wish) {
    match wish {
        Wish::Letters(letters) => details.letters = Some(letters.clone()),
        Wish::Part(_) => {}
        Wish::Color(what, id) => drop(details.colors.insert(*what, id.clone())),
        Wish::Design(id) => details.designs.push(id.clone()),
        Wish::Goal(goal) => add_goal(details, goal),
    }
}

fn add_goal(details: &mut Details, goal: &Goal) {
    match goal {
        Goal::Row(count) => details.feats.row = *count,
        Goal::Perfect(count) => details.feats.perfect = *count,
        Goal::Clean(work) => details.feats.clean = vec![*work],
        Goal::Riddle(Answer::Color(what, id)) => drop(details.colors.insert(*what, id.clone())),
        Goal::Riddle(Answer::Design(id)) => details.designs.push(id.clone()),
        Goal::Surprise(what) => {
            let color = &leather_data::catalog().colors_for(*what)[1];
            details.colors.insert(*what, color.id.clone());
        }
    }
}

pub fn all_wishes(order: &Order) -> Details {
    let mut details = Details::default();
    order.wishes.iter().for_each(|wish| add_wish(&mut details, wish));
    details
}

/// Takes the hardest order that the coins permit, until the workshop has this level. Gives the
/// number of orders.
pub fn play_to_level(shop: &mut Shop, c: &Catalog, level: u8, quality: u8) -> usize {
    let _ = shop.act(c, ShopAction::GiveUp { mode: Mode::Shop });
    let mut count = 0;
    while shop.level() < level {
        assert!(count < 200, "level {} after {count} orders", shop.level());
        count += 1;
        let mut orders: Vec<_> = shop.waiting().cloned().collect();
        orders.retain(|order| tools_cost(shop, c, order) <= shop.coins());
        orders.sort_by_key(|order| std::cmp::Reverse(order.effort));
        buy_tools(shop, c, &orders[0]);
        play_order(shop, c, &orders[0], quality, Details::default());
    }
    count
}
