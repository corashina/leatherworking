//! Shows that the player cannot get stuck, and that earned coins open each tier.

mod common;

use common::*;
use shop::*;

/// SplitMix64. The same seed gives the same test.
struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % count as u64) as usize
    }

    fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[self.below(list.len())]
    }
}

/// One of all possible actions, good or bad. Buying is frequent, so the coins go fast.
fn random_action(r: &mut Random, c: &Catalog, shop: &Shop) -> ShopAction {
    let p = c.prices();
    let tools: Vec<_> = p.tools.keys().cloned().collect();
    let leathers: Vec<_> = p.leathers.keys().cloned().collect();
    let items: Vec<_> = c.facts().items.keys().cloned().collect();
    let sizes: Vec<_> = p.sheets.keys().cloned().collect();
    let mode = *r.pick(&[Mode::Shop, Mode::Shop, Mode::Practice]);
    // Half of the choices are for the open tier. Then more actions work.
    let open: Vec<_> =
        items.iter().filter(|i| c.facts().items[*i].tier <= shop.open_tier()).cloned().collect();
    let item = if r.below(2) == 0 { r.pick(&items) } else { r.pick(&open) }.clone();
    let suitable: Vec<_> = c.facts().items[&item].leathers.keys().cloned().collect();
    let score = r.below(101) as u8;
    match r.below(17) {
        0..=2 => {
            ShopAction::BuyTool { tool: r.pick(&tools).clone(), level: *r.pick(&ToolLevel::ALL) }
        }
        3..=5 => ShopAction::BuySheet {
            leather: r.pick(&leathers).clone(),
            size: r.pick(&sizes).clone(),
            grade: *r.pick(&Grade::SOLD),
        },
        6 => ShopAction::Start { item, leather: r.pick(&suitable).clone() },
        7 => ShopAction::StartPractice {
            item,
            leather: r.pick(&suitable).clone(),
            tools: *r.pick(&ToolLevel::ALL),
        },
        8 | 9 => {
            let sheets: Vec<_> = shop.job_sheets(mode).collect();
            let sheet = if sheets.is_empty() { shop.scrap() } else { *r.pick(&sheets) };
            let (x, y) = (r.below(300) as f32 - 150.0, r.below(200) as f32 - 100.0);
            let outlines = vec![square(x, y, 10.0 + r.below(90) as f32)];
            ShopAction::UseLeather { mode, sheet: sheet.id, outlines }
        }
        10 => ShopAction::Finish { mode, parts: parts(score), details: Details::default() },
        11 => ShopAction::GiveUp { mode },
        12 => ShopAction::Sell { made: r.below(60) as u32 },
        13 => ShopAction::RefuseOrder { order: r.below(60) as u32 },
        14 | 15 => {
            let order = r.pick(shop.orders());
            let made = shop.shelf().find(|made| made.item == order.item);
            match made {
                Some(made) => ShopAction::Deliver { order: order.id, made: made.id },
                None => ShopAction::ChooseOrder { order: Some(order.id) },
            }
        }
        _ => match shop.sheets() {
            [] => ShopAction::NewFreeSheet { mode },
            sheets => ShopAction::DiscardSheet { sheet: r.pick(sheets).id },
        },
    }
}

/// The worst player earns at least 1 coin from here without a coin.
fn assert_can_earn(mut shop: Shop, c: &Catalog) {
    let before = shop.coins();
    let _ = shop.act(c, ShopAction::GiveUp { mode: Mode::Shop });
    let made = make_key_fob(&mut shop, c, 0);
    shop.act(c, ShopAction::Sell { made }).unwrap();
    assert!(shop.coins() > before);
}

/// Makes the highest tier that the coins permit. The last choice is a key fob from scrap.
/// Each item has this quality. Gives the number of items until `tier` opens.
fn play_to_tier(shop: &mut Shop, c: &Catalog, tier: u8, quality: u8, limit: usize) -> usize {
    let _ = shop.act(c, ShopAction::GiveUp { mode: Mode::Shop });
    let mut count = 0;
    while shop.open_tier() < tier {
        assert!(count < limit, "tier {} after {count} items", shop.open_tier());
        count += 1;
        let made = (1..=shop.open_tier())
            .rev()
            .find_map(|tier| make_item(shop, c, tier, quality))
            .unwrap_or_else(|| make_key_fob(shop, c, quality));
        shop.act(c, ShopAction::Sell { made }).unwrap();
    }
    count
}

