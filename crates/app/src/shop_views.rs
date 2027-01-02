//! Fills what the screens show from the shop: locks, goods, prices and the shelf.
//! These systems run only while `Stages::shop` is true. Then `views` does not fill them.

use bevy::prelude::*;
use craft::ecs::Bench;
use game_ui::view::*;
use game_ui::{Settings, Units};
use leather_data::catalog as data;
use shop::ecs::{Save, ShopCatalog, ShopOutput};
use shop::{Grade, Job, Mode, Shop, ShopError, ShopEvent, ToolLevel, customers};

use crate::flow::FlowSet;
use crate::missions::Faces;
use crate::orders::{order_line, show_order_offer, show_orders, thanks_line};
use crate::photos::Photos;
use crate::pictures::Pictures;
use crate::trade::{self, OnBench, leather_id, read_leather_id};
use crate::views::{ITEMS, LEATHERS, catalog_view, group_name, show_result};

/// Fills the screens from the shop.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShopViewsSet;

pub struct ShopViewsPlugin;

impl Plugin for ShopViewsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Known>().add_systems(
            Update,
            (
                read_shop,
                open_orders,
                select_work,
                (show_choice, keep_leather).chain(),
                (show_goods, show_shelf, show_price, show_orders, show_order_offer),
            )
                .chain()
                .in_set(ShopViewsSet)
                .after(FlowSet::Leave)
                .after(show_result)
                .run_if(is_open),
        );
    }
}

/// Orders start when this tier opens.
pub const ORDERS_TIER: u8 = 2;

pub fn is_open(stages: Res<Stages>) -> bool {
    stages.shop
}

/// The shop at the last change. `Save` changes with each stroke, but these views need it only
/// after a change of the shop.
#[derive(Resource, Default)]
pub struct Known(pub Option<Shop>);

fn read_shop(save: Res<Save>, stages: Res<Stages>, mut known: ResMut<Known>) {
    // Free mode fills the same views, so they must be new when the player comes back.
    if stages.is_changed() || save.is_changed() && known.0.as_ref() != Some(save.0.shop()) {
        known.0 = Some(save.0.shop().clone());
    }
}

/// The customers come after the first group of items, so the start of the game stays simple.
fn open_orders(known: Res<Known>, mut stages: ResMut<Stages>) {
    let open = known.0.as_ref().is_some_and(|shop| shop.open_tier() >= ORDERS_TIER);
    if stages.orders != open {
        stages.orders = open;
    }
}

/// After the player leaves the bench, the first screen has the unfinished item selected.
fn select_work(
    bench: Option<Res<Bench>>,
    on_bench: Res<OnBench>,
    known: Res<Known>,
    catalog: Res<ShopCatalog>,
    mut choice: ResMut<Choice>,
    mut was_open: Local<bool>,
) {
    let left = std::mem::replace(&mut *was_open, bench.is_some()) && bench.is_none();
    let job = known.0.as_ref().and_then(|shop| shop.job(Mode::Shop));
    if let Some(job) = job.filter(|_| left && on_bench.mode == Mode::Shop) {
        let shop = known.0.as_ref().expect("the job is from this shop");
        let leather = Some(job_leather(shop, &catalog.0, job, &on_bench));
        choice.set_if_neq(Choice { item: Some(job.item.clone()), leather });
    }
}

/// The id of the job's leather on the first screen. Before the first cut, the grade is the one that
/// the player selected. Practice and a reload can remove that, so it must be in the stock.
fn job_leather(shop: &Shop, catalog: &shop::Catalog, job: &Job, on_bench: &OnBench) -> Id {
    let selected = on_bench.grade.filter(|_| on_bench.mode == Mode::Shop);
    let grade =
        job.grade.or_else(|| trade::usable_grade(shop, catalog, &job.item, &job.leather, selected));
    leather_id(&job.leather, grade.unwrap_or(Grade::Scrap))
}

