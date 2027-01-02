use std::collections::{BTreeMap, BTreeSet};

use leather_data::ColorUse;
use serde::{Deserialize, Serialize};

use crate::goals::CleanWork;
use crate::help::MAX_HELP_POINTS;
use crate::orders::WorkPart;
use crate::quality::{PartWeights, factor_at};
use crate::sheet::{fits, pack};

/// The last item tier.
pub const LAST_TIER: u8 = 6;

/// Width and height in mm.
pub type SizeMm = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolLevel {
    Basic,
    Good,
    Master,
}

impl ToolLevel {
    pub const ALL: [Self; 3] = [Self::Basic, Self::Good, Self::Master];
}

/// The lowest grade is first. `Scrap` is free and cannot be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    Scrap,
    Standard,
    Select,
    Prime,
}

impl Grade {
    /// The grades that the player can buy.
    pub const SOLD: [Self; 3] = [Self::Standard, Self::Select, Self::Prime];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelPrice {
    /// Multiplies the basic price of the tool.
    pub cost_factor: f32,
    /// See `help_factor`.
    pub help_points: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradePrice {
    /// Multiplies the leather price.
    pub cost_factor: f32,
    /// Multiplies the sale price of the item.
    pub sale_factor: f32,
    pub flaws_per_dm2: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeatherPrice {
    pub coins_per_dm2: f32,
    pub sale_factor: f32,
    /// The sheet sizes that the shop sells. Keys of `Prices::sheets`.
    pub sheets: Vec<String>,
}

/// How much work an order is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    Easy,
    Normal,
    Hard,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffortPrice {
    /// Multiplies the price of the item.
    pub price: f32,
    /// Multiplies the stars that fill the level of the workshop.
    pub points: u32,
    /// From each of these levels, the customer has one more wish.
    pub wishes: Vec<u8>,
}

/// The orders of the customers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderPrices {
    /// Pairs of a level and the number of customers who wait from this level. The first is level 1.
    pub places: Vec<(u8, usize)>,
    /// The number of different customers at level 1. Each level adds one.
    pub people: usize,
    /// A customer leaves after this number of finished orders.
    pub stay: u8,
    /// The quality for the second and the third star.
    pub stars: [u8; 2],
    /// The part of the price for one, two and three stars.
    pub pay: [f32; 3],
    /// The score that a part of the work needs.
    pub part_score: u8,
    pub easy: EffortPrice,
    pub normal: EffortPrice,
    pub hard: EffortPrice,
    /// The combo that a customer asks for, for an item with one beat. The number goes up with the
    /// square root of the beats, because a mistake comes after some beats in each item.
    pub goal_row: f32,
    /// The same for the number of perfect beats.
    pub goal_perfect: f32,
    /// A customer never asks for a longer combo.
    pub goal_row_most: u32,
}

impl OrderPrices {
    pub fn effort(&self, effort: Effort) -> &EffortPrice {
        match effort {
            Effort::Easy => &self.easy,
            Effort::Normal => &self.normal,
            Effort::Hard => &self.hard,
        }
    }

    /// The number of customers who wait at this level.
    pub fn places(&self, level: u8) -> usize {
        self.places.iter().rfind(|(from, _)| *from <= level).map_or(1, |(_, count)| *count)
    }

    /// How happy the customer is: 1 to 3. Each missed wish takes one star away.
    pub fn stars(&self, quality: u8, missed: usize) -> u8 {
        let earned = 1 + self.stars.iter().filter(|need| quality >= **need).count();
        earned.saturating_sub(missed).max(1) as u8
    }

    /// What the customer pays of this price.
    pub fn pay(&self, price: u32, stars: u8) -> u32 {
        let part = self.pay[usize::from(stars.clamp(1, 3)) - 1];
        coins(price as f32 * part)
    }
}

/// A level of the workshop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkshopLevel {
    /// The stars that open the next level. A harder order counts more. See `EffortPrice::points`.
    pub stars: u32,
    /// The items that customers ask for from this level.
    pub items: Vec<String>,
}

/// All numbers that we can tune.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prices {
    pub start_coins: u32,
    pub scrap_leather: String,
    pub scrap_mm: SizeMm,
    /// Pairs of quality and factor. The lowest quality is first.
    pub quality_factor: Vec<[f32; 2]>,
    pub part_weights: PartWeights,
    pub tool_levels: BTreeMap<ToolLevel, LevelPrice>,
    pub grades: BTreeMap<Grade, GradePrice>,
    pub sheets: BTreeMap<String, SizeMm>,
    pub leathers: BTreeMap<String, LeatherPrice>,
    /// The base price of each item.
    pub items: BTreeMap<String, u32>,
    /// The price of each tool at the basic level.
    pub tools: BTreeMap<String, u32>,
    pub orders: OrderPrices,
    /// Level 1 is first.
    pub levels: Vec<WorkshopLevel>,
}

