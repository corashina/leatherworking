//! The shop in the game: the leather of each item, the finished items and the sale.
//!
//! `flow` calls this only while `Stages::shop` is true. `shop` has the rules. All shop actions of
//! the player go through `Trade::act`, so each one gives one `ShopOutput`.

use bevy::prelude::*;
use craft::{ItemWork, Run};
use game_ui::guide::FindView;
use game_ui::nav::Question;
use game_ui::view::{Notice, Stages, StepView, ToBuy};
use game_ui::{Place, Screens, UiAction};
use leather_core::Point;
use leather_data::catalog as data;
use shop::ecs::{ShopCatalog, ShopOutput};
use shop::{
    Catalog, Grade, Job, Layout, Mode, PlaceError, SaveGame, Sheet, Shop, ShopAction, ShopError,
    ShopEvent, SizeMm, ToolLevel, find_layout, pack, work_part,
};

use crate::exercises::is_exercise;
use crate::orders::details;
use crate::own_sheet;
use crate::save::{self, Made};
use crate::shop_views::ORDERS_TIER;
use crate::views::{ITEMS, LEATHERS};

pub struct TradePlugin;

impl Plugin for TradePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OnBench>()
            .add_systems(Update, close_news.run_if(resource_changed::<Screens>));
    }
}

/// The start of the line about a new tier.
const NEWS: &str = "New: you can make";

/// The line about a new tier is only for the result screen. Other notices stay.
fn close_news(screens: Res<Screens>, mut notice: ResMut<Notice>) {
    let is_news = notice.0.as_ref().is_some_and(|line| line.starts_with(NEWS));
    if is_news && screens.place() != Place::Result {
        notice.0 = None;
    }
}

/// What the shop knows about the item on the bench.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct OnBench {
    pub mode: Mode,
    /// The grade that the player selected. The leather leaves the stock after the layout step.
    pub grade: Option<Grade>,
    /// The id of a finished item.
    pub made: Option<u32>,
    /// The tier that this finished item opened.
    pub opened: Option<u8>,
    /// The parcel of the customer for the last delivery, with the id of the item.
    pub gift: Option<(u32, FindView)>,
}

impl OnBench {
    pub fn gift_for(&self, made: u32) -> Option<&FindView> {
        self.gift.as_ref().filter(|(id, _)| *id == made).map(|(_, gift)| gift)
    }
}

impl Default for OnBench {
    fn default() -> Self {
        Self { mode: Mode::Shop, grade: None, made: None, opened: None, gift: None }
    }
}

/// A finished item of the shop that is not sold.
pub fn read_shop_item(save: &SaveGame, id: &str) -> Result<ItemWork, String> {
    let records = id.parse().ok().and_then(|id| save.part(&shop::item_part(id)));
    ItemWork::from_text(records.ok_or("This item is not in the save.")?)
}

/// Why an item cannot start.
#[derive(Clone, Debug, PartialEq)]
pub enum CannotStart {
    /// A line for the player.
    Reason(String),
    /// A different item is on the bench, and its leather would be lost.
    OtherItem(String),
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Trade<'w> {
    stages: Res<'w, Stages>,
    pub catalog: Res<'w, ShopCatalog>,
    pub on_bench: ResMut<'w, OnBench>,
    question: ResMut<'w, Question>,
    outputs: MessageWriter<'w, ShopOutput>,
}

