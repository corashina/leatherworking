use std::collections::BTreeMap;

use leather_core::Point;
use leather_data::ColorUse;
use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, Grade, ToolLevel};
use crate::goals::Feats;
use crate::orders::Orders;
use crate::quality::PartScores;
use crate::sheet::{PlaceError, Sheet, make_flaws};

/// The item on the bench.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub item: String,
    pub leather: String,
    /// The lowest grade that the player used. `None` before the first piece.
    pub grade: Option<Grade>,
    /// The free sheet and the tool level. Only a practice job has this.
    pub practice: Option<Practice>,
    /// The order of a customer. `None`: the player makes it for the shelf.
    #[serde(default)]
    pub order: Option<u32>,
    /// The leather that the customer brought.
    #[serde(default)]
    pub sheets: Vec<Sheet>,
}

impl Job {
    pub(crate) fn new(item: String, leather: String) -> Self {
        Self { item, leather, grade: None, practice: None, order: None, sheets: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Practice {
    pub sheet: Sheet,
    pub tools: ToolLevel,
}

/// What the player added to an item, and a customer can ask for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    /// The letters that the player stamped.
    pub letters: Option<String>,
    /// The ids of the colours on the item.
    pub colors: BTreeMap<ColorUse, String>,
    /// The ids of the designs on the item.
    pub designs: Vec<String>,
    /// How the player made it.
    pub feats: Feats,
}

/// A complete item. It stays in the list after the sale, but it is not on the shelf then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MadeItem {
    pub id: u32,
    pub item: String,
    pub leather: String,
    pub grade: Grade,
    pub parts: PartScores,
    pub quality: u8,
    #[serde(default)]
    pub details: Details,
    /// The customer who ordered it. See `Order`.
    #[serde(default)]
    pub customer: Option<String>,
    /// The stars from the customer: 1 to 3. 0: no customer, or an item of an old version.
    #[serde(default)]
    pub stars: u8,
    /// This item made the customer happy. In an old version, it met the bonus goal.
    #[serde(default, rename = "goal_met")]
    pub happy: bool,
    /// The sale price. `None` when the player still has the item.
    pub sold_for: Option<u32>,
}

/// The state of the player. Only `act` and `repair` change it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shop {
    coins: u32,
    /// The level of the workshop. 0: the save is from a version without levels.
    #[serde(default)]
    level: u8,
    /// The stars for the next level.
    #[serde(default)]
    stars: u32,
    /// Only in an old save: the highest open tier.
    #[serde(default, rename = "open_tier", skip_serializing)]
    old_tier: u8,
    tools: BTreeMap<String, ToolLevel>,
    /// The sheets that the player bought.
    sheets: Vec<Sheet>,
    /// A free sheet. There is always one.
    scrap: Sheet,
    job: Option<Job>,
    practice: Option<Job>,
    made: Vec<MadeItem>,
    next_id: u32,
    seed: u64,
    #[serde(default)]
    pub(crate) orders: Orders,
}

