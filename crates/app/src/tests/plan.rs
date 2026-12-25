//! The page that plans the leather, and the real sizes on the bench and on the result.

use game_ui::Units;
use game_ui::amount::{LeatherUsed, Measures, PlanView, SheetCheck};
use game_ui::nav::Do;
use shop::Grade;
use shop::ecs::ShopCatalog;

use super::progress::{can_start, click, full_game, rich};
use super::trade::{CAREFUL, coins, play};
use super::*;
use crate::trade;
use crate::views::ITEMS;

fn plan(app: &App) -> &PlanView {
    app.world().resource::<PlanView>()
}

fn open_plan(app: &mut App, item: &str, leather: &str) {
    go(app, Place::Choose);
    app.insert_resource(Choice { item: Some(item.into()), leather: Some(leather.into()) });
    settle(app);
    click(app, Do::Go(Place::Plan));
}

fn pick(app: &mut App, sheet: &str) -> SheetCheck {
    click(app, Do::PickSheet(sheet.into()));
    plan(app).check.clone().unwrap_or_else(|| panic!("no answer for {sheet}"))
}

#[test]
fn the_player_finds_the_correct_sheet_buys_it_and_starts() {
    let mut app = full_game();
    rich(&mut app, 3);
    open_plan(&mut app, "folding_wallet", "veg_tan");
    let page = plan(&app).clone();
    assert!(!page.pieces.is_empty() && page.pieces[0].size.ends_with(" cm"), "{page:?}");
    let names: Vec<_> = page.sum.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["All pieces", "Waste, about 15%", "Leather to buy"]);
    assert_eq!((page.check, page.ready), (None, false), "the page does not tell the answer");
    assert_eq!(page.sheets[0].size, "30 x 20 cm");

    let small = pick(&mut app, "panel");
    assert!(!small.numbers.is_empty());
    let good = pick(&mut app, "medium_panel");
    assert!(good.fits && good.best && good.title == "Good choice", "{good:?}");
    assert!(!good.text.contains("first try"), "it is the second try");
    let large = pick(&mut app, "side");
    assert!(large.fits && !large.best, "{large:?}");

    let list = pick(&mut app, "medium_panel").to_buy.unwrap();
    let before = coins(&app);
    click(&mut app, Do::Send(UiAction::BuyAll(list.offers)));
    assert_eq!(coins(&app), before - list.price);
    assert!(plan(&app).ready, "{:?}", plan(&app));
    click(&mut app, Do::Start);
    assert_eq!(place(&app), Place::Bench, "{}", notice(&app));
}

#[test]
fn the_shop_sells_sheets_for_each_item_in_each_leather() {
    let app = full_game();
    let catalog = &app.world().resource::<ShopCatalog>().0;
    for item in ITEMS {
        for leather in catalog.facts().items[item].leathers.keys() {
            let sheets = trade::cheapest(catalog, item, leather, Grade::Standard);
            assert!(sheets.is_some_and(|sheets| sheets.count <= 5), "{item} in {leather}");
        }
    }
}

