mod common;

use common::*;
use shop::*;

fn new_shop() -> (Catalog, Shop) {
    let c = catalog();
    let shop = Shop::new(&c, 7);
    (c, shop)
}

fn buy_tool(tool: &str, level: ToolLevel) -> ShopAction {
    ShopAction::BuyTool { tool: tool.into(), level }
}

fn buy_sheet(leather: &str, size: &str, grade: Grade) -> ShopAction {
    ShopAction::BuySheet { leather: leather.into(), size: size.into(), grade }
}

/// Makes and sells good key fobs until the player has this many coins.
fn earn(shop: &mut Shop, c: &Catalog, coins: u32) {
    while shop.coins() < coins {
        let made = make_key_fob(shop, c, 100);
        shop.act(c, ShopAction::Sell { made }).unwrap();
    }
}

/// An error must not change the shop.
#[track_caller]
fn refuses(shop: &mut Shop, c: &Catalog, action: ShopAction, error: ShopError) {
    let before = shop.clone();
    assert_eq!(shop.act(c, action), Err(error));
    assert_eq!(*shop, before);
}

#[test]
fn a_new_player_has_basic_tools_scrap_and_50_coins() {
    let (c, shop) = new_shop();
    assert_eq!((shop.coins(), shop.open_tier()), (50, 1));
    assert_eq!(shop.tool_level("craft_knife"), Some(ToolLevel::Basic));
    assert_eq!(shop.tool_level("stitching_pony"), None);
    assert_eq!(shop.scrap().leather, "veg_tan");
    for (id, item) in c.facts().items.iter().filter(|(_, item)| item.tier == 1) {
        assert_eq!(shop.check_start(&c, id, "veg_tan"), Ok(()), "{id} {:?}", item.leathers);
    }
}

#[test]
fn a_better_tool_costs_coins_and_helps_more() {
    let (c, mut shop) = new_shop();
    assert_eq!(shop.help_points(&c, Mode::Shop, "craft_knife"), 0.0);
    assert_eq!(
        shop.act(&c, buy_tool("craft_knife", ToolLevel::Good)),
        Ok(ShopEvent::ToolBought { tool: "craft_knife".into(), level: ToolLevel::Good, cost: 15 })
    );
    assert_eq!(shop.coins(), 35);
    assert_eq!(shop.help_points(&c, Mode::Shop, "craft_knife"), 7.0);
    refuses(&mut shop, &c, buy_tool("craft_knife", ToolLevel::Basic), ShopError::AlreadyOwned);
    refuses(&mut shop, &c, buy_tool("craft_knife", ToolLevel::Good), ShopError::AlreadyOwned);
    refuses(
        &mut shop,
        &c,
        buy_tool("craft_knife", ToolLevel::Master),
        ShopError::NotEnoughCoins { cost: 36, coins: 35 },
    );
    refuses(
        &mut shop,
        &c,
        buy_tool("stitching_pony", ToolLevel::Basic),
        ShopError::TierClosed { tier: 2 },
    );
    refuses(&mut shop, &c, buy_tool("spoon", ToolLevel::Basic), ShopError::Unknown("spoon".into()));
}

#[test]
fn a_better_grade_has_fewer_flaws() {
    let (c, mut shop) = new_shop();
    earn(&mut shop, &c, 3500);
    let flaws = Grade::SOLD.map(|grade| {
        (0..20)
            .map(|_| {
                shop.act(&c, buy_sheet("veg_tan", "large_panel", grade)).unwrap();
                shop.sheets().last().unwrap().flaws.len()
            })
            .sum::<usize>()
    });
    assert!(flaws.is_sorted_by(|a, b| a > b), "{flaws:?}");
}

#[test]
fn a_sheet_can_be_used_until_it_is_full() {
    let (c, mut shop) = new_shop();
    shop.act(&c, buy_sheet("pull_up", "panel", Grade::Select)).unwrap();
    let sheet = shop.sheets()[0].id;
    let place = |x, y| use_leather(sheet, square(x, y, 50.0));
    refuses(&mut shop, &c, place(0.0, 0.0), ShopError::NoJob);
    shop.act(&c, start("key_fob", "pull_up")).unwrap();
    shop.act(&c, place(0.0, 0.0)).unwrap();
    for (x, y) in [(0.0, 0.0), (20.0, 20.0), (50.5, 0.0), (10.0, -49.5)] {
        refuses(&mut shop, &c, place(x, y), ShopError::Place(PlaceError::NoSpace));
    }
    refuses(&mut shop, &c, place(110.0, 0.0), ShopError::Place(PlaceError::OutsideSheet));
    refuses(&mut shop, &c, place(f32::NAN, 0.0), ShopError::Place(PlaceError::BadOutline));
    // The player makes one piece again. This uses more leather.
    shop.act(&c, place(51.5, 0.0)).unwrap();
    assert_eq!(shop.sheets()[0].used.len(), 2);
    // A small piece inside a used piece is also not possible.
    refuses(
        &mut shop,
        &c,
        use_leather(sheet, square(20.0, 20.0, 5.0)),
        ShopError::Place(PlaceError::NoSpace),
    );
    // One bad piece in a group stops the full group.
    let outlines = vec![square(-60.0, 0.0, 50.0), square(0.0, 0.0, 50.0)];
    let group = ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines };
    refuses(&mut shop, &c, group, ShopError::Place(PlaceError::NoSpace));
}