impl Trade<'_> {
    pub fn is_open(&self) -> bool {
        self.stages.shop
    }

    /// The shop knows this work. An exercise is free and does not go to the shop.
    pub fn has(&self, work: &ItemWork) -> bool {
        self.is_open() && !is_exercise(work)
    }

    pub fn mode(&self) -> Mode {
        self.on_bench.mode
    }

    /// The part of the save that has this work.
    pub fn work_name(&self, work: &ItemWork) -> String {
        if self.has(work) { work_part(self.mode()).into() } else { save::old_work_name(work) }
    }

    pub fn act(&mut self, save: &mut SaveGame, action: ShopAction) -> Result<ShopEvent, ShopError> {
        let result = save.act(&self.catalog.0, action);
        self.outputs.write(ShopOutput(result.clone()));
        result
    }

    /// The points of help from the tools in the current step.
    pub fn help_points(&self, save: &SaveGame, work: &ItemWork) -> f32 {
        if self.stages.free && !is_exercise(work) {
            return crate::tool_help::best_points(work, &self.catalog.0);
        }
        if !self.has(work) {
            return 0.0;
        }
        crate::tool_help::points(work, save.shop(), &self.catalog.0, self.mode())
    }

    /// Adds what the shop knows to the step: practice, and the level of the tool.
    pub fn name_step(&self, save: &SaveGame, work: &ItemWork, view: &mut StepView) {
        if !self.has(work) {
            return;
        }
        if self.mode() == Mode::Practice {
            view.item.push_str(" (practice)");
            return;
        }
        if let Some(name) = self.customer_name(save, work) {
            view.item.push_str(&format!(" for {name}"));
        }
        if let Some(line) = self.wish_line(save, work) {
            view.note =
                Some(view.note.take().map_or(line.clone(), |note| format!("{note} {line}")));
        }
        let tool = work.step().and_then(|step| step.tools.first());
        let level = tool.and_then(|tool| save.shop().tool_level(tool));
        if let Some(level) = level.filter(|level| *level > ToolLevel::Basic) {
            view.tool = format!("{}, {}", view.tool, level_id(level));
        }
    }

    /// Opens a job for this item, or continues the same job.
    /// `leather` is an id of the first screen. See `leather_id`.
    pub fn start(
        &mut self,
        save: &mut SaveGame,
        item: &str,
        leather: &str,
        mode: Mode,
    ) -> Result<(), CannotStart> {
        let (leather, grade) = read_leather_id(leather);
        let grade = usable_grade(save.shop(), &self.catalog.0, item, leather, grade).or(grade);
        let same = |job: &&Job| (job.item.as_str(), job.leather.as_str()) == (item, leather);
        if let Some(job) = save.shop().job(mode).filter(same) {
            *self.on_bench = OnBench { mode, grade: job.grade.or(grade), ..default() };
            return Ok(());
        }
        // First the check, so the player does not lose an item for one that cannot start.
        let shop = save.shop();
        if mode == Mode::Shop {
            shop.check_start(&self.catalog.0, item, leather)
                .map_err(|error| CannotStart::Reason(explain(&error)))?;
            if !grade.is_some_and(|g| has_leather(shop, &self.catalog.0, item, leather, g)) {
                return Err(CannotStart::Reason(NO_LEATHER.into()));
            }
            // Unused leather is still in the stock.
            if let Some(job) = shop.job(mode).filter(|job| job.grade.is_some()) {
                return Err(CannotStart::OtherItem(item_name(&job.item)));
            }
        }
        if shop.job(mode).is_some() {
            let _ = self.act(save, ShopAction::GiveUp { mode });
        }
        let (item, leather) = (item.to_string(), leather.to_string());
        let action = match mode {
            Mode::Shop => ShopAction::Start { item, leather },
            Mode::Practice => ShopAction::StartPractice { item, leather, tools: ToolLevel::Master },
        };
        self.act(save, action).map_err(|error| CannotStart::Reason(explain(&error)))?;
        *self.on_bench = OnBench { mode, grade, ..default() };
        Ok(())
    }

    /// Asks before the item on the bench is lost.
    pub fn ask_to_replace(&mut self, other: &str, item: &str, leather: &str) {
        let other = other.to_lowercase();
        *self.question = Question {
            title: format!("Stop the {other}?"),
            text: format!(
                "The {other} on the bench is not finished. If you stop it, you lose its leather."
            ),
            yes: format!("Stop the {other}"),
            action: UiAction::Replace { item: item.into(), leather: leather.into() },
        };
    }

    pub fn give_up(&mut self, save: &mut SaveGame, mode: Mode) {
        // The player can say yes only while there is a job.
        let _ = self.act(save, ShopAction::GiveUp { mode });
    }

    /// The leather for the first screen after the player bought what the item needs. The leather
    /// before can be a scrap that is too small.
    pub fn leather_to_use(&self, save: &SaveGame, item: &str, leather: &str) -> Option<String> {
        let (leather, grade) = read_leather_id(leather);
        let grade = usable_grade(save.shop(), &self.catalog.0, item, leather, grade)?;
        Some(leather_id(leather, grade))
    }

    /// Puts the sheet of the player on the bench. Gives `false` when the patterns of `work` are
    /// already on a sheet of another grade. Then the work must start again.
    pub fn lay_sheet(&mut self, save: &mut SaveGame, work: &mut ItemWork) -> bool {
        let job = save.shop().job(Mode::Shop).filter(|job| job.grade.is_none());
        let (Some(_), Mode::Shop, Some(grade)) = (job, self.mode(), self.on_bench.grade) else {
            return true;
        };
        let leather = work.leather().to_string();
        let sheets = |save: &SaveGame| -> Vec<Sheet> {
            let sheets = stock(save.shop(), &leather).filter(|sheet| sheet.grade == grade);
            sheets.cloned().collect()
        };
        let mut own = sheets(save);
        if work.hide().is_some_and(|hide| own.iter().any(|sheet| sheet.id == hide.id)) {
            return true;
        }
        let mut hide = own_sheet::hide(work, &own.iter().collect::<Vec<_>>());
        if hide.is_none() && grade == Grade::Scrap {
            new_free_sheet(save, &self.catalog.0, Mode::Shop);
            own = sheets(save);
            hide = own_sheet::hide(work, &own.iter().collect::<Vec<_>>());
        }
        hide.is_none_or(|hide| work.set_hide(hide).is_ok())
    }

    /// Takes the leather from the stock at the end of the layout step. The error is for the player.
    pub fn use_leather(&mut self, save: &mut SaveGame, work: &ItemWork) -> Result<(), String> {
        let mode = self.mode();
        let Some(job) = save.shop().job(mode).filter(|job| job.grade.is_none()) else {
            return Ok(());
        };
        let (item, leather) = (job.item.clone(), job.leather.clone());
        let pieces = pieces(&self.catalog.0, &item, &leather).to_vec();
        if mode == Mode::Practice {
            let sheet = save.shop().job_sheets(mode).next().ok_or(NO_LEATHER)?;
            for outlines in pack(&pieces, sheet.size_mm).ok_or(NO_LEATHER)? {
                new_free_sheet(save, &self.catalog.0, mode);
                let sheet = save.shop().job_sheets(mode).next().ok_or(NO_LEATHER)?.id;
                self.cut_from(save, sheet, outlines)?;
            }
            return Ok(());
        }
        let own = work.hide().and_then(|hide| {
            let sheet = stock(save.shop(), &leather).find(|sheet| sheet.id == hide.id)?;
            Some((sheet.id, own_sheet::outlines(work, hide, sheet)))
        });
        if let Some((sheet, outlines)) = own {
            let outlines = outlines.map_err(|error| match error {
                PlaceError::NoSpace => {
                    "The patterns are too near to each other or to a used part. Click a pattern to send it back."
                }
                _ => "A pattern is not fully on the leather.",
            })?;
            return self.cut_from(save, sheet, outlines);
        }
        let grade = self.on_bench.grade.ok_or(NO_LEATHER)?;
        let mut layout = find_in_stock(save.shop(), &pieces, &leather, grade);
        if layout.is_none() && grade == Grade::Scrap {
            new_free_sheet(save, &self.catalog.0, mode);
            layout = find_in_stock(save.shop(), &pieces, &leather, grade);
        }
        for (sheet, outlines) in layout.ok_or(NO_LEATHER)? {
            self.cut_from(save, sheet, outlines)?;
        }
        Ok(())
    }

    fn cut_from(
        &mut self,
        save: &mut SaveGame,
        sheet: u32,
        outlines: Vec<Vec<Point>>,
    ) -> Result<(), String> {
        let action = ShopAction::UseLeather { mode: self.mode(), sheet, outlines };
        self.act(save, action).map(drop).map_err(|error| explain(&error))
    }

    /// The item is complete. Its records go from the bench to the shelf. Practice leaves nothing.
    /// Gives a line for the player when new items are open.
    pub fn finish(&mut self, save: &mut SaveGame, work: &ItemWork, run: &Run) -> Option<String> {
        let mode = self.mode();
        save.set_part(work_part(mode), work.to_text());
        save::close_work(save);
        let (parts, details) = (work.part_scores(), details(work, Some(run)));
        let result = self.act(save, ShopAction::Finish { mode, parts, details });
        match result {
            Ok(ShopEvent::Finished { made, opened_tier, .. }) => {
                self.on_bench.made = Some(made);
                self.on_bench.opened = opened_tier;
                // The result of a level has its own place for the news.
                let tier = opened_tier.filter(|_| !self.stages.levels)?;
                new_items_line(save.shop(), &self.catalog.0, tier)
            }
            Ok(_) => None,
            Err(error) => Some(explain(&error)),
        }
    }

    /// The finished item that the player looks at.
    pub fn show(&mut self, save: &SaveGame, id: &str) -> Result<ItemWork, String> {
        let made =
            id.parse().ok().and_then(|id: u32| save.shop().made().iter().find(|m| m.id == id));
        let made = made.ok_or(ShopError::NoItem.to_string())?;
        if made.sold_for.is_some() {
            return Err(ShopError::AlreadySold.to_string());
        }
        let work = read_shop_item(save, id)?;
        *self.on_bench = OnBench { grade: Some(made.grade), made: Some(made.id), ..default() };
        Ok(work)
    }

    /// `None`: the item on the result screen.
    pub fn sell(&mut self, save: &mut SaveGame, id: Option<&str>) -> Result<(), String> {
        let made = id.map_or(self.on_bench.made, |id| id.parse().ok());
        let made = made.ok_or(ShopError::NoItem.to_string())?;
        self.act(save, ShopAction::Sell { made }).map(drop).map_err(|error| explain(&error))
    }

    pub fn buy(&mut self, save: &mut SaveGame, id: &str) -> Result<(), String> {
        let action = read_offer_id(id).ok_or("The shop does not sell this.")?;
        self.act(save, action).map(drop).map_err(|error| explain(&error))
    }

    pub fn new_scrap(&mut self, save: &mut SaveGame) {
        let _ = self.act(save, ShopAction::NewFreeSheet { mode: Mode::Shop });
    }

    /// Nothing is on the bench after a load. The grade is for the unfinished item of the shop.
    pub fn close(&mut self, save: &SaveGame) {
        // Without the shop, a leather has no grade.
        let grade = save::read_grade(save).filter(|_| self.is_open());
        *self.on_bench = OnBench { grade, ..default() };
    }

    /// Reads which job the open work belongs to. False: the shop does not know this work.
    pub fn load(&mut self, save: &SaveGame, part: &str, work: &ItemWork) -> bool {
        let mode = if part == work_part(Mode::Practice) { Mode::Practice } else { Mode::Shop };
        let same = (work.item(), work.leather());
        let job = save.shop().job(mode).filter(|j| (j.item.as_str(), j.leather.as_str()) == same);
        let Some(job) = job.filter(|_| part == work_part(mode)) else { return false };
        let grade = job.grade.or_else(|| save::read_grade(save));
        *self.on_bench = OnBench { mode, grade, ..default() };
        true
    }

    /// The items from the version without a shop go to the shelf of the shop.
    pub fn take_old_items(&self, save: &mut SaveGame, made: &mut Made) {
        made.0.retain(|old| {
            let Ok(work) = save::read_made(save, &old.id.to_string()) else { return true };
            let (parts, text) = (work.part_scores(), work.to_text());
            let details = details(&work, None);
            save.add_old_item(&self.catalog.0, &old.item, &old.leather, parts, details, text);
            save::remove_made(save, old.id);
            false
        });
    }
}