/// The items and leathers with their locks. They depend on the choice.
fn show_choice(
    known: Res<Known>,
    choice: Res<Choice>,
    on_bench: Res<OnBench>,
    catalog: Res<ShopCatalog>,
    pictures: Res<Pictures>,
    mut view: ResMut<Catalog>,
    mut ready: Local<Vec<[Vec<Id>; 2]>>,
) {
    if !(known.is_changed() || choice.is_changed() || on_bench.is_changed()) {
        return;
    }
    let Some(shop) = &known.0 else { return };
    if known.is_changed() || on_bench.is_changed() {
        let leathers = |item: &&str| {
            [
                ready_leathers(shop, &catalog.0, item, &on_bench),
                leathers_to_buy(shop, &catalog.0, item),
            ]
        };
        *ready = ITEMS.iter().map(leathers).collect();
    }
    *view = choice_view(shop, &catalog.0, &choice, &on_bench);
    for item in &mut view.items {
        item.picture = pictures.get(&item.id);
        let index = ITEMS.iter().position(|id| *id == item.id);
        [item.ready, item.can_buy] = index.map(|i| ready[i].clone()).unwrap_or_default();
    }
    for leather in &mut view.leathers {
        leather.picture = pictures.get(read_leather_id(&leather.id).0);
    }
}

/// The last sheet of a grade can go away. Then the same leather stays selected with its new id.
fn keep_leather(view: Res<Catalog>, mut choice: ResMut<Choice>) {
    let Some(id) = choice.leather.as_ref().filter(|id| view.leather(id).is_none()) else { return };
    let leather = read_leather_id(id).0;
    let same = view.leathers.iter().find(|view| read_leather_id(&view.id).0 == leather);
    if let Some(same) = same {
        choice.leather = Some(same.id.clone());
    }
}

/// The leathers that can start this item now. For the item on the bench, this is its leather.
/// Free scrap is last, because its items have a lower price.
fn ready_leathers(shop: &Shop, catalog: &shop::Catalog, item: &str, on_bench: &OnBench) -> Vec<Id> {
    if let Some(job) = shop.job(Mode::Shop).filter(|job| job.item == item) {
        return vec![job_leather(shop, catalog, job, on_bench)];
    }
    let mut ready: Vec<(bool, Id)> = Vec::new();
    for leather in LEATHERS {
        if trade::pieces(catalog, item, leather).is_empty()
            || shop.check_start(catalog, item, leather).is_err()
        {
            continue;
        }
        for grade in trade::grades(shop, leather) {
            if trade::has_leather(shop, catalog, item, leather, grade) {
                ready.push((grade == Grade::Scrap, leather_id(leather, grade)));
            }
        }
    }
    ready.sort_by_key(|(is_scrap, _)| *is_scrap);
    ready.into_iter().map(|(_, id)| id).collect()
}

/// The leathers that the player can buy for this item, the cheapest first. Each leather has the ids
/// of the first screen: one for each grade in the stock.
fn leathers_to_buy(shop: &Shop, catalog: &shop::Catalog, item: &str) -> Vec<Id> {
    let ids = |leather| {
        let grades = shown_grades(shop, catalog, leather);
        let ids: Vec<_> = grades.into_iter().map(|grade| leather_id(leather, grade)).collect();
        if ids.is_empty() { vec![leather.to_string()] } else { ids }
    };
    trade::leathers_to_buy(shop, catalog, item).into_iter().flat_map(ids).collect()
}

/// The grades that the player has, without sheets that are too small for all items.
fn shown_grades(shop: &Shop, catalog: &shop::Catalog, leather: &str) -> Vec<Grade> {
    trade::grades(shop, leather)
        .filter(|grade| *grade == Grade::Scrap || !is_used_up(shop, catalog, leather, *grade))
        .collect()
}

fn choice_view(
    shop: &Shop,
    catalog: &shop::Catalog,
    choice: &Choice,
    on_bench: &OnBench,
) -> Catalog {
    let leather = choice.leather.as_deref().map_or(LEATHERS[0], |id| read_leather_id(id).0);
    let mut view = catalog_view(leather);
    let job = shop.job(Mode::Shop);
    for item in &mut view.items {
        item.locked = item_lock(shop, catalog, &item.id, leather);
        // The refusal is for each grade of the leather.
        item.not_suitable = std::mem::take(&mut item.not_suitable)
            .into_iter()
            .flat_map(|(leather, why)| {
                let ids = Grade::SOLD.into_iter().chain([Grade::Scrap]);
                let ids = ids.map(|grade| leather_id(&leather, grade)).chain([leather.clone()]);
                ids.map(|id| (id, why.clone())).collect::<Vec<_>>()
            })
            .collect();
    }
    let item = choice.item.as_deref();
    view.leathers = std::mem::take(&mut view.leathers)
        .into_iter()
        .flat_map(|leather| {
            let cut = job
                .filter(|job| Some(job.item.as_str()) == item && job.leather == leather.id)
                .and_then(|job| job.grade);
            leather_choices(shop, catalog, leather, item, cut)
        })
        .collect();
    view.order = order_line(shop, catalog);
    view.on_bench = job.map(|job| (job.item.clone(), job_leather(shop, catalog, job, on_bench)));
    let is_on_bench = job.is_some_and(|job| Some(job.item.as_str()) == item);
    view.to_buy =
        item.filter(|_| !is_on_bench).and_then(|item| trade::to_buy(shop, catalog, item, leather));
    view
}

