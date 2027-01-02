//! Customers who order an item. They wait in the workshop, and the player selects one of them.
//!
//! The customer brings the leather and always takes the item. One to three stars tell how happy the
//! customer is. The stars give the coins, and they fill the level of the workshop.
//!
//! A new customer comes as the player works, never after a time. A customer who waited for some
//! finished orders leaves without a loss. One of the orders can always start without new tools.

use std::collections::BTreeSet;

use leather_data::{ColorUse, find_design};
use serde::{Deserialize, Deserializer, Serialize};

use crate::catalog::{Catalog, Effort, Grade, LeatherNeeds, ToolLevel};
use crate::customers::{Customer, customers};
use crate::goals::{Answer, Goal, GoalKind, counts, goals_of};
use crate::quality::PartScores;
use crate::sheet::random;
use crate::state::{Job, MadeItem, Shop, ShopError, ShopEvent};

/// A part of the work that a customer looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkPart {
    Stitches,
    Edges,
}

impl WorkPart {
    fn score(self, parts: &PartScores) -> Option<u8> {
        match self {
            Self::Stitches => parts.stitches,
            Self::Edges => parts.edges,
        }
    }
}

/// What a customer wants to see on the item. Without it, the customer has one star less.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wish {
    /// These letters are on the item.
    Letters(String),
    /// This part has the score `OrderPrices::part_score` or more.
    Part(WorkPart),
    /// A colour id of `leather_data::Catalog::colors_for`.
    Color(ColorUse, String),
    /// An id of `leather_data::DESIGNS`. The player carves or stamps it.
    Design(String),
    Goal(Goal),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: u32,
    /// An id of `customers`.
    pub customer: String,
    pub item: String,
    /// The customer brings this leather.
    pub leather: String,
    pub effort: Effort,
    pub wishes: Vec<Wish>,
    /// The coins for three stars.
    pub price: u32,
    /// The customer leaves after this number of finished orders.
    pub stay: u8,
}

impl Order {
    pub fn customer(&self) -> Option<&'static Customer> {
        customers().get(&self.customer)
    }

    pub fn reason(&self) -> &'static str {
        customers().reason(&self.item, self.id)
    }

    pub fn letters(&self) -> Option<&str> {
        self.wishes.iter().find_map(|wish| match wish {
            Wish::Letters(letters) => Some(letters.as_str()),
            _ => None,
        })
    }

    /// The colour that the customer wants for this work.
    pub fn color(&self, what: ColorUse) -> Option<&str> {
        self.wishes.iter().find_map(|wish| match wish {
            Wish::Color(wanted, id) if *wanted == what => Some(id.as_str()),
            _ => None,
        })
    }

    /// The design that the customer wants on the item.
    pub fn design(&self) -> Option<&str> {
        self.wishes.iter().find_map(|wish| match wish {
            Wish::Design(id) => Some(id.as_str()),
            _ => None,
        })
    }

    /// The wish for a good way to work, or for a surprise. There is one or none.
    pub fn goal(&self) -> Option<&Goal> {
        self.wishes.iter().find_map(|wish| match wish {
            Wish::Goal(goal) => Some(goal),
            _ => None,
        })
    }

    /// False when newer data does not have the item, the customer or a part of a wish.
    fn is_known(&self, catalog: &Catalog) -> bool {
        let item = catalog.facts().items.get(&self.item);
        let has_wishes = self.wishes.iter().all(|wish| match wish {
            Wish::Color(what, id) => {
                leather_data::catalog().colors_for(*what).iter().any(|color| color.id == *id)
            }
            Wish::Design(id) => find_design(id).is_some(),
            Wish::Goal(goal) => goal.is_known(),
            _ => true,
        });
        let suits = item.is_some_and(|item| item.leathers.contains_key(&self.leather));
        self.customer().is_some() && suits && has_wishes
    }
}

/// What the customer thinks of an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    /// One to three.
    pub stars: u8,
    /// What the customer pays for it.
    pub price: u32,
    /// One for each wish of the order.
    pub met: Vec<bool>,
}