impl Prices {
    /// Reads `data/prices.json`, which is in the program.
    pub fn built_in() -> Self {
        serde_json::from_str(include_str!("../data/prices.json"))
            .expect("a test reads this file, so it is correct")
    }
}

/// What an item needs in one leather.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LeatherNeeds {
    /// The width and height of each pattern piece.
    pub pieces_mm: Vec<SizeMm>,
    /// The tools for all steps that the player cannot skip.
    pub tools: Vec<String>,
    /// The player can put letters on the item.
    #[serde(default)]
    pub letters: bool,
    /// The parts of the work that a customer can ask for.
    #[serde(default)]
    pub parts: Vec<WorkPart>,
    /// What can have a colour of the player.
    #[serde(default)]
    pub colors: Vec<ColorUse>,
    /// The ids of the designs that are not too large for the item.
    #[serde(default)]
    pub designs: Vec<String>,
    /// The work that can be clean.
    #[serde(default)]
    pub clean: Vec<CleanWork>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemFacts {
    pub tier: u8,
    /// The suitable leathers.
    pub leathers: BTreeMap<String, LeatherNeeds>,
    /// Tools for steps that the player can skip.
    #[serde(default)]
    pub optional_tools: Vec<String>,
}

/// What the items need. The item data gives this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub items: BTreeMap<String, ItemFacts>,
    /// The tier of each leather.
    pub leathers: BTreeMap<String, u8>,
}

/// Prices and facts that agree.
#[derive(Clone, Debug)]
pub struct Catalog {
    prices: Prices,
    facts: Facts,
    tool_tiers: BTreeMap<String, u8>,
}

impl Catalog {
    /// Gives all data errors, one line for each.
    pub fn new(prices: Prices, facts: Facts) -> Result<Self, Vec<String>> {
        let mut tool_tiers = BTreeMap::new();
        for item in facts.items.values() {
            let always = item.optional_tools.iter().map(|tool| (tool, item.tier));
            let by_leather = item.leathers.iter().flat_map(|(leather, needs)| {
                let tier = item.tier.max(facts.leathers.get(leather).copied().unwrap_or(1));
                needs.tools.iter().map(move |tool| (tool, tier))
            });
            for (tool, tier) in always.chain(by_leather) {
                let lowest = tool_tiers.entry(tool.clone()).or_insert(tier);
                *lowest = tier.min(*lowest);
            }
        }
        let catalog = Self { prices, facts, tool_tiers };
        let problems = catalog.problems();
        if problems.is_empty() { Ok(catalog) } else { Err(problems) }
    }

    pub fn prices(&self) -> &Prices {
        &self.prices
    }

    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// The tier that opens this tool in the shop. `None` when no item uses the tool.
    pub fn tool_tier(&self, tool: &str) -> Option<u8> {
        self.tool_tiers.get(tool).copied()
    }

    /// The player always has these tools: all that a tier 1 item needs in the free leather.
    pub fn start_tools(&self) -> BTreeSet<&str> {
        self.facts
            .items
            .values()
            .filter(|item| item.tier == 1)
            .filter_map(|item| item.leathers.get(&self.prices.scrap_leather))
            .flat_map(|needs| &needs.tools)
            .map(String::as_str)
            .collect()
    }

    pub fn tool_cost(&self, tool: &str, level: ToolLevel) -> Option<u32> {
        let basic = *self.prices.tools.get(tool)? as f32;
        Some(coins(basic * self.prices.tool_levels.get(&level)?.cost_factor))
    }

    /// `None` when the shop does not sell this leather, size or grade.
    pub fn sheet_cost(&self, leather: &str, size: &str, grade: Grade) -> Option<u32> {
        let price = self.prices.leathers.get(leather)?;
        if grade == Grade::Scrap || !price.sheets.iter().any(|s| s == size) {
            return None;
        }
        let [w, h] = *self.prices.sheets.get(size)?;
        let factor = self.prices.grades.get(&grade)?.cost_factor;
        Some(coins(w * h / MM2_IN_DM2 * price.coins_per_dm2 * factor))
    }

