//! Plays the game with the shop.

use game_ui::goals::GoalsView;
use game_ui::view::{Offer, ShopView};
use game_ui::{Panel, nav::Question};
use leather_core::ecs::SceneReady;
use shop::ecs::ShopOutput;
use shop::{Grade, Mode, ShopError, ShopEvent, ToolLevel};
use workshop::{ItemPhoto, NewSmallPhoto, ShelfModels};

use super::*;
use crate::pictures::Pictures;
use crate::trade::{sheet_offer, tool_offer};

/// Each result of the shop.
#[derive(Resource, Default)]
struct Sold(Vec<ShopOutput>);

/// A player with small errors.
pub const CAREFUL: Player = Player { error_mm: 0.5, tension: 1.1 };

fn with_shop(mut app: App) -> App {
    app.world_mut().resource_mut::<Stages>().shop = true;
    app.init_resource::<Sold>().add_systems(
        Last,
        |mut new: MessageReader<ShopOutput>, mut all: ResMut<Sold>| {
            all.0.extend(new.read().cloned());
        },
    );
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    app
}

pub fn shop_game() -> App {
    with_shop(game())
}

pub fn restart_shop(old: App) -> App {
    with_shop(restart(old))
}

fn choose(app: &mut App, item: &str, leather: &str) {
    let choice = Choice { item: Some(item.into()), leather: Some(leather.into()) };
    *app.world_mut().resource_mut::<Choice>() = choice;
    settle(app);
}

/// Why the first screen does not let the player start. Empty when it does.
fn reason(app: &mut App, item: &str, leather: &str) -> String {
    choose(app, item, leather);
    match app.world().resource::<Choice>().check(app.world().resource::<Catalog>()) {
        Ok(_) => String::new(),
        Err(game_ui::view::CannotStart::Reason(reason)) => reason,
        Err(other) => format!("{other:?}"),
    }
}

pub fn play(app: &mut App, step: &str, player: Player) {
    command(app, Command::Play { until: Some(step.into()), player });
}

/// Makes the item and stays at the result. Gives its quality.
pub fn make(app: &mut App, item: &str, leather: &str, player: Player) -> u8 {
    assert_eq!(reason(app, item, leather), "");
    act(app, UiAction::Start { item: item.into(), leather: leather.into() });
    assert_eq!(place(app), Place::Bench, "{}", notice(app));
    play(app, "end", player);
    assert_eq!(place(app), Place::Result);
    app.world().resource::<ResultView>().quality
}

pub fn coins(app: &App) -> u32 {
    app.world().resource::<ShopView>().coins
}

fn buy(app: &mut App, id: String) {
    act(app, UiAction::Buy(id.clone()));
    let last = app.world().resource::<Sold>().0.last().cloned();
    assert!(matches!(last, Some(ShopOutput(Ok(_)))), "{id}: {last:?}");
}

/// Buys the basic level of each tool that the player does not have, up to this tier.
fn buy_missing_tools(app: &mut App, item: &str, leather: &str) {
    let shop = save(app).shop().clone();
    let catalog = app.world().resource::<ShopCatalog>().0.clone();
    if let Err(ShopError::MissingTools(tools)) = shop.check_start(&catalog, item, leather) {
        for tool in tools {
            while coins(app) < catalog.tool_cost(&tool, ToolLevel::Basic).unwrap() {
                make(app, "key_fob", "veg_tan/scrap", CAREFUL);
                sell(app);
            }
            buy(app, tool_offer(&tool, ToolLevel::Basic));
        }
    }
}

/// The Sell button of the result screen.
pub fn sell(app: &mut App) {
    let price = app.world().resource::<ResultView>().price.expect("the item has a price");
    let before = coins(app);
    app.world_mut().resource_mut::<Screens>().go(Place::Shop);
    act(app, UiAction::Sell);
    assert_eq!(coins(app), before + price);
    assert!(!app.world().contains_resource::<Bench>());
}