/// Which bench an action uses. A practice job does not stop the normal job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Shop,
    Practice,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShopAction {
    /// Buys a tool, or a better level of it.
    BuyTool {
        tool: String,
        level: ToolLevel,
    },
    /// `size` is a key of `Prices::sheets`.
    BuySheet {
        leather: String,
        size: String,
        grade: Grade,
    },
    /// Removes a sheet that is too small to use.
    DiscardSheet {
        sheet: u32,
    },
    /// Puts a new free sheet in place of the used one. For `Shop`, this is the scrap.
    NewFreeSheet {
        mode: Mode,
    },
    Start {
        item: String,
        leather: String,
    },
    /// All items, leathers and tools are open. The item cannot be sold or worn.
    StartPractice {
        item: String,
        leather: String,
        tools: ToolLevel,
    },
    /// The player put pattern pieces on a sheet. Use this again to make a piece again.
    UseLeather {
        mode: Mode,
        sheet: u32,
        outlines: Vec<Vec<Point>>,
    },
    /// Stops the job. The used leather is lost.
    GiveUp {
        mode: Mode,
    },
    Finish {
        mode: Mode,
        parts: PartScores,
        details: Details,
    },
    Sell {
        made: u32,
    },
    /// Puts the order of a customer on the bench.
    StartOrder {
        order: u32,
    },
    /// The next customer comes in. Use it during the work.
    AddCustomer,
    /// Gives an item to the customer who ordered it.
    Deliver {
        order: u32,
        made: u32,
    },
    /// Takes a surprise after a finished item. It costs nothing.
    TakeGift(Gift),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gift {
    Coins(u32),
    /// A prime sheet. See `Shop::gift_size`.
    Sheet {
        leather: String,
        size: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShopEvent {
    ToolBought {
        tool: String,
        level: ToolLevel,
        cost: u32,
    },
    SheetBought {
        sheet: u32,
        cost: u32,
    },
    SheetDiscarded {
        sheet: u32,
    },
    NewFreeSheet {
        mode: Mode,
        sheet: u32,
    },
    Started {
        mode: Mode,
    },
    LeatherUsed {
        mode: Mode,
        sheet: u32,
    },
    GaveUp {
        mode: Mode,
    },
    /// `price` is what the shop pays for the item now.
    Finished {
        made: u32,
        quality: u8,
        price: u32,
        /// The order that this item is for. Use `Deliver` next.
        order: Option<u32>,
    },
    PracticeFinished {
        quality: u8,
    },
    Sold {
        made: u32,
        price: u32,
    },
    OrderStarted {
        order: u32,
    },
    CustomerCame {
        order: u32,
    },
    Delivered {
        order: u32,
        made: u32,
        price: u32,
        /// One to three.
        stars: u8,
        /// One for each wish.
        met: Vec<bool>,
        /// This customer is happy for the first time. See `Shop::happy_customers`.
        is_first: bool,
        /// The workshop has a new level.
        new_level: Option<u8>,
    },
    GiftTaken(Gift),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShopError {
    /// The data does not have this id.
    Unknown(String),
    NotEnoughCoins {
        cost: u32,
        coins: u32,
    },
    /// This level of the workshop opens it.
    LevelClosed {
        level: u8,
    },
    AlreadyOwned,
    NotForSale,
    MissingTools(Vec<String>),
    UnsuitableLeather,
    /// Another job is on the bench.
    BenchFull,
    NoJob,
    NoSheet,
    WrongLeather,
    Place(PlaceError),
    NoPieces,
    NoLeatherUsed,
    NoItem,
    AlreadySold,
    NoOrder,
    /// The customer ordered a different item.
    OtherItem,
    /// No more customers can wait.
    NoPlace,
}

impl std::fmt::Display for ShopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unknown(id) => return write!(f, "The game does not know \"{id}\"."),
            Self::NotEnoughCoins { cost, coins } => {
                return write!(f, "You need {} more coins.", cost.saturating_sub(*coins));
            }
            Self::LevelClosed { level } => return write!(f, "It opens at workshop level {level}."),
            Self::AlreadyOwned => "You have this tool.",
            Self::NotForSale => "The shop does not sell this.",
            Self::MissingTools(_) => "You need more tools for this item.",
            Self::UnsuitableLeather => "This leather is not suitable for this item.",
            Self::BenchFull => "Complete the item on the bench first.",
            Self::NoJob => "There is no item on the bench.",
            Self::NoSheet => "You do not have this sheet.",
            Self::WrongLeather => "The item uses a different leather.",
            Self::Place(PlaceError::BadOutline) => "This piece has no correct shape.",
            Self::Place(PlaceError::OutsideSheet) => "The piece is not fully on the leather.",
            Self::Place(PlaceError::NoSpace) => "This part of the leather is used.",
            Self::NoPieces => "Put a piece on the leather first.",
            Self::NoLeatherUsed => "The item has no leather yet.",
            Self::NoItem => "You do not have this item.",
            Self::AlreadySold => "This item is sold.",
            Self::NoOrder => "This order is not open.",
            Self::OtherItem => "The customer wants a different item.",
            Self::NoPlace => "Enough customers wait.",
        })
    }
}