const NO_LEATHER: &str = "You do not have enough leather for this item. The shop sells it.";

/// The game does this without a question, so it makes no sound.
fn new_free_sheet(save: &mut SaveGame, catalog: &Catalog, mode: Mode) {
    let _ = save.act(catalog, ShopAction::NewFreeSheet { mode });
}

/// The error with the names of the tools.
pub fn explain(error: &ShopError) -> String {
    match error {
        ShopError::MissingTools(tools) => {
            let name = |id: &String| {
                data().tool(id).map_or_else(|| id.clone(), |tool| tool.name.to_lowercase())
            };
            let names: Vec<_> = tools.iter().map(name).collect();
            format!("Buy these tools first: {}.", names.join(", "))
        }
        _ => error.to_string(),
    }
}

pub fn item_name(id: &str) -> String {
    data().item(id).map_or_else(|| id.into(), |item| item.name.clone())
}

/// The items of a tier that this version of the game has. For example `card holder`.
pub fn items_of_tier(catalog: &Catalog, tier: u8) -> String {
    let items = ITEMS.iter();
    let items = items.filter(|id| catalog.facts().items.get(**id).is_some_and(|i| i.tier == tier));
    let mut names: Vec<_> = items.map(|id| item_name(id).to_lowercase()).collect();
    let last = names.pop().unwrap_or_default();
    if names.is_empty() { last } else { format!("{} or {last}", names.join(", ")) }
}

