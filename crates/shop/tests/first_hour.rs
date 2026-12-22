//! The first hours of a beginner. The minutes are from the item data, not from a real player.

mod common;

use common::*;
use shop::*;

struct Beginner {
    catalog: Catalog,
    shop: Shop,
    quality: u8,
    minutes: u32,
    made: u32,
    log: Vec<String>,
}

impl Beginner {
    fn new(quality: u8) -> Self {
        let catalog = catalog();
        let shop = Shop::new(&catalog, 1);
        Self { catalog, shop, quality, minutes: 0, made: 0, log: Vec::new() }
    }

    fn act(&mut self, action: ShopAction) -> Result<ShopEvent, ShopError> {
        self.shop.act(&self.catalog, action)
    }

    fn note(&mut self, line: &str) {
        let (minutes, made, coins) = (self.minutes, self.made, self.shop.coins());
        self.log.push(format!("{minutes} min, {made} items, {coins} coins: {line}"));
    }

    fn buy_tool(&mut self, tool: &str, level: ToolLevel) -> bool {
        let done = self.act(ShopAction::BuyTool { tool: tool.into(), level }).is_ok();
        if done {
            self.note(&format!("{level:?} {tool}"));
        }
        done
    }

    fn buy_panel(&mut self, leather: &str) -> bool {
        let (leather, size) = (leather.to_string(), "panel".to_string());
        let line = format!("panel of {leather}");
        let done = self.act(ShopAction::BuySheet { leather, size, grade: Grade::Standard }).is_ok();
        if done {
            self.note(&line);
        }
        done
    }

    /// Makes the item from the sheets in the stock, and sells it. False: a tool or leather is not
    /// there.
    fn make(&mut self, item: &str, leather: &str) -> bool {
        let pieces = pieces_mm(&self.catalog, item, leather).to_vec();
        let stock: Vec<&Sheet> =
            self.shop.sheets().iter().filter(|sheet| sheet.leather == leather).collect();
        let Some(layout) = find_layout(&stock, &pieces) else { return false };
        if self.act(start(item, leather)).is_err() {
            return false;
        }
        for (sheet, outlines) in layout {
            self.act(ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines }).unwrap();
        }
        self.sell(item);
        true
    }

    fn make_free_key_fob(&mut self) {
        let made = make_key_fob(&mut self.shop, &self.catalog, self.quality);
        self.count("key_fob");
        self.act(ShopAction::Sell { made }).unwrap();
    }

    fn sell(&mut self, item: &str) {
        let ShopEvent::Finished { made, .. } = self.act(finish(self.quality)).unwrap() else {
            panic!("the item is not finished")
        };
        self.count(item);
        self.act(ShopAction::Sell { made }).unwrap();
        self.note(&format!("sold {item}"));
    }

    fn count(&mut self, item: &str) {
        self.minutes += u32::from(leather_data::catalog().item(item).unwrap().minutes);
        self.made += 1;
    }

    /// The coins for the basic tools and one panel of leather for this item.
    fn missing_coins(&self, item: &str) -> u32 {
        let tools = &self.catalog.facts().items[item].leathers["veg_tan"].tools;
        let missing = tools.iter().filter(|tool| self.shop.tool_level(tool).is_none());
        let cost = |tool: &String| self.catalog.tool_cost(tool, ToolLevel::Basic).unwrap();
        let sheet = self.catalog.sheet_cost("veg_tan", "panel", Grade::Standard).unwrap();
        missing.map(cost).sum::<u32>() + sheet
    }

    /// Makes key fobs until the coins are enough, then makes this item.
    fn work_up_to(&mut self, item: &str) {
        let tier = self.catalog.facts().items[item].tier;
        while self.shop.open_tier() < tier || self.shop.coins() < self.missing_coins(item) {
            assert!(self.minutes < 300, "too slow: {:#?}", self.log);
            let holder = tier > 2 && self.shop.open_tier() > 1;
            let made = if holder {
                self.make("card_holder", "veg_tan") || self.buy_panel("veg_tan")
            } else {
                self.make("key_fob", "pull_up")
            };
            if !made {
                self.make_free_key_fob();
            }
        }
        let tools = self.catalog.facts().items[item].leathers["veg_tan"].tools.clone();
        for tool in tools {
            self.buy_tool(&tool, ToolLevel::Basic);
        }
        while !self.make(item, "veg_tan") {
            assert!(self.buy_panel("veg_tan"), "{:#?}", self.log);
        }
        self.note(&format!("FIRST {item}"));
    }
}