impl std::error::Error for ShopError {}

impl Shop {
    /// A new game. `seed` sets the places of the flaws.
    pub fn new(catalog: &Catalog, seed: u64) -> Self {
        let mut shop = Self {
            coins: catalog.prices().start_coins,
            level: 1,
            stars: 0,
            old_tier: 0,
            tools: BTreeMap::new(),
            sheets: Vec::new(),
            scrap: Sheet {
                id: 0,
                leather: String::new(),
                grade: Grade::Scrap,
                size_mm: [0.0; 2],
                flaws: Vec::new(),
                used: Vec::new(),
            },
            job: None,
            practice: None,
            made: Vec::new(),
            next_id: 1,
            seed,
            orders: Orders::default(),
        };
        shop.repair(catalog);
        shop
    }

    /// Gives back what the player must always have: the start tools, the free scrap and the orders.
    /// Use it after the load of a save, because newer data can need more.
    pub fn repair(&mut self, catalog: &Catalog) {
        for tool in catalog.start_tools() {
            self.tools.entry(tool.into()).or_insert(ToolLevel::Basic);
        }
        if self.level == 0 {
            self.level = self.old_level(catalog);
        }
        self.old_tier = 0;
        self.level = self.level.clamp(1, catalog.last_level());
        let prices = catalog.prices();
        if self.scrap.leather != prices.scrap_leather || self.scrap.size_mm != prices.scrap_mm {
            self.scrap = self.new_scrap(catalog);
        }
        self.repair_orders(catalog);
    }

    pub(crate) fn seed(&self) -> u64 {
        self.seed
    }

    pub fn coins(&self) -> u32 {
        self.coins
    }

    /// The level of the workshop.
    pub fn level(&self) -> u8 {
        self.level
    }

    /// The stars in this level, and the stars that open the next one. `None` at the last level.
    pub fn level_stars(&self, catalog: &Catalog) -> Option<(u32, u32)> {
        let need = catalog.prices().levels.get(usize::from(self.level) - 1)?.stars;
        (self.level < catalog.last_level()).then_some((self.stars, need))
    }

    /// The tier of the leathers and the tools that are open.
    pub fn open_tier(&self, catalog: &Catalog) -> u8 {
        catalog.tier_at(self.level)
    }

    /// The level opens this item, or the player already made it.
    pub fn is_item_open(&self, catalog: &Catalog, item: &str) -> bool {
        catalog.item_level(item).is_some_and(|level| level <= self.level)
            || self.made.iter().any(|made| made.item == item)
    }

    /// The level of a player from a version without levels: all that was open stays open.
    fn old_level(&self, catalog: &Catalog) -> u8 {
        let made = self.made.iter().filter_map(|made| catalog.item_level(&made.item)).max();
        catalog.level_of_tier(self.old_tier.max(1)).max(made.unwrap_or(1))
    }

    /// Gives the new level, if there is one.
    pub(crate) fn add_stars(&mut self, catalog: &Catalog, stars: u32) -> Option<u8> {
        let before = self.level;
        self.stars += stars;
        while let Some((_, need)) = self.level_stars(catalog).filter(|(now, need)| now >= need) {
            self.stars -= need;
            self.level += 1;
        }
        (self.level > before).then_some(self.level)
    }

    /// The item of the player. `Mode::Practice` has a different one.
    pub(crate) fn own_job(&self) -> Option<&Job> {
        self.job.as_ref()
    }

    pub(crate) fn set_job(&mut self, job: Job) {
        self.job = Some(job);
    }

    /// The level of a tool. `None` when the player does not have it.
    pub fn tool_level(&self, tool: &str) -> Option<ToolLevel> {
        self.tools.get(tool).copied()
    }