#[test]
fn a_job_uses_its_own_leather_only() {
    let (c, mut shop) = new_shop();
    shop.act(&c, start("key_fob", "pull_up")).unwrap();
    let scrap = shop.scrap().id;
    refuses(&mut shop, &c, use_leather(scrap, square(0.0, 0.0, 20.0)), ShopError::WrongLeather);
    refuses(&mut shop, &c, use_leather(999, square(0.0, 0.0, 20.0)), ShopError::NoSheet);
    refuses(&mut shop, &c, finish(80), ShopError::NoLeatherUsed);
    refuses(&mut shop, &c, start("key_fob", "veg_tan"), ShopError::BenchFull);
    assert_eq!(shop.job_sheets(Mode::Shop).count(), 0);
    shop.act(&c, ShopAction::GiveUp { mode: Mode::Shop }).unwrap();
    shop.act(&c, start("key_fob", "veg_tan")).unwrap();
    assert_eq!(shop.job_sheets(Mode::Shop).count(), 1);
}

#[test]
fn the_price_uses_the_lowest_grade() {
    let (c, mut shop) = new_shop();
    shop.act(&c, buy_sheet("veg_tan", "panel", Grade::Prime)).unwrap();
    let (prime, scrap) = (shop.sheets()[0].id, shop.scrap().id);
    shop.act(&c, start("key_fob", "veg_tan")).unwrap();
    shop.act(&c, use_leather(scrap, square(0.0, 0.0, 20.0))).unwrap();
    shop.act(&c, use_leather(prime, square(0.0, 0.0, 20.0))).unwrap();
    shop.act(&c, finish(70)).unwrap();
    assert_eq!(shop.made()[0].grade, Grade::Scrap);
}

#[test]
fn a_sold_item_leaves_the_shelf() {
    let (c, mut shop) = new_shop();
    let bad = make_key_fob(&mut shop, &c, 10);
    let good = make_key_fob(&mut shop, &c, 95);
    let offers = [bad, good].map(|id| shop.offer(&c, id).unwrap());
    assert!(offers[1] > 2 * offers[0], "{offers:?}");
    let price = offers[1];
    assert_eq!(
        shop.act(&c, ShopAction::Sell { made: good }),
        Ok(ShopEvent::Sold { made: good, price })
    );
    assert_eq!(shop.coins(), 50 + price);
    assert_eq!(shop.shelf().map(|m| m.id).collect::<Vec<_>>(), [bad]);
    assert_eq!(shop.made().len(), 2);
    refuses(&mut shop, &c, ShopAction::Sell { made: good }, ShopError::AlreadySold);
    refuses(&mut shop, &c, ShopAction::Sell { made: 999 }, ShopError::NoItem);
}

#[test]
fn two_good_items_open_the_next_tier() {
    let (c, mut shop) = new_shop();
    refuses(&mut shop, &c, start("card_holder", "veg_tan"), ShopError::TierClosed { tier: 2 });
    make_key_fob(&mut shop, &c, 60);
    make_key_fob(&mut shop, &c, 59);
    assert_eq!((shop.open_tier(), shop.unlock_progress(&c)), (1, Some((1, 2))));
    make_key_fob(&mut shop, &c, 60);
    assert_eq!((shop.open_tier(), shop.unlock_progress(&c)), (2, Some((0, 2))));
    // More tier 1 items do not open tier 3.
    make_key_fob(&mut shop, &c, 100);
    make_key_fob(&mut shop, &c, 100);
    assert_eq!(shop.open_tier(), 2);
    match shop.check_start(&c, "card_holder", "veg_tan") {
        Err(ShopError::MissingTools(tools)) => assert!(tools.contains(&"stitching_pony".into())),
        other => panic!("{other:?}"),
    }
    assert_eq!(shop.check_start(&c, "belt", "carpincho"), Err(ShopError::TierClosed { tier: 3 }));
    // The screen with the levels has the same word.
    assert_eq!(ShopError::TierClosed { tier: 3 }.to_string(), "Group 3 is not open yet.");
}