#[test]
fn a_player_goes_from_a_key_fob_to_a_wallet_with_earned_coins_only() {
    let mut app = shop_game();
    assert_eq!(coins(&app), 50);
    let mut count = 0;
    for (item, tier) in [("key_fob", 1), ("card_holder", 2), ("folding_wallet", 3)] {
        assert_eq!(save(&app).shop().open_tier(), tier, "{item}");
        buy_missing_tools(&mut app, item, "veg_tan");
        for _ in 0..2 {
            let leather = if tier == 1 { "veg_tan/scrap" } else { "veg_tan/standard" };
            if !reason(&mut app, item, leather).is_empty() {
                let catalog = &app.world().resource::<ShopCatalog>().0;
                let needed = |size: &str| catalog.sheets_needed(item, "veg_tan", size) == Some(1);
                let size = ["panel", "medium_panel", "large_panel"].into_iter().find(|s| needed(s));
                let size = size.unwrap();
                let cost = catalog.sheet_cost("veg_tan", size, Grade::Standard).unwrap();
                while coins(&app) < cost {
                    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
                    sell(&mut app);
                    count += 1;
                }
                buy(&mut app, sheet_offer("veg_tan", size, Grade::Standard));
            }
            assert!(make(&mut app, item, leather, CAREFUL) >= 60);
            sell(&mut app);
            count += 1;
        }
    }
    assert!(count <= 15, "{count} items");
    let next = app.world().resource::<ShopView>().next.clone();
    assert!(next.is_some_and(|next| next.text.contains("clutch")), "tier 4 is open");
    assert!(app.world().resource::<Shelf>().items.is_empty(), "all items are sold");
}

#[test]
fn the_first_screen_says_why_an_item_or_a_leather_is_locked() {
    let mut app = shop_game();
    assert_eq!(reason(&mut app, "key_fob", "veg_tan/scrap"), "");
    let tier = reason(&mut app, "card_holder", "veg_tan/scrap");
    assert!(
        tier.contains("key fob") && tier.contains("twice") && tier.contains("0 of 2"),
        "{tier}"
    );
    assert!(reason(&mut app, "folding_wallet", "veg_tan/scrap").contains("Group 3"));
    assert!(reason(&mut app, "key_fob", "pull_up").contains("no sheet"));
    for _ in 0..2 {
        make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    }
    let line = "New: you can make a card holder, coin pouch, glasses case, passport cover, \
                valet tray, drawstring pouch or phone sleeve. First buy its tools in the shop. \
                Customers now order items from you.";
    assert_eq!(notice(&app), line);
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    app.update();
    assert_eq!(notice(&app), "", "the line is only for the result");
    let tools = reason(&mut app, "card_holder", "veg_tan/scrap");
    assert!(tools.contains("stitching chisel"), "{tools}");
    app.world_mut().resource_mut::<Screens>().go(Place::Bench);
    act(&mut app, UiAction::Start { item: "card_holder".into(), leather: "veg_tan/scrap".into() });
    assert_eq!((place(&app), notice(&app)), (Place::Leather, tools.as_str()));
}

#[test]
fn a_bought_sheet_is_used_at_the_end_of_the_first_step() {
    let mut app = shop_game();
    buy(&mut app, sheet_offer("veg_tan", "panel", Grade::Prime));
    let used = |app: &App| save(app).shop().sheets()[0].used.len();
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/prime".into() });
    play(&mut app, "choose", CAREFUL);
    // The selected grade stays after a restart.
    let mut app = restart_shop(app);
    assert_eq!((place(&app), used(&app)), (Place::Bench, 0));
    play(&mut app, "mark", CAREFUL);
    assert!(used(&app) > 0);
    assert_eq!(save(&app).shop().job(Mode::Shop).unwrap().grade, Some(Grade::Prime));
    // The player can change the layout, but the leather is used only once.
    let before = used(&app);
    act(&mut app, UiAction::StepBack);
    play(&mut app, "cut", CAREFUL);
    assert_eq!(used(&app), before);
    play(&mut app, "end", CAREFUL);
    assert_eq!(save(&app).shop().made()[0].grade, Grade::Prime);
    act(&mut app, UiAction::MakeAgain);
    assert_eq!(place(&app), Place::Bench, "the panel has more space");
    play(&mut app, "mark", CAREFUL);
    assert!(used(&app) > before);
}