fn item_lock(shop: &Shop, catalog: &shop::Catalog, item: &str, leather: &str) -> Option<String> {
    let tier = catalog.facts().items.get(item)?.tier;
    if tier > shop.open_tier() {
        let next = next_tier(shop, catalog).filter(|_| tier == shop.open_tier() + 1);
        return Some(next.map_or_else(
            || ShopError::TierClosed { tier }.to_string(),
            |next| format!("{} You have {} of {}.", next.text, next.done, next.needed),
        ));
    }
    match shop.check_start(catalog, item, leather) {
        Err(error @ ShopError::MissingTools(_)) => Some(trade::explain(&error)),
        _ => None,
    }
}

/// One entry for each grade that the player has. `cut`: the pieces of the item on the bench are
/// already cut from this grade.
fn leather_choices(
    shop: &Shop,
    catalog: &shop::Catalog,
    leather: LeatherView,
    item: Option<&str>,
    cut: Option<Grade>,
) -> Vec<LeatherView> {
    let tier = catalog.facts().leathers.get(&leather.id).copied().unwrap_or(1);
    let locked = |reason: String| LeatherView { locked: Some(reason), ..leather.clone() };
    if tier > shop.open_tier() {
        return vec![locked(ShopError::TierClosed { tier }.to_string())];
    }
    let grades: Vec<_> = match cut {
        Some(grade) => vec![grade],
        None => shown_grades(shop, catalog, &leather.id),
    };
    if grades.is_empty() {
        let reason = "You have no sheet of it. The shop sells it.".into();
        return vec![LeatherView { for_sale: true, ..locked(reason) }];
    }
    let entry = |grade: Grade| {
        // An unsuitable leather has its own reason.
        let fits = |item| {
            trade::pieces(catalog, item, &leather.id).is_empty()
                || trade::has_leather(shop, catalog, item, &leather.id, grade)
        };
        let lock = match grade {
            Grade::Scrap => "The free scrap is too small for this item. The shop sells sheets.",
            _ => "Your sheets are too small for this item. The shop sells larger ones.",
        };
        let locked = cut.is_none() && !item.is_none_or(fits);
        LeatherView {
            id: leather_id(&leather.id, grade),
            name: format!("{}, {}", leather.name, grade_name(grade)),
            locked: locked.then(|| lock.into()),
            for_sale: locked,
            about: LeatherAbout {
                // The player buys a new sheet, so the grade of the small one does not count.
                grade: (!locked).then(|| grade_name(grade).into()),
                price: price_change(catalog, grade).filter(|_| !locked),
                ..leather.about.clone()
            },
            ..leather.clone()
        }
    };
    grades.into_iter().map(entry).collect()
}

/// True when no item of this version fits on the sheets of this grade.
fn is_used_up(shop: &Shop, catalog: &shop::Catalog, leather: &str, grade: Grade) -> bool {
    !ITEMS.iter().any(|item| {
        !trade::pieces(catalog, item, leather).is_empty()
            && trade::has_leather(shop, catalog, item, leather, grade)
    })
}

fn grade_name(grade: Grade) -> &'static str {
    match grade {
        Grade::Scrap => "free scrap",
        Grade::Standard => "standard",
        Grade::Select => "select",
        Grade::Prime => "prime",
    }
}

fn price_change(catalog: &shop::Catalog, grade: Grade) -> Option<String> {
    let factor = catalog.prices().grades.get(&grade).map_or(1.0, |g| g.sale_factor);
    match ((factor - 1.0) * 100.0).round() as i32 {
        0 => None,
        more @ 1.. => Some(format!("The price of the item is {more}% higher.")),
        less => Some(format!("The price of the item is {}% lower.", -less)),
    }
}