/// Buys the best sheets of the page for these items, in the first leather, then starts them.
fn buy_and_start(items: &[&str]) {
    let mut app = full_game();
    let mut problems = Vec::new();
    for item in items {
        rich(&mut app, 6);
        let facts = app.world().resource::<ShopCatalog>().0.facts();
        let leather = facts.items[*item].leathers.keys().next().unwrap().clone();
        open_plan(&mut app, item, &leather);
        let sheets: Vec<_> = plan(&app).sheets.iter().map(|sheet| sheet.id.clone()).collect();
        let best = sheets.iter().map(|sheet| pick(&mut app, sheet)).find(|check| check.best);
        let list = plan(&app).tools.clone().or_else(|| best.and_then(|check| check.to_buy));
        if let Some(list) = list {
            click(&mut app, Do::Send(UiAction::BuyAll(list.offers)));
        }
        if !plan(&app).ready || can_start(&app).is_err() {
            problems.push(format!("{item} in {leather}: {:?} {:?}", plan(&app), can_start(&app)));
            continue;
        }
        click(&mut app, Do::Start);
        if place(&app) != Place::Bench {
            problems.push(format!("{item} in {leather} does not start: {}", notice(&app)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn small_items_can_start_after_the_plan() {
    buy_and_start(&ITEMS[..20]);
}

#[test]
fn large_items_can_start_after_the_plan() {
    buy_and_start(&ITEMS[20..]);
}

#[test]
fn a_piece_that_is_too_large_has_its_size_in_the_answer() {
    let mut app = full_game();
    rich(&mut app, 6);
    open_plan(&mut app, "belt", "veg_tan");
    let check = pick(&mut app, "large_panel");
    assert!(!check.fits && check.to_buy.is_none(), "{check:?}");
    assert_eq!(check.title, "Too small");
    assert!(check.text.contains(" cm. It does not fit"), "{}", check.text);
    assert_eq!(check.numbers.len(), 1);
}

#[test]
fn a_player_without_coins_reads_what_to_do() {
    let mut app = full_game();
    rich(&mut app, 2);
    super::progress::edit(&mut app, |shop| shop["coins"] = 0.into());
    open_plan(&mut app, "card_holder", "veg_tan");
    let list = pick(&mut app, "panel").to_buy.unwrap();
    assert!(!list.can_pay && list.text.contains("Its leather is free."), "{}", list.text);
    open_plan(&mut app, "key_fob", "veg_tan/scrap");
    assert!(plan(&app).ready, "the free scrap is sufficient");
}

#[test]
fn a_player_without_coins_finishes_the_open_item_first() {
    let mut app = full_game();
    rich(&mut app, 2);
    let start = UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() };
    act(&mut app, start);
    play_to(&mut app, "cut");
    super::progress::edit(&mut app, |shop| shop["coins"] = 0.into());
    open_plan(&mut app, "card_holder", "veg_tan");
    let list = pick(&mut app, "panel").to_buy.unwrap();
    assert!(list.text.ends_with("Finish the key fob and sell it."), "{}", list.text);
}

#[test]
fn a_leather_that_the_player_must_buy_has_no_grade() {
    let mut app = full_game();
    rich(&mut app, 2);
    let grade = |app: &mut App, item: &str| {
        open_plan(app, item, "veg_tan/scrap");
        let catalog = app.world().resource::<Catalog>();
        catalog.leather("veg_tan/scrap").unwrap().about.grade.clone()
    };
    assert_eq!(grade(&mut app, "key_fob").as_deref(), Some("free scrap"));
    assert_eq!(grade(&mut app, "card_holder"), None);
}

#[test]
fn the_sizes_change_with_the_units() {
    let mut app = full_game();
    rich(&mut app, 3);
    open_plan(&mut app, "folding_wallet", "veg_tan");
    app.world_mut().resource_mut::<Settings>().units = Units::Inches;
    settle(&mut app);
    let page = plan(&app);
    assert!(page.pieces[0].size.ends_with(" in") && page.sum[0].1.ends_with(" sq ft"), "{page:?}");
}

#[test]
fn without_the_shop_the_page_shows_the_sizes_only() {
    let mut app = game();
    open_plan(&mut app, "tote", "veg_tan");
    let page = plan(&app);
    assert!(page.ready && page.sheets.is_empty() && !page.pieces.is_empty(), "{page:?}");
    open_plan(&mut app, "jacket", "lambskin_nappa");
    let check = plan(&app).check.as_ref().unwrap();
    assert!(check.fits && check.title.contains(" sheets of 90 x 60 cm"), "{check:?}");
}

#[test]
fn the_bench_and_the_result_show_real_sizes() {
    let mut app = full_game();
    rich(&mut app, 1);
    let start = UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() };
    act(&mut app, start);
    let texts = |app: &App| -> Vec<String> {
        app.world().resource::<Measures>().0.iter().map(|one| one.text.clone()).collect()
    };
    assert!(texts(&app).iter().filter(|text| text.ends_with(" cm")).count() >= 2);
    play(&mut app, "end", CAREFUL);
    assert_eq!(place(&app), Place::Result);
    assert!(texts(&app).is_empty(), "the sizes are only for the layout step");
    let used = app.world().resource::<LeatherUsed>().0.as_ref().unwrap();
    assert!(used.contains(" dm² of ") && used.contains("Buy a sheet of "), "{used}");
}

#[test]
fn the_leather_screen_shows_the_amount_and_when_to_plan() {
    let mut app = full_game();
    rich(&mut app, 3);
    open_plan(&mut app, "folding_wallet", "veg_tan");
    click(&mut app, Do::Go(Place::Leather));
    let catalog = app.world().resource::<Catalog>();
    let amount = catalog.amount.as_ref().unwrap();
    assert!(amount.contains(" dm² for ") && amount.ends_with(" thick"), "{amount}");
    assert!(catalog.to_buy.as_ref().unwrap().needs_leather);
    app.world_mut().resource_mut::<Settings>().units = Units::Inches;
    settle(&mut app);
    let amount = app.world().resource::<Catalog>().amount.clone().unwrap();
    assert!(amount.contains(" sq ft for "), "{amount}");
}
