//! Customers who order an item. An order has no time limit, and a refusal costs nothing.
//!
//! A customer pays the price of the shop, and more for each wish that the item meets. So an order
//! never pays less than the shop. Each order also has a bonus goal. See `Goal`.

use std::collections::BTreeSet;

use leather_data::{ColorUse, find_design};
use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, Grade, LeatherNeeds};
use crate::customers::{Customer, customers};
use crate::goals::{Answer, Goal, GoalKind, counts, goals_of};
use crate::quality::PartScores;
use crate::sheet::random;
use crate::state::{MadeItem, Shop, ShopError, ShopEvent};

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

/// What a customer pays more for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wish {
    Leather(String),
    /// These letters are on the item.
    Letters(String),
    /// Leather of this grade or a better one.
    Grade(Grade),
    /// This part has the score `OrderPrices::part_score` or more.
    Part(WorkPart),
    /// A colour id of `leather_data::Catalog::colors_for`.
    Color(ColorUse, String),
    /// An id of `leather_data::DESIGNS`. The player carves or stamps it.
    Design(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: u32,
    /// An id of `customers`.
    pub customer: String,
    pub item: String,
    pub wishes: Vec<Wish>,
    /// `None` only in an old save, before `Shop::repair`.
    #[serde(default)]
    pub goal: Option<Goal>,
}

impl Order {
    pub fn customer(&self) -> Option<&'static Customer> {
        customers().get(&self.customer)
    }

    pub fn reason(&self) -> &'static str {
        customers().reason(&self.item, self.id)
    }

    pub fn leather(&self) -> Option<&str> {
        self.wishes.iter().find_map(|wish| match wish {
            Wish::Leather(leather) => Some(leather.as_str()),
            _ => None,
        })
    }

    /// The lowest grade that the customer wants.
    pub fn grade(&self) -> Option<Grade> {
        self.wishes.iter().find_map(|wish| match wish {
            Wish::Grade(grade) => Some(*grade),
            _ => None,
        })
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

    /// False when newer data does not have the item, the customer or a part of a wish.
    fn is_known(&self, catalog: &Catalog) -> bool {
        let item = catalog.facts().items.get(&self.item);
        let suits = |item: &crate::ItemFacts| {
            self.leather().is_none_or(|leather| item.leathers.contains_key(leather))
        };
        let has_wishes = self.wishes.iter().all(|wish| match wish {
            Wish::Color(what, id) => {
                leather_data::catalog().colors_for(*what).iter().any(|color| color.id == *id)
            }
            Wish::Design(id) => find_design(id).is_some(),
            _ => true,
        });
        self.customer().is_some() && item.is_some_and(suits) && has_wishes
    }
}

/// What a customer pays for one item.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderOffer {
    pub price: u32,
    /// One for each wish of the order.
    pub met: Vec<bool>,
    /// The item meets the bonus goal.
    pub goal: bool,
}

impl OrderOffer {
    pub fn all_met(&self) -> bool {
        self.met.iter().all(|met| *met)
    }
}

/// The open orders. The save of a game without orders has none, and `Shop::repair` adds them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Orders {
    open: Vec<Order>,
    /// The order that the player makes now.
    chosen: Option<u32>,
    last_id: u32,
    /// Orders have their own seed, so they do not change the flaws of the leather.
    seed: u64,
}

impl Shop {
    pub fn orders(&self) -> &[Order] {
        &self.orders.open
    }

    /// The order that the player makes now.
    pub fn chosen_order(&self) -> Option<&Order> {
        self.orders.open.iter().find(|order| Some(order.id) == self.orders.chosen)
    }

    /// What the customer pays for an item of the player.
    pub fn order_offer(
        &self,
        catalog: &Catalog,
        order: u32,
        made: u32,
    ) -> Result<OrderOffer, ShopError> {
        let price = self.offer(catalog, made)?;
        let made = self.made().iter().find(|m| m.id == made).ok_or(ShopError::NoItem)?;
        let order = self.orders.open.iter().find(|o| o.id == order).ok_or(ShopError::NoOrder)?;
        if made.item != order.item {
            return Err(ShopError::OtherItem);
        }
        let met: Vec<_> = order.wishes.iter().map(|wish| is_met(catalog, wish, made)).collect();
        let paid = order.wishes.iter().zip(&met).filter(|(_, met)| **met).map(|(wish, _)| wish);
        let goal = order.goal.as_ref().is_some_and(|goal| goal.is_met(&made.details));
        Ok(OrderOffer { price: catalog.order_price(price, paid, goal), met, goal })
    }

    /// The customers who got an item that met their bonus goal.
    pub fn happy_customers(&self) -> BTreeSet<&str> {
        let happy = self.made().iter().filter(|made| made.goal_met);
        happy.filter_map(|made| made.customer.as_deref()).collect()
    }