/// The open orders, with the one on the bench. `Shop::repair` adds the first ones.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Orders {
    #[serde(deserialize_with = "read_orders")]
    open: Vec<Order>,
    last_id: u32,
    /// Orders have their own seed, so they do not change the flaws of the leather.
    seed: u64,
}

/// An order of an old version cannot be read. Then a new customer takes its place.
fn read_orders<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Order>, D::Error> {
    let orders = Vec::<serde_json::Value>::deserialize(from)?;
    Ok(orders.into_iter().filter_map(|order| serde_json::from_value(order).ok()).collect())
}

/// What the next customer wants.
#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    /// Easy, and the player has all the tools.
    Start,
    Effort(Effort),
}

/// Each newcomer of these levels is easy, because the player learns the game.
const ONLY_EASY: u8 = 1;
/// The choice between a normal, an easy and a hard order.
const CHANCES: [(f32, Effort); 3] =
    [(0.6, Effort::Normal), (0.8, Effort::Easy), (1.0, Effort::Hard)];

impl Shop {
    /// All open orders. The one on the bench is also here.
    pub fn orders(&self) -> &[Order] {
        &self.orders.open
    }

    /// The order on the bench.
    pub fn order_on_bench(&self) -> Option<&Order> {
        let id = self.own_job()?.order?;
        self.orders.open.iter().find(|order| order.id == id)
    }

    /// The customers who wait for the player.
    pub fn waiting(&self) -> impl Iterator<Item = &Order> {
        let on_bench = self.order_on_bench().map(|order| order.id);
        self.orders.open.iter().filter(move |order| Some(order.id) != on_bench)
    }

    /// The tools that the player must buy before this order.
    pub fn missing_tools(&self, catalog: &Catalog, item: &str, leather: &str) -> Vec<String> {
        let needs = catalog.facts().items.get(item).and_then(|item| item.leathers.get(leather));
        let tools = needs.into_iter().flat_map(|needs| &needs.tools);
        tools.filter(|tool| self.tool_level(tool).is_none()).cloned().collect()
    }

    /// The customers who got an item with three stars.
    pub fn happy_customers(&self) -> BTreeSet<&str> {
        let happy = self.made().iter().filter(|made| made.happy);
        happy.filter_map(|made| made.customer.as_deref()).collect()
    }

    /// What the customer thinks of this item, before the customer takes it.
    pub fn verdict(&self, catalog: &Catalog, order: u32, made: u32) -> Result<Verdict, ShopError> {
        let made = self.made().iter().find(|m| m.id == made).ok_or(ShopError::NoItem)?;
        let order = self.orders.open.iter().find(|o| o.id == order).ok_or(ShopError::NoOrder)?;
        if made.sold_for.is_some() {
            return Err(ShopError::AlreadySold);
        }
        if (&made.item, &made.leather) != (&order.item, &order.leather) {
            return Err(ShopError::OtherItem);
        }
        let met: Vec<_> = order.wishes.iter().map(|wish| is_met(catalog, wish, made)).collect();
        let missed = met.iter().filter(|met| !**met).count();
        let prices = &catalog.prices().orders;
        let stars = prices.stars(made.quality, missed);
        Ok(Verdict { stars, price: prices.pay(order.price, stars), met })
    }

    /// Puts the order on the bench. The customer gives the leather.
    pub(crate) fn start_order(
        &mut self,
        catalog: &Catalog,
        id: u32,
    ) -> Result<ShopEvent, ShopError> {
        if self.own_job().is_some() {
            return Err(ShopError::BenchFull);
        }
        let order = self.orders.open.iter().find(|o| o.id == id).ok_or(ShopError::NoOrder)?;
        let missing = self.missing_tools(catalog, &order.item, &order.leather);
        if !missing.is_empty() {
            return Err(ShopError::MissingTools(missing));
        }
        let Order { item, leather, .. } = order.clone();
        let unknown = || ShopError::Unknown(leather.clone());
        let (size, count) = catalog.cheapest_size(&item, &leather).ok_or_else(unknown)?;
        let size = catalog.prices().sheets[size];
        let sheets = (0..count)
            .map(|_| self.new_sheet(catalog, leather.clone(), Grade::Select, size))
            .collect();
        self.set_job(Job { order: Some(id), sheets, ..Job::new(item, leather) });
        Ok(ShopEvent::OrderStarted { order: id })
    }