/// Tells the player about a new tier. `None` when this version has no items of it.
fn new_items_line(shop: &Shop, catalog: &Catalog, tier: u8) -> Option<String> {
    let items = items_of_tier(catalog, tier);
    let facts = &catalog.facts().items;
    let mut ids = ITEMS.iter().filter(|id| facts.get(**id).is_some_and(|i| i.tier == tier));
    let no_tools = |id: &&str| {
        // The other leathers do not suit the item, or their tier is not open.
        let mut starts = LEATHERS.iter().map(|leather| shop.check_start(catalog, id, leather));
        starts.all(|start| start.is_err())
    };
    let more = if ids.any(no_tools) { " First buy its tools in the shop." } else { "" };
    let orders = orders_line(tier).map_or(String::new(), |line| format!(" {line}"));
    (!items.is_empty()).then(|| format!("{NEWS} a {items}.{more}{orders}"))
}

/// The news when the customers come.
pub fn orders_line(tier: u8) -> Option<&'static str> {
    (tier == ORDERS_TIER).then_some("Customers now order items from you.")
}

/// The things to buy with one button.
#[derive(Default)]
struct Basket {
    names: Vec<String>,
    offers: Vec<String>,
    price: u32,
    needs_leather: bool,
}

impl Basket {
    /// The tools that are missing. `None` when the item or the leather is locked.
    fn with_tools(shop: &Shop, catalog: &Catalog, item: &str, leather: &str) -> Option<Self> {
        let tools = match shop.check_start(catalog, item, leather) {
            Ok(()) => Vec::new(),
            Err(ShopError::MissingTools(tools)) => tools,
            Err(_) => return None,
        };
        let mut basket = Self::default();
        for tool in &tools {
            basket.price += catalog.tool_cost(tool, ToolLevel::Basic)?;
            basket.offers.push(tool_offer(tool, ToolLevel::Basic));
            let name = data().tool(tool).map_or(tool, |tool| &tool.name);
            basket.names.push(name.to_lowercase());
        }
        Some(basket)
    }