    /// The help of a tool in this mode, for `help_factor`. 0 when the player does not have the tool.
    pub fn help_points(&self, catalog: &Catalog, mode: Mode, tool: &str) -> f32 {
        let level = match mode {
            Mode::Shop => self.tool_level(tool),
            Mode::Practice => {
                self.practice.as_ref().and_then(|job| job.practice.as_ref()).map(|p| p.tools)
            }
        };
        level.and_then(|l| catalog.prices().tool_levels.get(&l)).map_or(0.0, |l| l.help_points)
    }

    /// The sheets that the player bought.
    pub fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    /// The free scrap sheet.
    pub fn scrap(&self) -> &Sheet {
        &self.scrap
    }

    pub fn job(&self, mode: Mode) -> Option<&Job> {
        match mode {
            Mode::Shop => self.job.as_ref(),
            Mode::Practice => self.practice.as_ref(),
        }
    }

    /// The sheets that the player can use for the job.
    pub fn job_sheets(&self, mode: Mode) -> impl Iterator<Item = &Sheet> {
        let job = self.job(mode);
        let free = job.and_then(|job| job.practice.as_ref()).map(|p| &p.sheet);
        let brought = job.into_iter().flat_map(|job| &job.sheets);
        let own = job.filter(|job| mode == Mode::Shop && job.order.is_none());
        let stock = self.sheets.iter().chain([&self.scrap]);
        let stock = stock.filter(move |s| own.is_some_and(|job| job.leather == s.leather));
        free.into_iter().chain(brought).chain(stock)
    }

    /// The items that the player made and still has.
    pub fn shelf(&self) -> impl Iterator<Item = &MadeItem> {
        self.made.iter().filter(|m| m.sold_for.is_none())
    }

    /// All items that the player made. The oldest is first.
    pub fn made(&self) -> &[MadeItem] {
        &self.made
    }

    /// What the shop pays for an item now.
    pub fn offer(&self, catalog: &Catalog, made: u32) -> Result<u32, ShopError> {
        let m = self.made.iter().find(|m| m.id == made).ok_or(ShopError::NoItem)?;
        if m.sold_for.is_some() {
            return Err(ShopError::AlreadySold);
        }
        catalog
            .sale_price(&m.item, &m.leather, m.grade, m.quality)
            .ok_or_else(|| ShopError::Unknown(m.item.clone()))
    }

    /// Tells if `Start` works now. The error tells the player why it does not work.
    pub fn check_start(
        &self,
        catalog: &Catalog,
        item: &str,
        leather: &str,
    ) -> Result<(), ShopError> {
        let facts = catalog.facts();
        let needs = facts.items.get(item).ok_or_else(|| ShopError::Unknown(item.into()))?;
        let leather_tier =
            *facts.leathers.get(leather).ok_or_else(|| ShopError::Unknown(leather.into()))?;
        if !self.is_item_open(catalog, item) {
            let level = catalog.item_level(item).unwrap_or(1);
            return Err(ShopError::LevelClosed { level });
        }
        if !needs.leathers.contains_key(leather) {
            return Err(ShopError::UnsuitableLeather);
        }
        self.check_tier(catalog, leather_tier)?;
        let missing = self.missing_tools(catalog, item, leather);
        if missing.is_empty() { Ok(()) } else { Err(ShopError::MissingTools(missing)) }
    }