    /// The customer takes the item and pays. Then the others wait one order less.
    pub(crate) fn deliver(
        &mut self,
        catalog: &Catalog,
        id: u32,
        made: u32,
    ) -> Result<ShopEvent, ShopError> {
        let Verdict { stars, price, met } = self.verdict(catalog, id, made)?;
        let place = self.orders.open.iter().position(|o| o.id == id).ok_or(ShopError::NoOrder)?;
        let order = self.orders.open.remove(place);
        let happy = stars == 3;
        let is_first = happy && !self.happy_customers().contains(order.customer.as_str());
        self.sell_to(made, price, Some(order.customer.clone()), stars)?;
        let new_level = self.add_stars(
            catalog,
            u32::from(stars) * catalog.prices().orders.effort(order.effort).points,
        );
        for other in &mut self.orders.open {
            other.stay = other.stay.saturating_sub(1);
        }
        self.orders.open.retain(|other| other.stay > 0);
        self.fill_orders(catalog, Some(&order));
        Ok(ShopEvent::Delivered { order: id, made, price, stars, met, is_first, new_level })
    }

    /// A new customer comes while the player works. There is one place for them.
    pub(crate) fn add_customer(&mut self, catalog: &Catalog) -> Result<ShopEvent, ShopError> {
        let places = catalog.prices().orders.places(self.level());
        if self.is_first_order() || self.waiting().count() >= places {
            return Err(ShopError::NoPlace);
        }
        let order = self.new_order(catalog, None).ok_or(ShopError::NoPlace)?;
        let id = order.id;
        self.orders.open.push(order);
        Ok(ShopEvent::CustomerCame { order: id })
    }

    /// The game starts with one customer. The others come after the first item.
    fn is_first_order(&self) -> bool {
        self.made().is_empty() && self.orders.open.first().is_some_and(|order| order.id == 1)
    }

    /// Removes orders that the data does not know, then fills the places.
    pub(crate) fn repair_orders(&mut self, catalog: &Catalog) {
        self.orders.open.retain(|order| order.is_known(catalog));
        if self.orders.last_id == 0 {
            self.orders.seed = self.seed();
        }
        if self.orders.last_id == 0 && self.made().is_empty() {
            self.orders.open.extend(first_order(catalog));
            self.orders.last_id = 1;
        }
        if !self.is_first_order() {
            self.fill_orders(catalog, None);
        }
    }

    fn fill_orders(&mut self, catalog: &Catalog, old: Option<&Order>) {
        let places = catalog.prices().orders.places(self.level());
        while self.orders.open.len() < places {
            let Some(new) = self.new_order(catalog, old) else { break };
            self.orders.open.push(new);
        }
    }

    /// The player has the tools for it.
    fn can_start(&self, catalog: &Catalog, item: &str, leather: &str) -> bool {
        self.missing_tools(catalog, item, leather).is_empty()
    }

    /// Easy orders are for items that the player knows for some time. Hard ones are for the newest
    /// items.
    fn suits_effort(&self, catalog: &Catalog, item: &str, effort: Effort) -> bool {
        let Some(from) = catalog.item_level(item) else { return false };
        let age = self.level().saturating_sub(from);
        match effort {
            Effort::Easy => age >= 2 || self.level() <= 3,
            Effort::Normal => (1..=4).contains(&age),
            Effort::Hard => age <= 1,
        }
    }