    /// Item base price x leather factor x quality factor. The leather factor includes the grade.
    pub fn sale_price(&self, item: &str, leather: &str, grade: Grade, quality: u8) -> Option<u32> {
        let base = *self.prices.items.get(item)? as f32;
        let leather = self.prices.leathers.get(leather)?.sale_factor;
        let grade = self.prices.grades.get(&grade)?.sale_factor;
        Some(coins(base * leather * grade * factor_at(&self.prices.quality_factor, quality)))
    }

    /// The last level of the workshop.
    pub fn last_level(&self) -> u8 {
        self.prices.levels.len() as u8
    }

    /// The level that opens this item for the customers.
    pub fn item_level(&self, item: &str) -> Option<u8> {
        let has = |level: &WorkshopLevel| level.items.iter().any(|id| id == item);
        self.prices.levels.iter().position(has).map(|i| i as u8 + 1)
    }

    /// The tier of the leathers and the tools that are open at this level.
    pub fn tier_at(&self, level: u8) -> u8 {
        let open = self.prices.levels.iter().take(level.into()).flat_map(|level| &level.items);
        open.filter_map(|item| Some(self.facts.items.get(item)?.tier)).max().unwrap_or(1)
    }

    /// The first level with this tier.
    pub fn level_of_tier(&self, tier: u8) -> u8 {
        (1..=self.last_level()).find(|level| self.tier_at(*level) >= tier).unwrap_or(1)
    }

    /// What a customer pays for three stars.
    pub fn order_price(&self, item: &str, leather: &str, effort: Effort) -> Option<u32> {
        let orders = &self.prices.orders;
        let price = self.sale_price(item, leather, Grade::Standard, orders.stars[1])?;
        Some(coins(price as f32 * orders.effort(effort).price))
    }

    /// The fewest coins for the sheets of one size that hold all pieces.
    pub fn cheapest_size(&self, item: &str, leather: &str) -> Option<(&str, usize)> {
        let sizes = self.prices.leathers.get(leather)?.sheets.iter();
        let options = sizes.filter_map(|size| {
            let count = self.sheets_needed(item, leather, size)?;
            let cost = self.sheet_cost(leather, size, Grade::Standard)? * count as u32;
            Some((cost, count, size.as_str()))
        });
        options.min().map(|(_, count, size)| (size, count))
    }

    /// How many sheets of this size an item needs in a leather. The player can possibly use fewer.
    /// `None` when a piece is too large for the sheet.
    pub fn sheets_needed(&self, item: &str, leather: &str, size: &str) -> Option<usize> {
        let needs = self.facts.items.get(item)?.leathers.get(leather)?;
        Some(pack(&needs.pieces_mm, *self.prices.sheets.get(size)?)?.len())
    }