/// `None` when this version has no harder item.
fn next_tier(shop: &Shop, catalog: &shop::Catalog) -> Option<NextTier> {
    let (done, needed) = shop.unlock_progress(catalog)?;
    if trade::items_of_tier(catalog, shop.open_tier() + 1).is_empty() {
        return None;
    }
    let quality = catalog.prices().unlock_quality;
    let items = trade::items_of_tier(catalog, shop.open_tier());
    let times = if needed == 2 { "twice".into() } else { format!("{needed} times") };
    let tries = catalog.prices().unlock_tries;
    let text = format!(
        "Make a {items} {times} with quality {quality} or more, or {tries} times with any quality."
    );
    Some(NextTier { text, done: done.min(needed), needed })
}

/// The goods have the pictures of the tool book.
fn show_goods(
    known: Res<Known>,
    catalog: Res<ShopCatalog>,
    book: Res<ToolBook>,
    settings: Res<Settings>,
    mut view: ResMut<ShopView>,
    mut units: Local<Units>,
) {
    let changed = std::mem::replace(&mut *units, settings.units) != settings.units;
    let Some(shop) = known.0.as_ref().filter(|_| known.is_changed() || changed) else { return };
    *view = shop_view(shop, &catalog.0, *units);
    let ShopView { tools, leathers, .. } = &mut *view;
    for (goods, pages) in [(tools, &book.tools), (leathers, &book.leathers)] {
        for one in goods {
            let page = pages.iter().find(|page| page.id == one.id);
            one.picture = page.and_then(|page| page.picture.clone());
        }
    }
}

fn shop_view(shop: &Shop, catalog: &shop::Catalog, units: Units) -> ShopView {
    let tier_lock =
        |tier: u8| (tier > shop.open_tier()).then(|| ShopError::TierClosed { tier }.to_string());
    let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    let tools = data().tools.iter().filter(|tool| is_used(catalog, &tool.id)).map(|tool| Goods {
        id: tool.id.clone(),
        name: tool.name.clone(),
        group: group_name(tool.group).into(),
        text: format!("{} A better one makes clean work easier.", tool.purpose),
        locked: catalog.tool_tier(&tool.id).and_then(tier_lock),
        columns: words(&["Basic", "Good", "Master"]),
        rows: vec![GoodsRow {
            name: String::new(),
            offers: ToolLevel::ALL
                .into_iter()
                .filter_map(|level| {
                    Some(Offer {
                        id: trade::tool_offer(&tool.id, level),
                        price: catalog.tool_cost(&tool.id, level)?,
                        owned: shop.tool_level(&tool.id).is_some_and(|owned| owned >= level),
                    })
                })
                .collect(),
        }],
        ..default()
    });
    let leathers = LEATHERS.iter().filter_map(|id| data().leather(id)).map(|leather| Goods {
        id: leather.id.clone(),
        name: leather.name.clone(),
        group: "Leather".into(),
        text: format!(
            "{} Select and prime leather have fewer flaws, and their items have a higher price.",
            leather.used_for
        ),
        locked: catalog.facts().leathers.get(&leather.id).copied().and_then(tier_lock),
        stock: stock_line(shop, catalog, &leather.id),
        columns: words(&["Standard", "Select", "Prime"]),
        rows: sheet_rows(catalog, &leather.id, units),
        ..default()
    });
    let scrap = shop.scrap();
    let scrap_name = data().leather(&scrap.leather).map_or("", |leather| &leather.name);
    let used = if scrap.used.is_empty() { "" } else { " A part of it is used." };
    ShopView {
        coins: shop.coins(),
        next: next_tier(shop, catalog),
        tools: tools.collect(),
        leathers: leathers.collect(),
        scrap: Some(format!("{scrap_name}, {}.{used}", units.size(scrap.size_mm))),
    }
}

/// True when an item of this version uses the tool. The shop does not sell a tool without a use.
fn is_used(catalog: &shop::Catalog, tool: &String) -> bool {
    ITEMS.iter().filter_map(|item| catalog.facts().items.get(*item)).any(|item| {
        let needs = LEATHERS.iter().filter_map(|leather| item.leathers.get(*leather));
        item.optional_tools.contains(tool) || needs.into_iter().any(|n| n.tools.contains(tool))
    })
}

