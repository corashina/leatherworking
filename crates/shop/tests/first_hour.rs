//! The first hour of a beginner with the first three items. The minutes are from the item data.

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