    /// An order for an open item. `old`: the order that the player finished now.
    fn new_order(&mut self, catalog: &Catalog, old: Option<&Order>) -> Option<Order> {
        let mut seed = self.orders.seed;
        let id = self.orders.last_id + 1;
        let waiting: Vec<&Order> = self.waiting().collect();
        let wanted = if !waiting.iter().any(|order| {
            order.effort == Effort::Easy && self.can_start(catalog, &order.item, &order.leather)
        }) {
            Wanted::Start
        } else if self.level() <= ONLY_EASY {
            Wanted::Effort(Effort::Easy)
        } else if waiting.iter().all(|order| order.effort != Effort::Hard) {
            Wanted::Effort(Effort::Hard)
        } else {
            let at = random(&mut seed);
            let chance = CHANCES.iter().find(|(to, _)| at < *to);
            Wanted::Effort(chance.map_or(Effort::Normal, |(_, effort)| *effort))
        };
        let effort = match wanted {
            Wanted::Start => Effort::Easy,
            Wanted::Effort(effort) => effort,
        };
        let busy: Vec<&Order> = self.orders.open.iter().chain(old).collect();

        let tier = self.open_tier(catalog);
        let facts = catalog.facts();
        let mut items: Vec<(&String, Vec<&String>)> = Vec::new();
        for (item, needs) in &facts.items {
            if !self.is_item_open(catalog, item) {
                continue;
            }
            let leathers = needs.leathers.keys().filter(|leather| {
                facts.leathers.get(*leather) <= Some(&tier)
                    && (wanted != Wanted::Start || self.can_start(catalog, item, leather))
            });
            let leathers: Vec<_> = leathers.collect();
            if !leathers.is_empty() {
                items.push((item, leathers));
            }
        }
        // Each rule counts only when it leaves something to select.
        keep(&mut items, |(item, _)| self.suits_effort(catalog, item, effort));
        keep(&mut items, |(item, _)| busy.iter().all(|order| order.item != **item));
        keep(&mut items, |(item, leathers)| {
            leathers.iter().any(|leather| self.can_pay_tools(catalog, item, leather))
        });
        // Most orders are for the newest of these items.
        let weight = |item: &str| f32::from(catalog.item_level(item).unwrap_or(1)).powi(2);
        let all: f32 = items.iter().map(|(item, _)| weight(item)).sum();
        let mut at = random(&mut seed) * all;
        let index = items.iter().position(|(item, _)| {
            at -= weight(item);
            at < 0.0
        });
        let (item, mut leathers) =
            items.swap_remove(index.unwrap_or(0).min(items.len().checked_sub(1)?));
        // The player sees many leathers.
        keep(&mut leathers, |leather| self.can_pay_tools(catalog, item, leather));
        keep(&mut leathers, |leather| busy.iter().all(|order| order.leather != **leather));
        keep(&mut leathers, |leather| self.made().iter().all(|made| made.leather != **leather));
        let leather = *pick(&mut seed, &leathers)?;
        let needs = &facts.items[item].leathers[leather];

        let count = catalog.prices().orders.people + usize::from(self.level()) - 1;
        let mut people: Vec<_> = customers().customers.iter().take(count).collect();
        keep(&mut people, |person| busy.iter().all(|order| order.customer != person.id));
        // The newest customer comes soon.
        let is_new = |person: &Customer| {
            self.made().iter().all(|made| made.customer.as_ref() != Some(&person.id))
        };
        if random(&mut seed) < 0.5 {
            keep(&mut people, |person| is_new(person));
        }
        let customer = *pick(&mut seed, &people)?;

        let prices = catalog.prices();
        let from = &prices.orders.effort(effort).wishes;
        let count = from.iter().filter(|from| self.level() >= **from).count();
        let wishes = new_wishes(catalog, item, leather, needs, customer, count, &mut seed);
        let order = Order {
            id,
            customer: customer.id.clone(),
            item: item.clone(),
            leather: leather.clone(),
            effort,
            wishes,
            price: catalog.order_price(item, leather, effort)?,
            stay: prices.orders.stay,
        };
        (self.orders.last_id, self.orders.seed) = (id, seed);
        Some(order)
    }

    /// The player has the tools, or can buy them now.
    fn can_pay_tools(&self, catalog: &Catalog, item: &str, leather: &str) -> bool {
        let missing = self.missing_tools(catalog, item, leather);
        let cost = missing.iter().filter_map(|tool| catalog.tool_cost(tool, ToolLevel::Basic));
        cost.sum::<u32>() <= self.coins()
    }
}

/// Keeps the good entries. When none is good, all stay.
fn keep<T>(list: &mut Vec<T>, is_good: impl Fn(&T) -> bool) {
    if list.iter().any(&is_good) {
        list.retain(is_good);
    }
}