    fn problems(&self) -> Vec<String> {
        let p = &self.prices;
        let mut out = Vec::new();
        let mut need = |ok: bool, text: String| {
            if !ok {
                out.push(text);
            }
        };
        let above_0 = |v: f32| v.is_finite() && v > 0.0;

        for (id, tier) in &self.facts.leathers {
            need((1..=LAST_TIER).contains(tier), format!("leather {id}: tier {tier} is wrong"));
            need(p.leathers.contains_key(id), format!("leather {id}: no price"));
        }
        for (id, leather) in &p.leathers {
            let numbers = above_0(leather.coins_per_dm2) && above_0(leather.sale_factor);
            need(numbers, format!("leather {id}: a number is wrong"));
            need(!leather.sheets.is_empty(), format!("leather {id}: no sheet size"));
            for size in &leather.sheets {
                need(p.sheets.contains_key(size), format!("leather {id}: no sheet size {size}"));
            }
        }
        for (id, size) in &p.sheets {
            need(size.iter().all(|v| above_0(*v)), format!("sheet {id}: the size is wrong"));
        }
        for tool in self.tool_tiers.keys() {
            need(p.tools.get(tool).is_some_and(|c| *c > 0), format!("tool {tool}: no price"));
        }
        for (id, item) in &self.facts.items {
            need((1..=LAST_TIER).contains(&item.tier), format!("item {id}: the tier is wrong"));
            need(p.items.get(id).is_some_and(|c| *c > 0), format!("item {id}: no price"));
            for (leather, needs) in &item.leathers {
                let pieces = &needs.pieces_mm;
                let sizes_ok = !pieces.is_empty() && pieces.iter().flatten().all(|v| above_0(*v));
                need(sizes_ok, format!("item {id}: a piece size is wrong"));
                let known = self.facts.leathers.contains_key(leather);
                need(known, format!("item {id}: no leather {leather}"));
                let sizes = p.leathers.get(leather).into_iter().flat_map(|l| &l.sheets);
                let holds_all = |sheet: &SizeMm| pieces.iter().all(|piece| fits(*piece, *sheet));
                let ok = sizes.filter_map(|s| p.sheets.get(s)).any(holds_all);
                need(ok, format!("item {id}: a piece is too large for each sheet of {leather}"));
            }
            let open = |leather| self.facts.leathers.get(leather).is_some_and(|t| *t <= item.tier);
            let any_open = item.leathers.keys().any(open);
            need(any_open, format!("item {id}: no leather is open at tier {}", item.tier));
        }
        for tier in 1..=self.facts.items.values().map(|i| i.tier).max().unwrap_or(1) {
            let any = self.facts.items.values().any(|i| i.tier == tier);
            need(any, format!("tier {tier}: no item"));
        }
        for level in ToolLevel::ALL {
            let ok = p.tool_levels.get(&level).is_some_and(|l| {
                above_0(l.cost_factor) && (0.0..=MAX_HELP_POINTS).contains(&l.help_points)
            });
            need(ok, format!("tool level {level:?}: a number is wrong"));
        }
        for grade in Grade::SOLD.into_iter().chain([Grade::Scrap]) {
            let ok = p.grades.get(&grade).is_some_and(|g| {
                above_0(g.sale_factor)
                    && (grade == Grade::Scrap || above_0(g.cost_factor))
                    && g.flaws_per_dm2.is_finite()
                    && g.flaws_per_dm2 >= 0.0
            });
            need(ok, format!("grade {grade:?}: a number is wrong"));
        }
        let rising = p.quality_factor.windows(2).all(|w| w[0][0] < w[1][0] && w[0][1] <= w[1][1]);
        let positive = p.quality_factor.first().is_some_and(|first| above_0(first[1]));
        need(rising && positive, "quality_factor: the numbers must rise and be more than 0".into());
        need(p.part_weights.total() > 0, "part_weights: all are 0".into());
        let o = &p.orders;
        let efforts = [&o.easy, &o.normal, &o.hard];
        let places = o.places.first().is_some_and(|(level, _)| *level == 1)
            && o.places.is_sorted()
            && o.places.iter().all(|(_, count)| *count > 0);
        need(
            places
                && o.stay > 0
                && o.part_score <= 100
                && o.stars[0] < o.stars[1]
                && o.stars[1] <= 100
                && o.pay[0] > 0.0
                && o.pay.is_sorted()
                && o.goal_row > 0.0
                && o.goal_perfect > 0.0
                && o.goal_row_most > 0
                && efforts.iter().all(|e| above_0(e.price) && e.points > 0),
            "orders: a number is wrong".into(),
        );
        need(!p.levels.is_empty(), "levels: there is no level".into());
        let mut tier = 1;
        for (i, level) in p.levels.iter().enumerate() {
            let number = i + 1;
            let is_last = number == p.levels.len();
            need(is_last || level.stars > 0, format!("level {number}: needs no stars"));
            for id in &level.items {
                match self.facts.items.get(id) {
                    Some(item) => {
                        need(item.tier >= tier, format!("level {number}: {id} comes too late"));
                        tier = tier.max(item.tier);
                    }
                    None => need(false, format!("level {number}: no item {id}")),
                }
            }
        }
        for id in self.facts.items.keys() {
            let count = p.levels.iter().flat_map(|level| &level.items).filter(|i| *i == id).count();
            need(count == 1, format!("item {id}: it is in {count} levels"));
        }

        // The rule that keeps the player out of a dead end.
        let free = self.facts.items.values().any(|item| {
            let needs = item.leathers.get(&p.scrap_leather);
            item.tier == 1
                && needs
                    .is_some_and(|n| pack(&n.pieces_mm, p.scrap_mm).is_some_and(|s| s.len() == 1))
        });
        need(free, "no tier 1 item fits on the free scrap".into());
        out
    }
}

const MM2_IN_DM2: f32 = 10_000.0;

/// A price is a full number of coins and never 0.
fn coins(value: f32) -> u32 {
    value.round().max(1.0) as u32
}
