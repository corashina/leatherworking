//! Looks for places where the player cannot go on: no coins, no leather, a reload, an order.

use bevy::ui_widgets::Activate;
use game_ui::Panel;
use game_ui::amount::PlanView;
use game_ui::nav::Do;
use game_ui::view::{OrdersView, ShopView};
use shop::ecs::ShopCatalog;
use shop::{Mode, Shop};

use super::trade::{CAREFUL, coins, play, shop_game};
use super::*;
use crate::trade::OnBench;
use crate::views::ITEMS;

/// The game as the player gets it.
pub fn full_game() -> App {
    let mut app = shop_game();
    let mut stages = app.world_mut().resource_mut::<Stages>();
    (stages.levels, stages.things) = (true, true);
    settle(&mut app);
    app
}

/// Changes the shop in the save file, then loads it.
pub fn edit(app: &mut App, change: impl Fn(&mut serde_json::Value)) {
    let mut file: serde_json::Value = serde_json::from_str(&save(app).export()).unwrap();
    change(&mut file["shop"]);
    reload(app, &file.to_string());
}

/// The page is loaded again: only the save stays.
fn reload(app: &mut App, text: &str) {
    let new = SaveGame::import(&app.world().resource::<ShopCatalog>().0, text).unwrap();
    app.world_mut().resource_mut::<Save>().0 = new;
    app.insert_resource(OnBench::default());
    app.insert_resource(Choice::default());
    app.world_mut().remove_resource::<Bench>();
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(app);
}

pub fn reload_page(app: &mut App) {
    let text = save(app).export();
    reload(app, &text);
}

/// Uses a control of the screens.
pub fn click(app: &mut App, control: Do) {
    let entity = app.world_mut().spawn(control).id();
    app.world_mut().trigger(Activate { entity });
    app.world_mut().despawn(entity);
    settle(app);
}

fn shop_now(app: &App) -> &Shop {
    save(app).shop()
}

/// The main button of the leather screen can be used.
pub fn can_start(app: &App) -> Result<(), String> {
    let choice = app.world().resource::<Choice>();
    choice.check(app.world().resource::<Catalog>()).map(drop).map_err(|e| format!("{e:?}"))
}

/// The workshop has this level, and the player has many coins and no leather.
pub fn rich(app: &mut App, level: u8) {
    edit(app, |shop| {
        shop["level"] = level.into();
        shop["coins"] = 50_000.into();
        shop["job"] = serde_json::Value::Null;
        shop["sheets"] = serde_json::json!([]);
    });
}

/// Selects a level, buys what it needs and starts it. The error says where the player stops.
fn open_level(app: &mut App, item: &str) -> Result<(), String> {
    click(app, Do::PickLevel(item.into()));
    let choice = |app: &App| app.world().resource::<Choice>().leather.clone();
    if place(app) == Place::Leather && can_start(app).is_err() {
        let to_buy = app.world().resource::<Catalog>().to_buy.clone();
        let Some(to_buy) = to_buy.filter(|list| list.can_pay) else {
            return Err(format!("{item}: nothing to buy, {:?} {:?}", choice(app), can_start(app)));
        };
        click(app, Do::Send(UiAction::BuyAll(to_buy.offers)));
        can_start(app).map_err(|e| format!("{item}: bought, {:?} {e}", choice(app)))?;
    }
    if place(app) == Place::Leather {
        click(app, Do::Start);
    }
    if place(app) == Place::Bench { Ok(()) } else { Err(format!("{item}: {}", notice(app))) }
}

