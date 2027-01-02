//! Shows that the player cannot get stuck, also after bad choices.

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
    // Half of the choices are for the open items. Then more actions work.
    let open: Vec<_> = items.iter().filter(|i| shop.is_item_open(c, i)).cloned().collect();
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
        13 => ShopAction::AddCustomer,
        14 => ShopAction::StartOrder { order: r.pick(shop.orders()).id },
        15 => {
            let order = r.pick(shop.orders());
            let made = shop.shelf().find(|made| made.item == order.item);
            ShopAction::Deliver { order: order.id, made: made.map_or(0, |made| made.id) }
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
        // Also after all these bad choices, a careful player goes on.
        play_to_level(&mut shop, &c, 5, 60);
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
    play_to_level(&mut shop, &c, 5, 60);
}