    fn add_leather(&mut self, leather: &str, sheets: &Sheets) {
        self.price += sheets.price;
        self.needs_leather = true;
        let offer = sheet_offer(leather, sheets.size, sheets.grade);
        self.offers.extend(std::iter::repeat_n(offer, sheets.count));
        self.names.push(match sheets.count {
            1 => "a sheet of leather".into(),
            count => format!("{count} sheets of leather"),
        });
    }

    /// `None` when nothing is missing.
    fn list(self, shop: &Shop) -> Option<ToBuy> {
        let Self { names, offers, price, needs_leather } = self;
        if offers.is_empty() {
            return None;
        }
        let mut text = format!("You need: {}.", names.join("; "));
        if price > shop.coins() {
            let missing = price - shop.coins();
            // The leather of an unfinished item is already cut. A key fob in its place loses it.
            let unfinished = shop.job(Mode::Shop).filter(|job| job.grade.is_some());
            let how = if shop.shelf().next().is_some() {
                "Sell an item to earn coins.".into()
            } else if let Some(job) = unfinished {
                format!("Finish and sell the {}.", item_name(&job.item).to_lowercase())
            } else {
                "Make a key fob and sell it. Its leather is free.".into()
            };
            text = format!("{text} You need {missing} more coins. {how}");
        }
        Some(ToBuy { text, price, offers, can_pay: price <= shop.coins(), needs_leather })
    }
}

/// New sheets of one size that hold all pieces of an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheets<'a> {
    pub size: &'a str,
    pub grade: Grade,
    /// Large items need more than one sheet.
    pub count: usize,
    /// The price of all of them.
    pub price: u32,
}