    pub(crate) fn choose_order(&mut self, order: Option<u32>) -> Result<ShopEvent, ShopError> {
        if order.is_some_and(|id| self.orders.open.iter().all(|order| order.id != id)) {
            return Err(ShopError::NoOrder);
        }
        self.orders.chosen = order;
        Ok(ShopEvent::OrderChosen { order })
    }

    pub(crate) fn refuse_order(
        &mut self,
        catalog: &Catalog,
        order: u32,
    ) -> Result<ShopEvent, ShopError> {
        self.replace_order(catalog, order)?;
        Ok(ShopEvent::OrderRefused { order })
    }

    pub(crate) fn deliver(
        &mut self,
        catalog: &Catalog,
        order: u32,
        made: u32,
    ) -> Result<ShopEvent, ShopError> {
        let offer = self.order_offer(catalog, order, made)?;
        let (price, all_met, goal_met) = (offer.price, offer.all_met(), offer.goal);
        let customer = self.replace_order(catalog, order)?.customer;
        let is_first = goal_met && !self.happy_customers().contains(customer.as_str());
        self.sell_to(made, price, Some(customer), goal_met)?;
        Ok(ShopEvent::Delivered { order, made, price, all_met, goal_met, is_first })
    }

    /// Closes an order. A new one takes its place in the list.
    fn replace_order(&mut self, catalog: &Catalog, id: u32) -> Result<Order, ShopError> {
        let i = self.orders.open.iter().position(|order| order.id == id);
        let i = i.ok_or(ShopError::NoOrder)?;
        let old = self.orders.open.remove(i);
        if self.orders.chosen == Some(id) {
            self.orders.chosen = None;
        }
        if let Some(new) = self.new_order(catalog, Some(&old)) {
            self.orders.open.insert(i, new);
        }
        Ok(old)
    }

    /// Removes orders that the data does not know, then fills the list.
    pub(crate) fn repair_orders(&mut self, catalog: &Catalog) {
        let count = catalog.prices().orders.open;
        self.orders.open.retain(|order| order.is_known(catalog));
        self.orders.open.truncate(count);
        if self.chosen_order().is_none() {
            self.orders.chosen = None;
        }
        // Orders of an old save have no goal.
        let mut seed = self.orders.seed;
        for order in &mut self.orders.open {
            if order.goal.as_ref().is_none_or(|goal| !goal.is_known()) {
                order.goal = new_goal(catalog, order, &mut seed);
            }
        }
        self.orders.seed = seed;
        while self.orders.open.len() < count {
            let Some(new) = self.new_order(catalog, None) else { break };
            self.orders.open.push(new);
        }
    }

    /// True when the player has the tools for it. The leather can be too small or not in stock.
    fn can_make(&self, catalog: &Catalog, order: &Order) -> bool {
        let Some(item) = catalog.facts().items.get(&order.item) else { return false };
        let mut leathers = item.leathers.keys().filter(|l| order.leather().is_none_or(|o| o == *l));
        leathers.any(|leather| self.check_start(catalog, &order.item, leather).is_ok())
    }

    /// An order for an open item. The player can always make one or more of the open orders.
    /// `old`: the order that this one replaces.
    fn new_order(&mut self, catalog: &Catalog, old: Option<&Order>) -> Option<Order> {
        if self.orders.last_id == 0 {
            self.orders.seed = self.seed();
        }
        let mut seed = self.orders.seed;
        let id = self.orders.last_id + 1;
        let must_be_easy = !self.orders.open.iter().any(|order| self.can_make(catalog, order));
        let busy: Vec<&Order> = self.orders.open.iter().chain(old).collect();

        let facts = catalog.facts();
        let is_open = |leather: &String| facts.leathers.get(leather) <= Some(&self.open_tier());
        let mut items: Vec<(&String, u8, Vec<_>)> = Vec::new();
        for (id, item) in facts.items.iter().filter(|(_, item)| item.tier <= self.open_tier()) {
            let leathers = item.leathers.iter().filter(|(leather, _)| {
                is_open(leather)
                    && (!must_be_easy || self.check_start(catalog, id, leather).is_ok())
            });
            let leathers: Vec<_> = leathers.collect();
            if !leathers.is_empty() {
                items.push((id, item.tier, leathers));
            }
        }
        if items.iter().any(|(id, ..)| busy.iter().all(|order| order.item != **id)) {
            items.retain(|(id, ..)| busy.iter().all(|order| order.item != **id));
        }
        // Most orders are for the newest items.
        let weight = |tier: u8| f32::from(tier).powi(2);
        let mut at =
            random(&mut seed) * items.iter().map(|(_, tier, _)| weight(*tier)).sum::<f32>();
        let index = items.iter().position(|(_, tier, _)| {
            at -= weight(*tier);
            at < 0.0
        });
        let (item, tier, leathers) = items.get(index.unwrap_or(0))?;
        let (leather, needs) = pick(&mut seed, leathers)?;

        let mut people: Vec<_> = customers().customers.iter().collect();
        people.retain(|person| busy.iter().all(|order| order.customer != person.id));
        let customer = *pick(&mut seed, &people)?;

        let most = if *tier == 1 { 2 } else { 3 };
        let mut wishes = possible_wishes(catalog, leather, needs, customer, &mut seed);
        let count = 1 + (random(&mut seed) * most as f32) as usize;
        while wishes.len() > count {
            wishes.remove((random(&mut seed) * wishes.len() as f32) as usize);
        }
        // Some work is only possible in some leathers. Then the customer also names the leather.
        let all_leathers = facts.items[*item].leathers.values();
        let is_always_possible =
            |wish: &Wish| all_leathers.clone().all(|needs| needs.can_have(wish));
        if !matches!(wishes[0], Wish::Leather(_)) && !wishes.iter().all(is_always_possible) {
            wishes.insert(0, Wish::Leather((*leather).clone()));
            wishes.truncate(3);
        }
        let (customer, item) = (customer.id.clone(), (*item).clone());
        let mut order = Order { id, customer, item, wishes, goal: None };
        order.goal = new_goal(catalog, &order, &mut seed);
        (self.orders.last_id, self.orders.seed) = (id, seed);
        Some(order)
    }
}