    /// Does one action. An error changes nothing.
    pub fn act(&mut self, catalog: &Catalog, action: ShopAction) -> Result<ShopEvent, ShopError> {
        match action {
            ShopAction::BuyTool { tool, level } => self.buy_tool(catalog, tool, level),
            ShopAction::BuySheet { leather, size, grade } => {
                self.buy_sheet(catalog, leather, &size, grade)
            }
            ShopAction::DiscardSheet { sheet } => {
                let i = self.sheets.iter().position(|s| s.id == sheet);
                self.sheets.remove(i.ok_or(ShopError::NoSheet)?);
                Ok(ShopEvent::SheetDiscarded { sheet })
            }
            ShopAction::NewFreeSheet { mode } => self.new_free_sheet(catalog, mode),
            ShopAction::Start { item, leather } => {
                if self.job.is_some() {
                    return Err(ShopError::BenchFull);
                }
                self.check_start(catalog, &item, &leather)?;
                self.job = Some(Job::new(item, leather));
                Ok(ShopEvent::Started { mode: Mode::Shop })
            }
            ShopAction::StartPractice { item, leather, tools } => {
                self.start_practice(catalog, item, leather, tools)
            }
            ShopAction::UseLeather { mode, sheet, outlines } => {
                self.use_leather(mode, sheet, outlines)
            }
            ShopAction::GiveUp { mode } => {
                self.job_mut(mode).take().ok_or(ShopError::NoJob)?;
                Ok(ShopEvent::GaveUp { mode })
            }
            ShopAction::Finish { mode, parts, details } => {
                self.finish(catalog, mode, parts, details)
            }
            ShopAction::Sell { made } => {
                let price = self.offer(catalog, made)?;
                self.sell_to(made, price, None, 0)?;
                Ok(ShopEvent::Sold { made, price })
            }
            ShopAction::StartOrder { order } => self.start_order(catalog, order),
            ShopAction::AddCustomer => self.add_customer(catalog),
            ShopAction::Deliver { order, made } => self.deliver(catalog, order, made),
            ShopAction::TakeGift(gift) => self.take_gift(catalog, gift),
        }
    }

    /// The item leaves the shelf. `customer` is `None` for the shop.
    pub(crate) fn sell_to(
        &mut self,
        made: u32,
        price: u32,
        customer: Option<String>,
        stars: u8,
    ) -> Result<(), ShopError> {
        let item = self.made.iter_mut().find(|m| m.id == made).ok_or(ShopError::NoItem)?;
        (item.sold_for, item.customer) = (Some(price), customer);
        (item.stars, item.happy) = (stars, stars == 3);
        self.coins = self.coins.saturating_add(price);
        Ok(())
    }

    fn buy_tool(
        &mut self,
        catalog: &Catalog,
        tool: String,
        level: ToolLevel,
    ) -> Result<ShopEvent, ShopError> {
        let unknown = || ShopError::Unknown(tool.clone());
        self.check_tier(catalog, catalog.tool_tier(&tool).ok_or_else(unknown)?)?;
        if self.tool_level(&tool).is_some_and(|owned| owned >= level) {
            return Err(ShopError::AlreadyOwned);
        }
        let cost = catalog.tool_cost(&tool, level).ok_or_else(unknown)?;
        self.pay(cost)?;
        self.tools.insert(tool.clone(), level);
        Ok(ShopEvent::ToolBought { tool, level, cost })
    }

    fn buy_sheet(
        &mut self,
        catalog: &Catalog,
        leather: String,
        size: &str,
        grade: Grade,
    ) -> Result<ShopEvent, ShopError> {
        let tier = catalog.facts().leathers.get(&leather);
        self.check_tier(catalog, *tier.ok_or_else(|| ShopError::Unknown(leather.clone()))?)?;
        let cost = catalog.sheet_cost(&leather, size, grade).ok_or(ShopError::NotForSale)?;
        let size_mm = catalog.prices().sheets[size];
        self.pay(cost)?;
        let sheet = self.new_sheet(catalog, leather, grade, size_mm);
        let id = sheet.id;
        self.sheets.push(sheet);
        Ok(ShopEvent::SheetBought { sheet: id, cost })
    }