/// `None` when a piece is larger than the sheet, or when the shop does not sell this size.
pub fn sheets_of<'a>(
    catalog: &Catalog,
    item: &str,
    leather: &str,
    size: &'a str,
    grade: Grade,
) -> Option<Sheets<'a>> {
    let count = catalog.sheets_needed(item, leather, size)?;
    let price = catalog.sheet_cost(leather, size, grade)? * count as u32;
    Some(Sheets { size, grade, count, price })
}

/// The cheapest sheets for this item.
pub fn cheapest<'a>(
    catalog: &'a Catalog,
    item: &str,
    leather: &str,
    grade: Grade,
) -> Option<Sheets<'a>> {
    let sizes = catalog.prices().leathers.get(leather)?.sheets.iter();
    let options = sizes.filter_map(|size| sheets_of(catalog, item, leather, size, grade));
    options.min_by_key(|sheets| (sheets.price, sheets.count, sheets.size))
}

/// The grade to buy: the one of the customer, or `wanted`. A better grade must not stop a player
/// with few coins.
pub fn grade_to_buy(
    shop: &Shop,
    catalog: &Catalog,
    item: &str,
    leather: &str,
    wanted: Option<Grade>,
) -> Grade {
    let tools = Basket::with_tools(shop, catalog, item, leather).map_or(0, |tools| tools.price);
    let order = shop.chosen_order().filter(|order| order.item == item);
    let can_pay = |grade: &Grade| {
        cheapest(catalog, item, leather, *grade)
            .is_some_and(|sheets| tools + sheets.price <= shop.coins())
    };
    let better = order.and_then(|order| order.grade()).into_iter().chain(wanted);
    better.into_iter().find(can_pay).unwrap_or(Grade::Standard)
}

/// What the player must buy before this item can start in this leather. `None` when nothing is
/// missing, or when the item or the leather is locked.
pub fn to_buy(shop: &Shop, catalog: &Catalog, item: &str, leather: &str) -> Option<ToBuy> {
    let mut basket = Basket::with_tools(shop, catalog, item, leather)?;
    if usable_grade(shop, catalog, item, leather, None).is_none() {
        let grade = grade_to_buy(shop, catalog, item, leather, None);
        basket.add_leather(leather, &cheapest(catalog, item, leather, grade)?);
    }
    basket.list(shop)
}

/// The same with the sheets that the player selected.
pub fn to_buy_with(
    shop: &Shop,
    catalog: &Catalog,
    item: &str,
    leather: &str,
    sheets: &Sheets,
) -> Option<ToBuy> {
    let mut basket = Basket::with_tools(shop, catalog, item, leather)?;
    basket.add_leather(leather, sheets);
    basket.list(shop)
}

/// The leathers that the player can buy for this item, the cheapest first. The price includes the
/// tools that are missing.
pub fn leathers_to_buy(shop: &Shop, catalog: &Catalog, item: &str) -> Vec<&'static str> {
    let price = |leather: &str| to_buy(shop, catalog, item, leather).map(|list| list.price);
    let mut leathers: Vec<_> =
        LEATHERS.iter().filter_map(|leather| Some((price(leather)?, *leather))).collect();
    leathers.sort_by_key(|(price, _)| *price);
    leathers.into_iter().map(|(_, leather)| leather).collect()
}

/// The coins that the player needs before this item can start in its cheapest leather. `None` when
/// the item is locked.
pub fn cost_to_start(shop: &Shop, catalog: &Catalog, item: &str) -> Option<u32> {
    let cost = |leather: &&str| {
        Basket::with_tools(shop, catalog, item, leather)?;
        let has_leather = usable_grade(shop, catalog, item, leather, None).is_some();
        match to_buy(shop, catalog, item, leather) {
            Some(list) => Some(list.price),
            // Nothing is missing, or no shop sells a sheet for it.
            None => has_leather.then_some(0),
        }
    };
    LEATHERS
        .iter()
        .filter(|leather| !pieces(catalog, item, leather).is_empty())
        .filter_map(cost)
        .min()
}

pub fn grade_id(grade: Grade) -> &'static str {
    match grade {
        Grade::Scrap => "scrap",
        Grade::Standard => "standard",
        Grade::Select => "select",
        Grade::Prime => "prime",
    }
}