#[test]
fn practice_has_all_open_and_changes_nothing() {
    let (c, mut shop) = new_shop();
    shop.act(&c, start("key_fob", "veg_tan")).unwrap();
    let practice = |item: &str, leather: &str| ShopAction::StartPractice {
        item: item.into(),
        leather: leather.into(),
        tools: ToolLevel::Master,
    };
    refuses(&mut shop, &c, practice("jacket", "rawhide"), ShopError::UnsuitableLeather);
    shop.act(&c, practice("backpack", "nubuck")).unwrap();
    assert_eq!(shop.help_points(&c, Mode::Practice, "stitching_pony"), 15.0);
    assert_eq!(shop.help_points(&c, Mode::Shop, "stitching_pony"), 0.0);
    let sheet = shop.job_sheets(Mode::Practice).next().unwrap().clone();
    assert!(pack(pieces_mm(&c, "backpack", "nubuck"), sheet.size_mm).is_some());
    let use_it = |sheet| ShopAction::UseLeather {
        mode: Mode::Practice,
        sheet,
        outlines: vec![square(0.0, 0.0, 50.0)],
    };
    shop.act(&c, use_it(sheet.id)).unwrap();
    let new_sheet = ShopAction::NewFreeSheet { mode: Mode::Practice };
    shop.act(&c, new_sheet.clone()).unwrap();
    let next = shop.job_sheets(Mode::Practice).next().unwrap().id;
    shop.act(&c, use_it(next)).unwrap();
    assert_eq!(
        shop.act(
            &c,
            ShopAction::Finish {
                mode: Mode::Practice,
                parts: parts(90),
                details: Details::default()
            }
        ),
        Ok(ShopEvent::PracticeFinished { quality: 90 })
    );
    assert!(shop.made().is_empty());
    assert_eq!((shop.coins(), shop.open_tier()), (50, 1));
    assert!(shop.job(Mode::Practice).is_none());
    assert_eq!(shop.job(Mode::Shop).unwrap().item, "key_fob");
    refuses(&mut shop, &c, new_sheet, ShopError::NoJob);
}

#[test]
fn flaws_on_a_piece_are_found() {
    let (_, shop) = new_shop();
    let mut sheet = shop.scrap().clone();
    let at = leather_core::Point { x: 0.0, y: 0.0 };
    sheet.flaws = vec![Flaw { kind: FlawKind::Scar, at, radius_mm: 3.0 }];
    let count = |outline: Vec<_>| sheet.flaws_on(&outline).count();
    assert_eq!(count(square(-5.0, -5.0, 10.0)), 1);
    assert_eq!(count(square(2.0, 2.0, 10.0)), 1, "the flaw is on the edge");
    assert_eq!(count(square(4.0, 4.0, 10.0)), 0);
}

#[test]
fn a_used_sheet_can_be_discarded_but_the_scrap_stays() {
    let (c, mut shop) = new_shop();
    shop.act(&c, buy_sheet("veg_tan", "panel", Grade::Standard)).unwrap();
    let sheet = shop.sheets()[0].id;
    shop.act(&c, ShopAction::DiscardSheet { sheet }).unwrap();
    assert!(shop.sheets().is_empty());
    let scrap = shop.scrap().id;
    refuses(&mut shop, &c, ShopAction::DiscardSheet { sheet: scrap }, ShopError::NoSheet);
}

#[test]
fn packed_pieces_fit_on_their_sheets() {
    let c = catalog();
    let mut sheet = Shop::new(&c, 1).scrap().clone();
    for (id, item) in &c.facts().items {
        for (leather, needs) in &item.leathers {
            for size in &c.prices().leathers[leather].sheets {
                sheet.size_mm = c.prices().sheets[size];
                let Some(sheets) = pack(&needs.pieces_mm, sheet.size_mm) else { continue };
                assert_eq!(sheets.iter().flatten().count(), needs.pieces_mm.len());
                for outlines in sheets {
                    sheet.used.clear();
                    for outline in outlines {
                        assert_eq!(sheet.check_place(&outline), Ok(()), "{id} {leather} {size}");
                        sheet.used.push(outline);
                    }
                }
            }
        }
    }
    assert_eq!(c.sheets_needed("key_fob", "veg_tan", "panel"), Some(1));
    assert_eq!(c.sheets_needed("jacket", "veg_tan", "panel"), None);
}