#[test]
fn a_beginner_makes_new_items_in_the_first_hour() {
    for quality in [60, 75] {
        for spends in [false, true] {
            let mut player = Beginner::new(quality);
            // A good knife and a new leather, before the first item.
            if spends {
                player.buy_tool("craft_knife", ToolLevel::Good);
                assert!(player.buy_panel("pull_up"));
            }
            player.work_up_to("card_holder");
            let card_holder = player.minutes;
            player.work_up_to("folding_wallet");
            println!("quality {quality}, spends {spends}: {:#?}", player.log);
            // The tier opens after 10 minutes. The coins must be enough then, or soon after it.
            assert!(card_holder <= if spends { 40 } else { 25 }, "{card_holder} min");
            assert!(player.minutes <= 90, "{} min", player.minutes);
        }
    }
}

/// The items that the game shows now.
const ITEMS: [&str; 9] = [
    "key_fob",
    "bookmark",
    "card_holder",
    "coin_pouch",
    "glasses_case",
    "passport_cover",
    "folding_wallet",
    "clutch",
    "zip_wallet",
];

impl Beginner {
    /// The cheapest new sheets for this item. `None` when the stock has enough leather.
    fn missing_sheets(&self, item: &str, leather: &str) -> Option<(u32, String, usize)> {
        let pieces = pieces_mm(&self.catalog, item, leather);
        let stock: Vec<_> = self.shop.sheets().iter().filter(|s| s.leather == leather).collect();
        if find_layout(&stock, pieces).is_some() {
            return None;
        }
        let sizes = self.catalog.prices().leathers[leather].sheets.iter();
        let options = sizes.filter_map(|size| {
            let count = self.catalog.sheets_needed(item, leather, size)?;
            let cost = self.catalog.sheet_cost(leather, size, Grade::Standard)?;
            Some((cost * count as u32, size.clone(), count))
        });
        options.min()
    }

    fn missing_tools(&self, item: &str, leather: &str) -> Vec<String> {
        let tools = &self.catalog.facts().items[item].leathers[leather].tools;
        tools.iter().filter(|tool| self.shop.tool_level(tool).is_none()).cloned().collect()
    }

    fn cost(&self, item: &str, leather: &str) -> u32 {
        let tools = self.missing_tools(item, leather);
        let tools = tools.iter().map(|t| self.catalog.tool_cost(t, ToolLevel::Basic).unwrap());
        tools.sum::<u32>() + self.missing_sheets(item, leather).map_or(0, |sheets| sheets.0)
    }

    /// Buys what is missing, then makes and sells the item. False: too few coins.
    fn buy_and_make(&mut self, item: &str, leather: &str) -> bool {
        if self.cost(item, leather) > self.shop.coins() {
            return false;
        }
        for tool in self.missing_tools(item, leather) {
            assert!(self.buy_tool(&tool, ToolLevel::Basic));
        }
        if let Some((_, size, count)) = self.missing_sheets(item, leather) {
            for _ in 0..count {
                let (leather, size) = (leather.to_string(), size.clone());
                self.act(ShopAction::BuySheet { leather, size, grade: Grade::Standard }).unwrap();
            }
        }
        assert!(self.make(item, leather), "{item} in {leather}");
        true
    }
}

/// The player makes each new item one time. When the coins are too few, the player makes an item
/// again.
#[test]
fn a_careful_player_makes_all_items_without_much_repetition() {
    let c = catalog();
    let tier = |item: &str| c.facts().items[item].tier;
    for (quality, leather) in [(60, "veg_tan"), (75, "veg_tan"), (75, "pull_up"), (75, "carpincho")]
    {
        let mut player = Beginner::new(quality);
        let mut again = [0; 5];
        let mut known: Vec<&str> = Vec::new();
        while known.len() < ITEMS.len() {
            assert!(player.minutes < 900, "too slow: {:#?}", player.log);
            let open = player.shop.open_tier();
            let mut new: Vec<_> =
                ITEMS.into_iter().filter(|i| tier(i) <= open && !known.contains(i)).collect();
            new.sort_by_key(|item| (tier(item), player.cost(item, leather)));
            let made = new.iter().find(|item| player.buy_and_make(item, leather));
            if let Some(item) = made {
                println!(
                    "quality {quality}, {leather}: {} min, {} items, {item}, {} coins",
                    player.minutes,
                    player.made,
                    player.shop.coins()
                );
                known.push(item);
                continue;
            }
            again[usize::from(open)] += 1;
            // An item of the open tier also opens the next tier.
            known.sort_by_key(|item| std::cmp::Reverse(tier(item)));
            if !known.iter().any(|item| player.buy_and_make(item, leather)) {
                player.make_free_key_fob();
            }
        }
        println!("quality {quality}, {leather}: made again in each tier: {:?}", &again[1..]);
        // Tier 3 has only one item, and tier 4 needs two. So the player makes the wallet again.
        assert!(again.iter().all(|count| *count <= 1), "{again:?}");
        assert!(player.minutes <= 270, "{} min", player.minutes);
    }
}