/// Buys the tools and the leather for the cheapest item of this tier, then makes it.
fn make_item(shop: &mut Shop, c: &Catalog, tier: u8, quality: u8) -> Option<u32> {
    let p = c.prices();
    let options = c.facts().items.iter().filter(|(_, item)| item.tier == tier);
    let options = options.flat_map(|(id, item)| {
        item.leathers.iter().filter(|(l, _)| c.facts().leathers[*l] <= shop.open_tier()).flat_map(
            move |(leather, needs)| {
                let sizes = p.leathers[leather].sheets.iter();
                sizes
                    .filter(|size| c.sheets_needed(id, leather, size).is_some())
                    .map(move |size| (id, needs, leather, size))
            },
        )
    });
    let missing = |tools: &[String]| -> Vec<String> {
        tools.iter().filter(|t| shop.tool_level(t).is_none()).cloned().collect()
    };
    let (cost, id, needs, leather, tools, size) = options
        .map(|(id, needs, leather, size)| {
            let tools = missing(&needs.tools);
            let tool_cost: u32 =
                tools.iter().map(|t| c.tool_cost(t, ToolLevel::Basic).unwrap()).sum();
            let count = c.sheets_needed(id, leather, size).unwrap() as u32;
            let cost = tool_cost + count * c.sheet_cost(leather, size, Grade::Standard).unwrap();
            (cost, id, needs, leather, tools, size)
        })
        .min_by_key(|option| option.0)?;
    if cost > shop.coins() {
        return None;
    }
    for tool in tools {
        shop.act(c, ShopAction::BuyTool { tool, level: ToolLevel::Basic }).unwrap();
    }
    shop.act(c, start(id, leather)).unwrap();
    for outlines in pack(&needs.pieces_mm, p.sheets[size]).unwrap() {
        let (leather, size) = (leather.clone(), size.clone());
        let buy = ShopAction::BuySheet { leather, size, grade: Grade::Standard };
        let ShopEvent::SheetBought { sheet, .. } = shop.act(c, buy).unwrap() else { panic!() };
        shop.act(c, ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines }).unwrap();
    }
    match shop.act(c, finish(quality)).unwrap() {
        ShopEvent::Finished { made, .. } => Some(made),
        other => panic!("{other:?}"),
    }
}

#[test]
fn random_play_never_stops_the_player() {
    let c = catalog();
    let (mut worked, mut poorest) = (0, u32::MAX);
    for seed in 0..60 {
        let mut r = Random(seed);
        let mut shop = Shop::new(&c, seed);
        for step in 0..600 {
            let action = random_action(&mut r, &c, &shop);
            worked += usize::from(shop.act(&c, action).is_ok());
            poorest = poorest.min(shop.coins());
            if step % 20 == 0 {
                assert_can_earn(shop.clone(), &c);
            }
        }
        assert_can_earn(shop.clone(), &c);
        // Also after all these bad choices, a careful player opens tier 3.
        play_to_tier(&mut shop, &c, 3, 60, 60);
    }
    assert!(worked > 5_000, "only {worked} actions worked, so the test is too weak");
    assert!(poorest < 3, "the players never lost their coins: {poorest}");
}

#[test]
fn a_player_with_no_coins_and_no_stock_can_continue() {
    let c = catalog();
    let mut shop = Shop::new(&c, 1);
    // The player buys the cheapest thing until nothing more is possible.
    while let Some(cost) = Some(shop.coins()).filter(|coins| *coins >= 5) {
        let buy =
            |grade| ShopAction::BuySheet { leather: "veg_tan".into(), size: "panel".into(), grade };
        let ShopEvent::SheetBought { sheet, .. } = shop.act(&c, buy(Grade::Standard)).unwrap()
        else {
            panic!("{cost}")
        };
        shop.act(&c, ShopAction::DiscardSheet { sheet }).unwrap();
    }
    assert!(shop.coins() < 5 && shop.sheets().is_empty());
    assert_can_earn(shop.clone(), &c);
    play_to_tier(&mut shop, &c, 3, 60, 60);
}

#[test]
fn earned_coins_open_each_tier_in_a_fair_number_of_items() {
    let c = catalog();
    let mut slower = usize::MAX;
    for quality in [60, 70, 85] {
        let mut shop = Shop::new(&c, 1);
        let mut counts = Vec::new();
        for tier in 2..=LAST_TIER {
            counts.push(play_to_tier(&mut shop, &c, tier, quality, 100));
        }
        println!("quality {quality}: items for tiers 2 to 6: {counts:?}, coins {}", shop.coins());
        assert!(counts[..2].iter().sum::<usize>() <= 15, "too slow to tier 3: {counts:?}");
        assert!(counts.iter().all(|n| (2..=20).contains(n)), "{counts:?}");
        // Better work must bring the player forward faster, or at least not slower.
        let total = counts.iter().sum();
        assert!(total <= slower, "quality {quality}: {total} items");
        slower = total;
    }
}

#[test]
fn a_weak_player_can_buy_the_help_that_opens_the_next_tier() {
    let c = catalog();
    let mut shop = Shop::new(&c, 1);
    // Without help, the errors give quality 48.
    let quality = |points: f32| {
        let error = 0.52;
        100 - (100.0 * error * help_factor(error, 1.0, points)).round() as u8
    };
    assert_eq!(quality(0.0), 48);
    let mut count = 0;
    while shop.open_tier() == 1 {
        count += 1;
        assert!(count < 80, "{} coins", shop.coins());
        let tools: Vec<_> = c.start_tools().into_iter().map(String::from).collect();
        for tool in &tools {
            let _ =
                shop.act(&c, ShopAction::BuyTool { tool: tool.clone(), level: ToolLevel::Master });
        }
        let points: f32 = tools.iter().map(|t| shop.help_points(&c, Mode::Shop, t)).sum();
        let made = make_key_fob(&mut shop, &c, quality(points / tools.len() as f32));
        shop.act(&c, ShopAction::Sell { made }).unwrap();
    }
    println!("a weak player needs {count} key fobs to open tier 2");
}