fn read_grade_id(id: &str) -> Option<Grade> {
    [Grade::Scrap, Grade::Standard, Grade::Select, Grade::Prime]
        .into_iter()
        .find(|grade| grade_id(*grade) == id)
}

pub fn level_id(level: ToolLevel) -> &'static str {
    match level {
        ToolLevel::Basic => "basic",
        ToolLevel::Good => "good",
        ToolLevel::Master => "master",
    }
}

/// The first screen shows each grade as its own leather, for example `veg_tan/prime`.
pub fn leather_id(leather: &str, grade: Grade) -> String {
    format!("{leather}/{}", grade_id(grade))
}

/// The leather and its grade. An id from the version without a shop has no grade.
pub fn read_leather_id(id: &str) -> (&str, Option<Grade>) {
    match id.split_once('/') {
        Some((leather, grade)) => (leather, read_grade_id(grade)),
        None => (id, None),
    }
}

pub fn tool_offer(tool: &str, level: ToolLevel) -> String {
    format!("tool/{tool}/{}", level_id(level))
}

pub fn sheet_offer(leather: &str, size: &str, grade: Grade) -> String {
    format!("sheet/{leather}/{size}/{}", grade_id(grade))
}

/// The id for the first screen of the leather in this offer.
pub fn bought_leather(offer: &str) -> Option<String> {
    match read_offer_id(offer)? {
        ShopAction::BuySheet { leather, grade, .. } => Some(leather_id(&leather, grade)),
        _ => None,
    }
}

fn read_offer_id(id: &str) -> Option<ShopAction> {
    match id.split('/').collect::<Vec<_>>()[..] {
        ["tool", tool, level] => {
            let level = ToolLevel::ALL.into_iter().find(|l| level_id(*l) == level)?;
            Some(ShopAction::BuyTool { tool: tool.into(), level })
        }
        ["sheet", leather, size, grade] => Some(ShopAction::BuySheet {
            leather: leather.into(),
            size: size.into(),
            grade: read_grade_id(grade)?,
        }),
        _ => None,
    }
}

/// The sizes of the pieces from the selected leather. Empty for an unsuitable leather.
pub fn pieces<'a>(catalog: &'a Catalog, item: &str, leather: &str) -> &'a [SizeMm] {
    let item = catalog.facts().items.get(item);
    item.and_then(|item| item.leathers.get(leather)).map_or(&[], |needs| &needs.pieces_mm)
}

/// The bought sheets and the free scrap.
pub fn stock<'a>(shop: &'a Shop, leather: &'a str) -> impl Iterator<Item = &'a Sheet> {
    shop.sheets().iter().chain([shop.scrap()]).filter(move |sheet| sheet.leather == leather)
}

/// The grades that the player has. The lowest is first.
pub fn grades(shop: &Shop, leather: &str) -> impl Iterator<Item = Grade> + use<> {
    let grades: std::collections::BTreeSet<_> = stock(shop, leather).map(|s| s.grade).collect();
    grades.into_iter()
}

/// `wanted`, if the item can be cut from it. If not, the lowest grade that is possible.
pub fn usable_grade(
    shop: &Shop,
    catalog: &Catalog,
    item: &str,
    leather: &str,
    wanted: Option<Grade>,
) -> Option<Grade> {
    let has = |grade: &Grade| has_leather(shop, catalog, item, leather, *grade);
    wanted.filter(has).or_else(|| grades(shop, leather).find(has))
}

/// The places of the pieces on the sheets of the player.
pub fn find_in_stock(
    shop: &Shop,
    pieces: &[SizeMm],
    leather: &str,
    grade: Grade,
) -> Option<Layout> {
    let sheets: Vec<_> = stock(shop, leather).filter(|sheet| sheet.grade == grade).collect();
    find_layout(&sheets, pieces)
}

/// True when the item can be cut from this leather. New scrap is always free.
pub fn has_leather(
    shop: &Shop,
    catalog: &Catalog,
    item: &str,
    leather: &str,
    grade: Grade,
) -> bool {
    let pieces = pieces(catalog, item, leather);
    if grade == Grade::Scrap && leather == catalog.prices().scrap_leather {
        return pack(pieces, catalog.prices().scrap_mm).is_some_and(|sheets| sheets.len() == 1);
    }
    find_in_stock(shop, pieces, leather, grade).is_some()
}