    fn take_gift(&mut self, catalog: &Catalog, gift: Gift) -> Result<ShopEvent, ShopError> {
        match &gift {
            Gift::Coins(coins) => self.coins = self.coins.saturating_add(*coins),
            Gift::Sheet { leather, size } => {
                let tier = catalog.facts().leathers.get(leather);
                self.check_tier(
                    catalog,
                    *tier.ok_or_else(|| ShopError::Unknown(leather.clone()))?,
                )?;
                let size = *catalog.prices().sheets.get(size).ok_or(ShopError::NotForSale)?;
                let sheet = self.new_sheet(catalog, leather.clone(), Grade::Prime, size);
                self.sheets.push(sheet);
            }
        }
        Ok(ShopEvent::GiftTaken(gift))
    }

    /// The smallest sheet of this leather that holds an item that is open now. `None` when no open
    /// item can use this leather.
    pub fn gift_size<'a>(&self, catalog: &'a Catalog, leather: &str) -> Option<&'a str> {
        let facts = catalog.facts();
        if *facts.leathers.get(leather)? > self.open_tier(catalog) {
            return None;
        }
        let open = facts.items.keys().filter(|item| self.is_item_open(catalog, item));
        let open: Vec<&String> = open.collect();
        let area =
            |size: &&String| catalog.prices().sheets.get(*size).map_or(f32::MAX, |[w, h]| w * h);
        let sizes = catalog.prices().leathers.get(leather)?.sheets.iter();
        let good = sizes.filter(|size| {
            open.iter().any(|item| catalog.sheets_needed(item, leather, size) == Some(1))
        });
        good.min_by(|a, b| area(a).total_cmp(&area(b))).map(String::as_str)
    }

    fn new_free_sheet(&mut self, catalog: &Catalog, mode: Mode) -> Result<ShopEvent, ShopError> {
        let sheet = match mode {
            Mode::Shop => {
                self.scrap = self.new_scrap(catalog);
                self.scrap.id
            }
            Mode::Practice => {
                let old = self.practice.as_ref().and_then(|job| job.practice.as_ref());
                let old = &old.ok_or(ShopError::NoJob)?.sheet;
                let (leather, grade, size) = (old.leather.clone(), old.grade, old.size_mm);
                let sheet = self.new_sheet(catalog, leather, grade, size);
                let id = sheet.id;
                if let Some(practice) = self.practice.as_mut().and_then(|j| j.practice.as_mut()) {
                    practice.sheet = sheet;
                }
                id
            }
        };
        Ok(ShopEvent::NewFreeSheet { mode, sheet })
    }

    fn start_practice(
        &mut self,
        catalog: &Catalog,
        item: String,
        leather: String,
        tools: ToolLevel,
    ) -> Result<ShopEvent, ShopError> {
        if self.practice.is_some() {
            return Err(ShopError::BenchFull);
        }
        let facts = catalog.facts().items.get(&item);
        let facts = facts.ok_or_else(|| ShopError::Unknown(item.clone()))?;
        if !facts.leathers.contains_key(&leather) {
            return Err(ShopError::UnsuitableLeather);
        }
        let prices = catalog.prices();
        let sizes = prices.leathers.get(&leather).into_iter().flat_map(|l| &l.sheets);
        let largest = sizes
            .filter_map(|size| prices.sheets.get(size).copied())
            .max_by(|a, b| (a[0] * a[1]).total_cmp(&(b[0] * b[1])))
            .ok_or_else(|| ShopError::Unknown(leather.clone()))?;
        let sheet = self.new_sheet(catalog, leather.clone(), Grade::Standard, largest);
        let practice = Some(Practice { sheet, tools });
        self.practice = Some(Job { practice, ..Job::new(item, leather) });
        Ok(ShopEvent::Started { mode: Mode::Practice })
    }

    fn use_leather(
        &mut self,
        mode: Mode,
        id: u32,
        outlines: Vec<Vec<Point>>,
    ) -> Result<ShopEvent, ShopError> {
        let job = match mode {
            Mode::Shop => self.job.as_mut(),
            Mode::Practice => self.practice.as_mut(),
        };
        let Job { leather, grade, practice, order, sheets, .. } = job.ok_or(ShopError::NoJob)?;
        let sheet = match practice {
            Some(practice) => Some(&mut practice.sheet).filter(|sheet| sheet.id == id),
            None if order.is_some() => sheets.iter_mut().find(|sheet| sheet.id == id),
            None => self.sheets.iter_mut().chain([&mut self.scrap]).find(|sheet| sheet.id == id),
        };
        let sheet = sheet.ok_or(ShopError::NoSheet)?;
        if sheet.leather != *leather {
            return Err(ShopError::WrongLeather);
        }
        if outlines.is_empty() {
            return Err(ShopError::NoPieces);
        }
        let before = sheet.used.len();
        for outline in outlines {
            if let Err(error) = sheet.check_place(&outline) {
                sheet.used.truncate(before);
                return Err(ShopError::Place(error));
            }
            sheet.used.push(outline);
        }
        *grade = Some(grade.map_or(sheet.grade, |g| g.min(sheet.grade)));
        Ok(ShopEvent::LeatherUsed { mode, sheet: id })
    }

    fn finish(
        &mut self,
        catalog: &Catalog,
        mode: Mode,
        parts: PartScores,
        details: Details,
    ) -> Result<ShopEvent, ShopError> {
        let job = self.job_mut(mode).as_ref().ok_or(ShopError::NoJob)?;
        let grade = job.grade.ok_or(ShopError::NoLeatherUsed)?;
        let quality = catalog.prices().part_weights.quality(&parts);
        if mode == Mode::Practice {
            self.practice = None;
            return Ok(ShopEvent::PracticeFinished { quality });
        }
        let price = catalog
            .sale_price(&job.item, &job.leather, grade, quality)
            .ok_or_else(|| ShopError::Unknown(job.item.clone()))?;
        let Job { item, leather, order, .. } = self.job.take().ok_or(ShopError::NoJob)?;
        let made = self.add_made(catalog, item, leather, grade, parts, details);
        Ok(ShopEvent::Finished { made, quality, price, order })
    }

    /// Puts a complete item on the shelf. Gives its id.
    pub(crate) fn add_made(
        &mut self,
        catalog: &Catalog,
        item: String,
        leather: String,
        grade: Grade,
        parts: PartScores,
        details: Details,
    ) -> u32 {
        let id = self.take_id();
        let quality = catalog.prices().part_weights.quality(&parts);
        self.made.push(MadeItem {
            id,
            item,
            leather,
            grade,
            parts,
            quality,
            details,
            customer: None,
            stars: 0,
            happy: false,
            sold_for: None,
        });
        id
    }

    fn job_mut(&mut self, mode: Mode) -> &mut Option<Job> {
        match mode {
            Mode::Shop => &mut self.job,
            Mode::Practice => &mut self.practice,
        }
    }

    fn check_tier(&self, catalog: &Catalog, tier: u8) -> Result<(), ShopError> {
        if tier <= self.open_tier(catalog) {
            return Ok(());
        }
        Err(ShopError::LevelClosed { level: catalog.level_of_tier(tier) })
    }

    fn pay(&mut self, cost: u32) -> Result<(), ShopError> {
        let left = self.coins.checked_sub(cost);
        self.coins = left.ok_or(ShopError::NotEnoughCoins { cost, coins: self.coins })?;
        Ok(())
    }

    fn take_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    fn new_scrap(&mut self, catalog: &Catalog) -> Sheet {
        let prices = catalog.prices();
        self.new_sheet(catalog, prices.scrap_leather.clone(), Grade::Scrap, prices.scrap_mm)
    }

    pub(crate) fn new_sheet(
        &mut self,
        catalog: &Catalog,
        leather: String,
        grade: Grade,
        size_mm: [f32; 2],
    ) -> Sheet {
        let per_dm2 = catalog.prices().grades.get(&grade).map_or(0.0, |g| g.flaws_per_dm2);
        let flaws = make_flaws(&mut self.seed, size_mm, per_dm2);
        Sheet { id: self.take_id(), leather, grade, size_mm, flaws, used: Vec::new() }
    }
}