/// The first customer of a new player: one small item, without a wish.
fn first_order(catalog: &Catalog) -> Option<Order> {
    let customer = customers().customers.first()?.id.clone();
    let item = catalog.prices().levels.first()?.items.first()?.clone();
    let leather = catalog.prices().scrap_leather.clone();
    let (effort, stay) = (Effort::Easy, catalog.prices().orders.stay);
    let price = catalog.order_price(&item, &leather, effort)?;
    Some(Order { id: 1, customer, item, leather, effort, wishes: Vec::new(), price, stay })
}

/// Wishes that an item in this leather can meet at the same time. One or none is a goal.
fn new_wishes(
    catalog: &Catalog,
    item: &str,
    leather: &str,
    needs: &LeatherNeeds,
    customer: &Customer,
    count: usize,
    seed: &mut u64,
) -> Vec<Wish> {
    let mut wishes = Vec::new();
    if count == 0 {
        return wishes;
    }
    // One wish is for the work on the item. The other one is for a good way to work.
    if count > 1 || random(seed) < 0.5 {
        let mut all = Vec::new();
        if needs.letters {
            all.push(Wish::Letters(customer.letters.clone()));
        }
        all.extend(needs.parts.iter().map(|part| Wish::Part(*part)));
        // The usual colour is first, and nobody must ask for it.
        let color = pick(seed, &needs.colors).and_then(|what| {
            let colors = leather_data::catalog().colors_for(*what).get(1..)?;
            Some(Wish::Color(*what, pick(seed, colors)?.id.clone()))
        });
        all.extend(color);
        all.extend(pick(seed, &needs.designs).cloned().map(Wish::Design));
        wishes.extend(pick(seed, &all).cloned());
    }
    if wishes.len() < count {
        let goal = new_goal(catalog, item, leather, needs, customer, &wishes, seed);
        wishes.extend(goal.map(Wish::Goal));
    }
    wishes
}

/// A customer asks for a kind of goal that they like in this part of their orders.
const LIKED: f32 = 0.7;

/// A goal that is possible in this leather, and that is not one of the other wishes.
fn new_goal(
    catalog: &Catalog,
    item: &str,
    leather: &str,
    needs: &LeatherNeeds,
    customer: &Customer,
    wishes: &[Wish],
    seed: &mut u64,
) -> Option<Goal> {
    let (row, perfect) = counts(&catalog.prices().orders, item, leather);
    // The customer already told the colour or the design.
    let is_told = |goal: &Goal| {
        wishes.iter().any(|wish| match (wish, goal) {
            (Wish::Color(told, _), Goal::Surprise(what) | Goal::Riddle(Answer::Color(what, _))) => {
                told == what
            }
            (Wish::Design(_), Goal::Riddle(Answer::Design(_))) => true,
            _ => false,
        })
    };
    let all = |kind: &GoalKind| {
        let goals = goals_of(*kind, needs, row, perfect);
        goals.into_iter().filter(|goal| !is_told(goal)).collect::<Vec<_>>()
    };
    let is_liked = random(seed) < LIKED;
    let kinds: Vec<_> = if is_liked { &customer.likes[..] } else { &GoalKind::ALL }
        .iter()
        .map(all)
        .filter(|goals| !goals.is_empty())
        .collect();
    // First the kind, because there are many riddles.
    let goals = pick(seed, &kinds).cloned().unwrap_or_else(|| vec![Goal::Row(row)]);
    pick(seed, &goals).cloned()
}

fn is_met(catalog: &Catalog, wish: &Wish, made: &MadeItem) -> bool {
    match wish {
        Wish::Letters(letters) => made.details.letters.as_ref() == Some(letters),
        Wish::Color(what, id) => made.details.colors.get(what) == Some(id),
        Wish::Design(id) => made.details.designs.contains(id),
        Wish::Part(part) => {
            part.score(&made.parts).is_some_and(|s| s >= catalog.prices().orders.part_score)
        }
        Wish::Goal(goal) => goal.is_met(&made.details),
    }
}

/// `None` only for an empty list.
fn pick<'a, T>(seed: &mut u64, list: &'a [T]) -> Option<&'a T> {
    list.get((random(seed) * list.len() as f32) as usize)
}