impl LeatherNeeds {
    /// True when an item in this leather can have the work that the customer asks for.
    fn can_have(&self, wish: &Wish) -> bool {
        match wish {
            Wish::Leather(_) | Wish::Grade(_) => true,
            Wish::Letters(_) => self.letters,
            Wish::Part(part) => self.parts.contains(part),
            Wish::Color(what, _) => self.colors.contains(what),
            Wish::Design(id) => self.designs.contains(id),
        }
    }
}

/// All wishes that an item in this leather can meet at the same time. The leather is first.
fn possible_wishes(
    catalog: &Catalog,
    leather: &str,
    needs: &LeatherNeeds,
    customer: &Customer,
    seed: &mut u64,
) -> Vec<Wish> {
    let mut wishes = vec![Wish::Leather(leather.into())];
    if needs.letters {
        wishes.push(Wish::Letters(customer.letters.clone()));
    }
    wishes.push(Wish::Grade(catalog.prices().orders.grade));
    wishes.extend(needs.parts.iter().map(|part| Wish::Part(*part)));
    // One colour is sufficient. The usual colour is first, and nobody must ask for it.
    let color = pick(seed, &needs.colors).and_then(|what| {
        let colors = leather_data::catalog().colors_for(*what).get(1..)?;
        Some(Wish::Color(*what, pick(seed, colors)?.id.clone()))
    });
    wishes.extend(color);
    wishes.extend(pick(seed, &needs.designs).cloned().map(Wish::Design));
    wishes
}

/// A customer asks for a kind of goal that they like in this part of their orders.
const LIKED: f32 = 0.7;

/// A bonus goal that is possible in each leather that the customer accepts.
fn new_goal(catalog: &Catalog, order: &Order, seed: &mut u64) -> Option<Goal> {
    let item = catalog.facts().items.get(&order.item)?;
    let suits = |leather: &String| order.leather().is_none_or(|wish| wish == leather);
    let leathers = || item.leathers.iter().filter(|(leather, _)| suits(leather));
    let (leather, needs) = leathers().next()?;
    let (row, perfect) = counts(&catalog.prices().orders, &order.item, leather);
    let is_good = |goal: &Goal| {
        let is_possible = leathers().all(|(_, needs)| goal.is_possible(needs));
        // The customer already told the colour or the design.
        is_possible
            && match goal {
                Goal::Surprise(what) | Goal::Riddle(Answer::Color(what, _)) => {
                    order.color(*what).is_none()
                }
                Goal::Riddle(Answer::Design(_)) => order.design().is_none(),
                _ => true,
            }
    };
    let all = |kind: &GoalKind| {
        let goals = goals_of(*kind, needs, row, perfect).into_iter().filter(is_good);
        goals.collect::<Vec<_>>()
    };
    let likes = order.customer().map_or(&[][..], |customer| &customer.likes);
    let is_liked = random(seed) < LIKED;
    let kinds: Vec<_> = if is_liked { likes } else { &GoalKind::ALL }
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
        Wish::Leather(leather) => made.leather == *leather,
        Wish::Letters(letters) => made.details.letters.as_ref() == Some(letters),
        Wish::Grade(grade) => made.grade >= *grade,
        Wish::Color(what, id) => made.details.colors.get(what) == Some(id),
        Wish::Design(id) => made.details.designs.contains(id),
        Wish::Part(part) => {
            part.score(&made.parts).is_some_and(|s| s >= catalog.prices().orders.part_score)
        }
    }
}

/// `None` only for an empty list.
fn pick<'a, T>(seed: &mut u64, list: &'a [T]) -> Option<&'a T> {
    list.get((random(seed) * list.len() as f32) as usize)
}