#[test]
fn the_player_lays_the_patterns_on_the_bought_sheet() {
    let mut app = shop_game();
    buy(&mut app, sheet_offer("pull_up", "panel", Grade::Standard));
    let start = UiAction::Start { item: "key_fob".into(), leather: "pull_up/standard".into() };
    act(&mut app, start.clone());
    let hide = work(&app).hide().unwrap().clone();
    assert_eq!((hide.width_mm, hide.height_mm, hide.used.len()), (300.0, 200.0, 0));
    assert_eq!(hide.flaws.len(), save(&app).shop().sheets()[0].flaws.len());
    let good = hide.good[0].clone();
    let put = |app: &mut App, x: f32, y: f32| {
        let at = leather_core::Point { x: good.at.x + x, y: good.at.y + y };
        let turn_deg = if good.turned { 90.0 } else { 0.0 };
        send(app, Gesture::Place { piece: good.piece.clone(), at, turn_deg });
    };
    command(&mut app, Command::Play { until: None, player: CAREFUL });
    put(&mut app, -200.0, 0.0);
    act(&mut app, UiAction::NextStep);
    assert_eq!((step(&app), notice(&app)), ("choose", "A pattern is not fully on the leather."));
    assert!(save(&app).shop().sheets()[0].used.is_empty());
    // The player does not have to be exact.
    put(&mut app, -2.5, -2.5);
    act(&mut app, UiAction::NextStep);
    assert_eq!(step(&app), "mark");
    play(&mut app, "end", CAREFUL);
    act(&mut app, UiAction::MakeAgain);
    let second = work(&app).hide().unwrap();
    assert_eq!((second.id, second.used.len()), (hide.id, hide.good.len()));
    // Practice has simple sheets.
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "pull_up".into() });
    assert!(work(&app).hide().is_none());
}

#[test]
fn each_item_fits_on_the_sheet_that_the_shop_tells() {
    let catalog = shop::Catalog::new(
        shop::Prices::built_in(),
        shop::Facts::from_data(leather_data::catalog()),
    )
    .unwrap();
    for item in crate::views::ITEMS {
        for leather in crate::views::LEATHERS {
            for size in &catalog.prices().leathers[leather].sheets {
                if catalog.sheets_needed(item, leather, size) != Some(1) {
                    continue;
                }
                let mut sheet = shop::Shop::new(&catalog, 3).scrap().clone();
                (sheet.leather, sheet.size_mm) = (leather.into(), catalog.prices().sheets[size]);
                let mut work = ItemWork::start(item, leather, "AB").unwrap();
                let first = work.step().unwrap();
                let Some(hide) = crate::own_sheet::hide(&work, &[&sheet]) else {
                    // With mirrored pieces, the shop selects the places.
                    let mirrored = work.job().sheet().pieces.iter().any(|piece| piece.mirrored);
                    assert!(mirrored, "{item} {leather} {size}");
                    continue;
                };
                work.set_hide(hide.clone()).unwrap();
                craft::robot::play_step(&mut work, &Player::PERFECT);
                let outlines = crate::own_sheet::outlines(&work, &hide, &sheet).unwrap();
                assert_eq!(outlines.len(), hide.good.len());
                work.apply(Gesture::NextStep).unwrap();
                let score = usize::from(work.step_score(&first.id).unwrap());
                let flaws: usize = outlines.iter().map(|o| sheet.flaws_on(o).count()).sum();
                // On a large item, a flaw costs less than 15.
                let least = 100_usize.saturating_sub(15 * flaws);
                assert!((least..=100).contains(&score), "{item} {leather} {size}: {score}");
                assert_eq!(score == 100, flaws == 0, "{item} {leather} {size}: {score}");
            }
        }
    }
}