/// The sizes that hold a full item of this version.
fn sheet_rows(catalog: &shop::Catalog, leather: &str, units: Units) -> Vec<GoodsRow> {
    let sizes = catalog.prices().leathers.get(leather).map_or(&[][..], |l| &l.sheets);
    let row = |size: &String| {
        let items = ITEMS.iter().filter(|i| catalog.sheets_needed(i, leather, size) == Some(1));
        let mm = *catalog.prices().sheets.get(size)?;
        let offer = |grade| {
            let price = catalog.sheet_cost(leather, size, grade)?;
            Some(Offer { id: trade::sheet_offer(leather, size, grade), price, owned: false })
        };
        let offers = Grade::SOLD.into_iter().filter_map(offer).collect();
        let name = format!("{}, {}", units.size(mm), units.area(mm[0] * mm[1]));
        (items.count() > 0).then_some(GoodsRow { name, offers })
    };
    sizes.iter().filter_map(row).collect()
}

/// For example `You have: 1 standard, 2 prime.`
fn stock_line(shop: &Shop, catalog: &shop::Catalog, leather: &str) -> Option<String> {
    let count = |grade: Grade| {
        let sheets = shop.sheets().iter().filter(|s| s.leather == leather && s.grade == grade);
        (sheets.count(), grade)
    };
    let have = Grade::SOLD
        .into_iter()
        .map(count)
        .filter(|(count, grade)| *count > 0 && !is_used_up(shop, catalog, leather, *grade));
    let have: Vec<_> = have.map(|(count, g)| format!("{count} {}", grade_name(g))).collect();
    (!have.is_empty()).then(|| format!("You have: {}.", have.join(", ")))
}

/// The newest item is first. A sold item without a photo shows the picture of its kind.
fn show_shelf(
    known: Res<Known>,
    save: Res<Save>,
    catalog: Res<ShopCatalog>,
    pictures: Res<Pictures>,
    mut photos: ResMut<Photos>,
    mut images: ResMut<Assets<Image>>,
    mut view: ResMut<Shelf>,
) {
    // A new photo does not change the shop.
    let is_new = known.is_changed() || photos.is_changed();
    let Some(shop) = known.0.as_ref().filter(|_| is_new) else { return };
    let photos = photos.bypass_change_detection();
    let mut shelf = Shelf::default();
    for made in shop.made().iter().rev() {
        let name = trade::item_name(&made.item);
        let leather = data()
            .leather(&made.leather)
            .map_or_else(|| made.leather.clone(), |l| l.name.to_lowercase());
        let quality = made.quality;
        let picture = photos.get(&save.0, made.id, &mut images);
        if let Some(price) = made.sold_for {
            let customer = made.customer.as_ref().and_then(|id| customers().get(id));
            shelf.sold.push(SoldItem {
                name,
                leather,
                quality,
                picture: picture.or_else(|| pictures.get(&made.item)),
                price,
                buyer: customer.map_or_else(|| "the shop".into(), |c| c.name.clone()),
            });
        } else {
            let offer = shop.offer(&catalog.0, made.id).ok();
            let id = made.id.to_string();
            shelf.items.push(ShelfItem { id, name, leather, quality, picture, offer });
        }
    }
    *view = shelf;
}

/// `views` fills the other parts of the result.
fn show_price(
    known: Res<Known>,
    faces: Res<Faces>,
    on_bench: Res<OnBench>,
    catalog: Res<ShopCatalog>,
    mut outputs: MessageReader<ShopOutput>,
    mut view: ResMut<ResultView>,
) {
    let made = on_bench.made.zip(known.0.as_ref());
    let mut thanks = view.sale.as_ref().and_then(|sale| sale.thanks.clone());
    for ShopOutput(result) in outputs.read() {
        if let (Ok(ShopEvent::Delivered { made, all_met, .. }), Some(shop)) = (result, &known.0) {
            thanks = thanks_line(shop, *made, *all_met)
                .map(|(name, words)| format!("{name}: \"{words}\""));
        }
    }
    let sold = made.and_then(|(id, shop)| shop.made().iter().find(|made| made.id == id));
    let sale = sold.and_then(|made| {
        Some(Sale {
            price: made.sold_for?,
            thanks,
            face: made.customer.as_ref().and_then(|customer| faces.get(customer)),
            happy: made.goal_met,
            gift: on_bench.gift_for(made.id).cloned(),
        })
    });
    if view.sale != sale {
        view.sale = sale;
    }
    let price = made.and_then(|(made, shop)| shop.offer(&catalog.0, made).ok());
    let practice = on_bench.mode == Mode::Practice;
    if (view.price, view.practice) != (price, practice) {
        (view.price, view.practice) = (price, practice);
    }
}