#[test]
fn work_before_the_first_cut_continues_after_a_reload() {
    let mut app = full_game();
    let mut problems = Vec::new();
    for item in ITEMS {
        rich(&mut app, 12);
        if let Err(error) = open_level(&mut app, item) {
            problems.push(error);
            continue;
        }
        let leather = work(&app).leather().to_string();
        go(&mut app, Place::Choose);
        // Practice does not change it.
        let choice = Choice { item: Some("key_fob".into()), leather: Some("veg_tan".into()) };
        app.insert_resource(choice);
        click(&mut app, Do::Practice);
        go(&mut app, Place::Choose);
        reload_page(&mut app);
        if let Err(error) = open_level(&mut app, item) {
            problems.push(error);
            continue;
        }
        assert_eq!(work(&app).leather(), leather);
        let first = step(&app).to_string();
        command(&mut app, Command::Play { until: None, player: CAREFUL });
        act(&mut app, UiAction::NextStep);
        if step(&app) == first {
            problems.push(format!("{item} in {leather} stops at the first step: {}", notice(&app)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_click_on_each_open_level_leads_to_its_work() {
    let mut app = full_game();
    let mut problems = Vec::new();
    for liked in [None, Some("veg_tan/scrap"), Some("sole_leather")] {
        for item in ITEMS {
            let level = app.world().resource::<ShopCatalog>().0.item_level(item).unwrap();
            rich(&mut app, level);
            if let Some(leather) = liked {
                click(&mut app, Do::SelectLeather(leather.into()));
            }
            if let Err(error) = open_level(&mut app, item) {
                problems.push(format!("workshop {level}, selected before {liked:?}: {error}"));
            }
            go(&mut app, Place::Choose);
        }
    }
    assert!(problems.is_empty(), "{} problems\n{}", problems.len(), problems.join("\n"));
}

struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % count.max(1) as u64) as usize
    }

    fn pick<T: Clone>(&mut self, list: &[T]) -> Option<T> {
        list.get(self.below(list.len())).cloned()
    }
}

/// One thing that a player can do now. Only controls that the screens show as active.
fn random_click(app: &mut App, r: &mut Random) -> String {
    if app.world().resource::<Screens>().is_open(Panel::Question) {
        let control = if r.below(2) == 0 { Do::Yes } else { Do::Close(Panel::Question) };
        let name = format!("{control:?}");
        click(app, control);
        return name;
    }
    if r.below(25) == 0 {
        reload_page(app);
        return "reload".into();
    }
    let mut controls: Vec<Do> = Vec::new();
    let place = place(app);
    let world = app.world();
    match place {
        Place::Choose => {
            let item = r.pick(&ITEMS).unwrap();
            let free = world.resource::<Stages>().free;
            if free {
                controls.push(Do::PickLevel(item.into()));
            }
            let orders = world.resource::<OrdersView>().orders.iter().filter(|_| !free);
            for order in orders.filter(|order| order.to_buy.as_ref().is_none_or(|b| b.can_pay)) {
                controls.push(Do::Send(UiAction::MakeOrder(order.id.clone())));
            }
            controls.push(Do::Send(UiAction::SetFreeMode(!free)));
            controls.push(Do::Go(Place::Shelf));
            // Free mode does not have these.
            if !free {
                controls.extend([Place::Shop, Place::Items].map(Do::Go));
            }
            controls.push(Do::Send(UiAction::StartExercise("practice_holes".into())));
        }
        Place::Leather => {
            let catalog = world.resource::<Catalog>();
            let leathers: Vec<_> = catalog.leathers.iter().map(|l| l.id.clone()).collect();
            controls.push(Do::SelectLeather(r.pick(&leathers).unwrap()));
            if can_start(app).is_ok() {
                controls.extend([Do::Start, Do::Start, Do::Start]);
            } else if let Some(buy) = catalog.to_buy.as_ref().filter(|buy| buy.can_pay) {
                let buy = Do::Send(UiAction::BuyAll(buy.offers.clone()));
                controls.extend([buy.clone(), buy]);
            }
            controls.extend([Place::Plan, Place::Plan].map(Do::Go));
            // Free mode does not have these.
            if !world.resource::<Stages>().free {
                controls.push(Do::Practice);
                controls.push(Do::Go(Place::Shop));
            }
            controls.push(Do::Go(Place::Choose));
        }
        Place::Shop => {
            let shop = world.resource::<ShopView>();
            let goods = shop.tools.iter().chain(&shop.leathers).filter(|g| g.locked.is_none());
            let offers = goods.flat_map(|g| &g.rows).flat_map(|row| &row.offers);
            let offers: Vec<_> = offers
                .filter(|o| !o.owned && o.price <= shop.coins)
                .map(|o| o.id.clone())
                .collect();
            for _ in 0..2 {
                controls.extend(r.pick(&offers).map(|id| Do::Send(UiAction::Buy(id))));
            }
            let items = &world.resource::<Shelf>().items;
            let sell: Vec<_> = items.iter().filter(|i| i.offer.is_some()).collect();
            controls.extend(r.pick(&sell).map(|i| Do::Send(UiAction::SellItem(i.id.clone()))));
            controls.extend([Do::Send(UiAction::NewScrap), Do::Go(Place::Choose)]);
        }
        Place::Plan => {
            let plan = world.resource::<PlanView>();
            for _ in 0..4 {
                let sheet = r.pick(&plan.sheets);
                controls.extend(sheet.map(|sheet| Do::PickSheet(sheet.id)));
            }
            let check = plan.check.as_ref().and_then(|check| check.to_buy.as_ref());
            if let Some(buy) = plan.tools.as_ref().or(check).filter(|buy| buy.can_pay) {
                let buy = Do::Send(UiAction::BuyAll(buy.offers.clone()));
                controls.extend([buy.clone(), buy.clone(), buy]);
            }
            if plan.ready {
                controls.extend([Do::Start, Do::Start]);
            }
            controls.push(Do::Go(Place::Choose));
        }
        Place::Shelf => {
            let items = &world.resource::<Shelf>().items;
            controls.extend(r.pick(items).map(|i| Do::Send(UiAction::ShowItem(i.id))));
            controls.push(Do::Go(Place::Choose));
        }
        Place::Items => {
            let groups = &world.resource::<game_ui::guide::Levels>().groups;
            let made: Vec<_> = groups.iter().flat_map(|group| &group.levels).collect();
            for _ in 0..3 {
                controls.extend(r.pick(&made).map(|level| Do::PickLevel(level.id.clone())));
            }
            controls.push(Do::Go(Place::Choose));
        }
        Place::Result => {
            let result = world.resource::<ResultView>();
            if result.order.is_none() {
                controls.push(Do::Send(UiAction::MakeAgain));
            }
            if result.sale.is_none() && result.order.is_none() {
                controls.push(Do::Send(UiAction::PutOnShelf));
            }
            if result.price.is_some() {
                controls.push(Do::Send(UiAction::Sell));
            }
            let next = world.resource::<game_ui::guide::LevelResult>().next.clone();
            controls.extend(next.map(Do::NextLevel));
            controls.push(Do::Go(Place::Choose));
        }
        Place::Bench => match r.below(13) {
            12 => controls.push(Do::Send(UiAction::StartOver)),
            0 => controls.push(Do::Go(Place::Choose)),
            1 => controls.push(Do::Send(UiAction::StepBack)),
            2 => controls.push(Do::Send(UiAction::NextStep)),
            3 => controls.push(Do::Send(UiAction::SkipStep)),
            n => {
                let player = Player { error_mm: r.below(4) as f32 * 0.6, tension: 1.2 };
                let until = (n > 8).then(|| "end".to_string());
                command(app, Command::Play { until: until.clone(), player });
                if self::place(app) == Place::Bench {
                    act(app, UiAction::NextStep);
                }
                return format!("play {until:?} {player:?}");
            }
        },
        _ => controls.push(Do::Go(Place::Choose)),
    }
    let control = r.pick(&controls).unwrap();
    let name = format!("{place:?} {control:?}");
    click(app, control);
    name
}

/// The player opens the unfinished item and completes it.
fn assert_can_continue(app: &mut App) {
    go(app, Place::Choose);
    let Some(job) = shop_now(app).job(Mode::Shop).cloned() else { return };
    if let Some(order) = job.order {
        click(app, Do::Send(UiAction::MakeOrder(order.to_string())));
    } else {
        click(app, Do::PickLevel(job.item.clone()));
    }
    if place(app) == Place::Leather {
        assert_eq!(can_start(app), Ok(()), "{job:?}");
        click(app, Do::Start);
    }
    assert_eq!(place(app), Place::Bench, "{job:?} {}", notice(app));
    play(app, "end", CAREFUL);
    assert_eq!(place(app), Place::Result, "{job:?} at {}: {}", step(app), notice(app));
}

/// The player can make a difficult item in free mode, then goes back to the normal game.
fn assert_free_mode_works(app: &mut App) {
    go(app, Place::Choose);
    click(app, Do::Send(UiAction::SetFreeMode(true)));
    let before = shop_now(app).clone();
    click(app, Do::SelectLeather("goatskin".into()));
    click(app, Do::PickLevel("shoulder_bag".into()));
    if place(app) == Place::Leather {
        assert_eq!(can_start(app), Ok(()));
        click(app, Do::Start);
    }
    assert_eq!(place(app), Place::Bench, "{}", notice(app));
    play(app, "end", CAREFUL);
    assert_eq!(place(app), Place::Result, "at {}: {}", step(app), notice(app));
    go(app, Place::Choose);
    click(app, Do::Send(UiAction::SetFreeMode(false)));
    assert!(*shop_now(app) == before, "free mode does not change the coins and the tools");
}

/// One customer can always be served, and pays.
fn assert_can_serve(app: &mut App) {
    go(app, Place::Choose);
    let before = coins(app);
    let orders = &app.world().resource::<OrdersView>().orders;
    let ready = orders.iter().find(|order| order.to_buy.is_none());
    let id = ready.unwrap_or_else(|| panic!("no order can start: {orders:?}")).id.clone();
    super::orders::finish_order(app, &id, CAREFUL);
    assert!(coins(app) > before);
}

/// The player earns coins with the free leather.
fn assert_can_earn(app: &mut App) {
    go(app, Place::Choose);
    let before = coins(app);
    click(app, Do::PickLevel("key_fob".into()));
    if place(app) == Place::Leather {
        click(app, Do::SelectLeather("veg_tan/scrap".into()));
        assert_eq!(can_start(app), Ok(()));
        click(app, Do::Start);
    }
    if app.world().resource::<Screens>().is_open(Panel::Question) {
        click(app, Do::Yes);
    }
    assert_eq!(place(app), Place::Bench, "{}", notice(app));
    play(app, "end", CAREFUL);
    assert_eq!(place(app), Place::Result, "at {}: {}", step(app), notice(app));
    click(app, Do::Send(UiAction::Sell));
    assert!(coins(app) > before);
}

fn random_player(seed: u64, level: u8, start_coins: u32) {
    let mut app = full_game();
    edit(&mut app, |shop| {
        (shop["level"], shop["coins"]) = (level.into(), start_coins.into());
    });
    let mut r = Random(seed);
    for round in 0..3 {
        let mut log = Vec::new();
        for _ in 0..40 {
            log.push(random_click(&mut app, &mut r));
        }
        let check = std::panic::AssertUnwindSafe(|| {
            assert_free_mode_works(&mut app);
            assert_can_continue(&mut app);
            assert_can_serve(&mut app);
            assert_can_earn(&mut app);
        });
        if std::panic::catch_unwind(check).is_err() {
            panic!("seed {seed}, round {round}:\n{}", log.join("\n"));
        }
    }
}

/// More players: `SEEDS=20 cargo test -p app clicks_everywhere`. This takes many minutes.
fn seeds(first: u64) -> std::ops::Range<u64> {
    let count = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    first..first + count
}

#[test]
fn a_new_player_who_clicks_everywhere_can_always_go_on() {
    seeds(0).for_each(|seed| random_player(seed, 1, 50));
}

#[test]
fn a_rich_player_who_clicks_everywhere_can_always_go_on() {
    seeds(100).for_each(|seed| random_player(seed, 5, 1500));
}

#[test]
fn the_player_can_start_a_bad_item_again() {
    let mut app = full_game();
    click(&mut app, Do::PickLevel("key_fob".into()));
    click(&mut app, Do::Start);
    play(&mut app, "stamp", Player { error_mm: 2.0, tension: 1.0 });
    app.world_mut().resource_mut::<Screens>().open(Panel::Menu);
    act(&mut app, UiAction::StartOver);
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"));
    assert!(!app.world().resource::<Screens>().is_open(Panel::Menu));
    play(&mut app, "end", CAREFUL);
    assert!(app.world().resource::<ResultView>().quality >= 60);

    // The bought sheet has no space for a second item, so the leather screen says what to buy.
    rich(&mut app, 6);
    open_level(&mut app, "folding_wallet").unwrap();
    play(&mut app, "mark", CAREFUL);
    act(&mut app, UiAction::StartOver);
    assert_eq!((place(&app), shop_now(&app).job(Mode::Shop)), (Place::Leather, None));
    assert_eq!(app.world().resource::<Choice>().item.as_deref(), Some("folding_wallet"));
    let catalog = app.world().resource::<Catalog>();
    assert!(catalog.to_buy.as_ref().is_some_and(|list| list.can_pay));
    let leather = app.world().resource::<Choice>().leather.clone().unwrap();
    assert!(catalog.leather(&leather).is_some(), "the leather is still selected: {leather}");
    assert_eq!(save(&app).part("work"), None, "the old work does not come back");

    // The same with an exercise and with practice.
    command(&mut app, Command::Exercise("practice_holes".into()));
    let first = step(&app).to_string();
    command(&mut app, Command::Play { until: None, player: CAREFUL });
    act(&mut app, UiAction::NextStep);
    act(&mut app, UiAction::StartOver);
    assert_eq!((work(&app).item(), step(&app)), ("practice_holes", first.as_str()));
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "veg_tan".into() });
    play(&mut app, "cut", CAREFUL);
    act(&mut app, UiAction::StartOver);
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"));
    assert!(app.world().resource::<StepView>().item.contains("practice"));
}

#[test]
fn an_item_that_cannot_start_does_not_stop_the_other_one() {
    let mut app = full_game();
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    play(&mut app, "cut", CAREFUL);
    act(&mut app, UiAction::Start { item: "card_holder".into(), leather: "veg_tan".into() });
    assert!(!app.world().resource::<Screens>().is_open(Panel::Question));
    assert!(!notice(&app).is_empty());
    assert_eq!(shop_now(&app).job(Mode::Shop).unwrap().item, "key_fob");
}

#[test]
fn the_list_of_own_items_selects_the_unfinished_one() {
    let mut app = full_game();
    act(&mut app, UiAction::Start { item: "coaster".into(), leather: "veg_tan/scrap".into() });
    go(&mut app, Place::Choose);
    reload_page(&mut app);
    go(&mut app, Place::Items);
    assert_eq!(app.world().resource::<Choice>().item.as_deref(), Some("coaster"));
}