#[test]
fn work_continues_and_a_different_item_needs_a_yes() {
    let mut app = shop_game();
    buy(&mut app, sheet_offer("pull_up", "panel", Grade::Standard));
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    // Nothing is lost before the leather is used.
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "pull_up/standard".into() });
    assert_eq!((place(&app), work(&app).leather()), (Place::Bench, "pull_up"));
    play(&mut app, "cut", CAREFUL);
    let before = work(&app).clone();
    go(&mut app, Place::Choose);
    let mut app = restart_shop(app);
    assert_eq!(place(&app), Place::Choose);
    choose(&mut app, "key_fob", "pull_up/standard");
    let catalog = app.world().resource::<Catalog>();
    assert_eq!(catalog.on_bench, Some(("key_fob".into(), "pull_up/standard".into())));
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "pull_up/standard".into() });
    assert!(*work(&app) == before);
    go(&mut app, Place::Choose);
    let choice = app.world().resource::<Choice>();
    assert_eq!(choice.leather.as_deref(), Some("pull_up/standard"));

    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    assert_eq!(place(&app), Place::Leather);
    assert!(app.world().resource::<Screens>().is_open(Panel::Question));
    let question = app.world().resource::<Question>().clone();
    assert_eq!(question.title, "Stop the key fob?");
    act(&mut app, question.action);
    assert_eq!((place(&app), work(&app).leather()), (Place::Bench, "veg_tan"));
    assert_eq!(step(&app), "choose");
}

#[test]
fn practice_is_free_and_leaves_nothing() {
    let mut app = shop_game();
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    play(&mut app, "cut", CAREFUL);
    let before = work(&app).clone();
    go(&mut app, Place::Choose);
    let wallet = ("folding_wallet".to_string(), "carpincho".to_string());
    choose(&mut app, &wallet.0, &wallet.1);
    let choice = app.world().resource::<Choice>();
    let checked = choice.check_practice(app.world().resource::<Catalog>());
    assert_eq!(checked, Ok(wallet.clone()), "all is open in practice");
    act(&mut app, UiAction::StartPractice { item: wallet.0, leather: wallet.1 });
    assert!(app.world().resource::<StepView>().item.contains("practice"));
    play(&mut app, "cut", CAREFUL);
    let mut app = restart_shop(app);
    assert_eq!((place(&app), work(&app).item()), (Place::Bench, "folding_wallet"));
    play(&mut app, "end", CAREFUL);
    let result = app.world().resource::<ResultView>();
    assert!(result.practice && result.price.is_none() && result.quality > 0);
    assert_eq!(coins(&app), 50);
    assert_eq!(app.world().resource::<GoalsView>().count().0, 0, "practice gives no badges");
    assert!(app.world().resource::<Shelf>().items.is_empty());
    act(&mut app, UiAction::MakeAgain);
    assert_eq!((place(&app), work(&app).item()), (Place::Bench, "folding_wallet"));
    go(&mut app, Place::Choose);
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    assert!(*work(&app) == before, "practice does not change the item on the bench");
}

#[test]
fn better_tools_give_a_better_item() {
    let quality = |levels: &[ToolLevel]| {
        let mut app = shop_game();
        let rich = r#""coins":50"#;
        let text = save(&app).export().replace(rich, r#""coins":9000"#);
        app = with_shop(load(&text));
        for level in levels {
            let goods = app.world().resource::<ShopView>().tools.clone();
            for tool in goods.iter().filter(|tool| tool.locked.is_none()) {
                buy(&mut app, tool_offer(&tool.id, *level));
            }
        }
        let careless = Player { error_mm: 1.0, tension: 1.3 };
        make(&mut app, "key_fob", "veg_tan/scrap", careless)
    };
    let (basic, good) = (quality(&[]), quality(&[ToolLevel::Good]));
    let master = quality(&[ToolLevel::Good, ToolLevel::Master]);
    assert!(basic + 2 <= good && good + 2 <= master, "{basic} {good} {master}");
    assert!(master <= basic + 15, "{basic} {master}");
}

#[test]
fn the_items_from_before_the_shop_can_be_sold() {
    let mut app = game();
    for item in ["key_fob", "card_holder"] {
        start(&mut app, item, "veg_tan");
        play_to(&mut app, "end");
        go(&mut app, Place::Choose);
    }
    start(&mut app, "folding_wallet", "veg_tan");
    let mut app = restart_shop(app);
    assert_eq!(place(&app), Place::Choose, "the shop does not know the open wallet");
    let shelf = app.world().resource::<Shelf>().items.clone();
    assert_eq!(shelf.len(), 2);
    assert!(shelf.iter().all(|item| item.offer.is_some()));
    act(&mut app, UiAction::ShowItem(shelf[0].id.clone()));
    assert_eq!((place(&app), work(&app).item()), (Place::Result, "card_holder"));
    sell(&mut app);
    let mut app = restart_shop(app);
    assert_eq!(app.world().resource::<Shelf>().items.len(), 1);
    act(&mut app, UiAction::SellItem(shelf[1].id.clone()));
    assert!(app.world().resource::<Shelf>().items.is_empty());
    act(&mut app, UiAction::SellItem(shelf[1].id.clone()));
    assert_eq!(notice(&app), "This item is sold.");
}

#[test]
fn each_action_gives_one_output() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<Sold>().0.clear();
    act(&mut app, UiAction::Buy(tool_offer("mallet", ToolLevel::Good)));
    act(&mut app, UiAction::Buy(tool_offer("craft_knife", ToolLevel::Master)));
    act(&mut app, UiAction::NewScrap);
    let outputs: Vec<_> = app.world().resource::<Sold>().0.iter().map(|o| &o.0).collect();
    assert!(
        matches!(
            outputs[..],
            [
                Ok(ShopEvent::ToolBought { .. }),
                Err(ShopError::NotEnoughCoins { .. }),
                Ok(ShopEvent::NewFreeSheet { .. })
            ]
        ),
        "{outputs:?}"
    );
    assert!(notice(&app).contains("more coins"));
}