/// New sheets with some flaws. Their ids start at 1.
fn new_sheets(c: &Catalog, leather: &str, size: &str, count: u32) -> Vec<Sheet> {
    let scrap = Shop::new(c, 7).scrap().clone();
    let size_mm = c.prices().sheets[size];
    (1..=count).map(|id| Sheet { id, leather: leather.into(), size_mm, ..scrap.clone() }).collect()
}

#[test]
fn the_number_of_sheets_that_the_shop_tells_is_sufficient() {
    let c = catalog();
    for (id, item) in &c.facts().items {
        for (leather, needs) in &item.leathers {
            for size in &c.prices().leathers[leather].sheets {
                let Some(count) = c.sheets_needed(id, leather, size) else { continue };
                let mut sheets = new_sheets(&c, leather, size, count as u32);
                let layout = find_layout(&sheets.iter().collect::<Vec<_>>(), &needs.pieces_mm);
                let layout = layout.unwrap_or_else(|| panic!("{id} {leather} {size}"));
                assert_eq!(
                    layout.iter().map(|(_, o)| o.len()).sum::<usize>(),
                    needs.pieces_mm.len()
                );
                for (sheet, outlines) in layout {
                    let sheet = sheets.iter_mut().find(|s| s.id == sheet).unwrap();
                    for outline in outlines {
                        assert_eq!(sheet.check_place(&outline), Ok(()), "{id} {leather} {size}");
                        sheet.used.push(outline);
                    }
                }
            }
        }
    }
}

#[test]
fn a_layout_stays_away_from_flaws_and_uses_the_rest_of_a_sheet() {
    let c = catalog();
    let mut sheets = new_sheets(&c, "veg_tan", "panel", 2);
    let at = leather_core::Point { x: -140.0, y: -90.0 };
    sheets[0].flaws = vec![Flaw { kind: FlawKind::Scar, at, radius_mm: 5.0 }];
    let piece = [100.0, 80.0];
    let mut count = 0;
    while let Some(layout) = find_layout(&[&sheets[0]], &[piece]) {
        let [(1, outlines)] = &layout[..] else { panic!("{layout:?}") };
        if count == 0 {
            assert_eq!(sheets[0].flaws_on(&outlines[0]).count(), 0);
        }
        sheets[0].used.extend(outlines.clone());
        count += 1;
    }
    assert!((4..=7).contains(&count), "{count} pieces on 300 x 200 mm");
    // The full first sheet does not stop the second one.
    assert_eq!(find_layout(&sheets.iter().collect::<Vec<_>>(), &[piece]).unwrap()[0].0, 2);
    assert_eq!(find_layout(&[], &[piece]), None);
}

#[test]
fn old_items_can_be_sold_and_open_tiers() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 1);
    for item in ["card_holder", "card_holder", "key_fob"] {
        save.add_old_item(&c, item, "veg_tan", parts(90), Details::default(), "records".into());
        assert_eq!(save.shop().open_tier(), 1);
    }
    let id = save.add_old_item(
        &c,
        "key_fob",
        "veg_tan",
        parts(60),
        Details::default(),
        "records".into(),
    );
    assert_eq!(save.shop().open_tier(), 3, "the card holders count also");
    assert_eq!(save.part(&item_part(id)), Some("records"));
    save.act(&c, ShopAction::Sell { made: id }).unwrap();
    assert!(save.shop().coins() > 50 && save.part(&item_part(id)).is_none());
}

#[test]
fn a_gift_costs_nothing_and_holds_an_open_item() {
    let (c, mut shop) = new_shop();
    let coins = Gift::Coins(8);
    assert_eq!(shop.act(&c, ShopAction::TakeGift(coins.clone())), Ok(ShopEvent::GiftTaken(coins)));
    assert_eq!(shop.coins(), 58);
    let size = shop.gift_size(&c, "veg_tan").unwrap().to_string();
    let open = c.facts().items.iter().filter(|(_, item)| item.tier == 1);
    let mut open = open.map(|(id, _)| id);
    assert!(open.any(|item| c.sheets_needed(item, "veg_tan", &size) == Some(1)));
    let sheet = |leather: &str, size: &str| {
        ShopAction::TakeGift(Gift::Sheet { leather: leather.into(), size: size.into() })
    };
    let before = shop.sheets().len();
    shop.act(&c, sheet("veg_tan", &size)).unwrap();
    assert_eq!((shop.sheets().len(), shop.coins()), (before + 1, 58));
    assert_eq!(shop.sheets().last().unwrap().grade, Grade::Prime);
    // A leather of a later group cannot be a gift.
    assert_eq!(shop.gift_size(&c, "shell_cordovan"), None);
    refuses(&mut shop, &c, sheet("shell_cordovan", &size), ShopError::TierClosed { tier: 5 });
}