#[test]
fn the_shop_sells_what_this_version_can_use() {
    let app = shop_game();
    let view = app.world().resource::<ShopView>();
    assert_eq!((view.tools.len(), view.leathers.len()), (64, 24));
    let offers = |goods: &game_ui::view::Goods| -> Vec<Offer> {
        goods.rows.iter().flat_map(|row| row.offers.clone()).collect()
    };
    let all = view.tools.iter().chain(&view.leathers);
    for goods in all.clone() {
        assert!(offers(goods).len() >= 3, "{} has three prices", goods.name);
    }
    assert!(view.leathers.iter().all(|leather| leather.rows.len() > 1));
    assert!(view.scrap.as_ref().unwrap().contains("15 x 10 cm"));
}

#[test]
fn a_sold_item_goes_to_the_list_with_its_photo() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<SceneReady>().0 = true;
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    settle(&mut app);
    let wanted = *app.world().resource::<ItemPhoto>();
    let item = wanted.item.expect("the item has a number");
    assert!(wanted.is_missing);
    // The player sells the item before the photo is ready.
    let before = coins(&app);
    sell(&mut app);
    let sold = |app: &App| {
        let shelf = app.world().resource::<Shelf>();
        assert!(shelf.items.is_empty(), "the item is not on the shelf");
        let [item] = &shelf.sold[..] else { panic!("one item is sold: {:?}", shelf.sold) };
        item.clone()
    };
    let item_sold = sold(&app);
    assert_eq!((item_sold.name.as_str(), item_sold.buyer.as_str()), ("Key fob", "the shop"));
    assert_eq!(before + item_sold.price, coins(&app));
    let general = item_sold.picture.expect("the picture of a key fob");
    let png = tool_models::picture("mallet").expect("a small PNG file").to_vec();
    app.world_mut().write_message(NewSmallPhoto { item, png });
    settle(&mut app);
    assert!(sold(&app).picture.is_some_and(|photo| photo != general), "the photo of this item");
    let app = restart_shop(app);
    let general = app.world().resource::<Pictures>().get("key_fob");
    assert_ne!(sold(&app).picture, general, "the photo is in the save");
}

#[test]
fn practice_makes_no_photo() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<SceneReady>().0 = true;
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "veg_tan".into() });
    play(&mut app, "end", CAREFUL);
    settle(&mut app);
    assert_eq!(place(&app), Place::Result);
    assert_eq!(*app.world().resource::<ItemPhoto>(), ItemPhoto::default());
}

#[test]
fn the_3d_shelf_shows_an_item_of_the_shop() {
    let mut app = shop_game();
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    go(&mut app, Place::Shelf);
    settle(&mut app);
    let id = app.world().resource::<Shelf>().items[0].id.clone();
    let models = &app.world().resource::<ShelfModels>().0;
    assert!(models.get(&id).is_some_and(|model| !model.pieces.is_empty()));
}
