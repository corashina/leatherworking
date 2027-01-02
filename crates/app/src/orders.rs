//! The orders of the customers in the game. The rules are in `shop::orders`.
//!
//! An order does not hold the bench. The player selects an order, makes the item in the usual way,
//! and then gives an item to the customer. Any item of the correct kind is possible.

use std::collections::BTreeSet;

use bevy::prelude::*;
use craft::{ItemWork, Run, Target};
use game_ui::view::{
    BonusView, Choice, OrderOffer, OrderView, OrdersView, ResultView, Stages, WishView,
};
use game_ui::{Place, Screens};
use leather_data::{ColorUse, catalog as data, find_design};
use shop::ecs::{ShopCatalog, ShopOutput};
use shop::{
    Catalog, Details, Grade, Mode, Order, SaveGame, Shop, ShopAction, ShopError, ShopEvent, Wish,
    WorkPart, customers,
};

use crate::finds::Finds;
use crate::missions::{self, Faces, goal_view};
use crate::pictures::Pictures;
use crate::shop_views::Known;
use crate::trade::{self, OnBench, Trade, explain, item_name, leather_id};

/// The order slips show the price at this quality.
const SHOWN_QUALITY: u8 = 80;

/// What the shop must know about a finished item, for the wishes of the customers.
/// `run`: the live score of this item. Without it, the item cannot meet a goal of skill.
pub fn details(work: &ItemWork, run: Option<&Run>) -> Details {
    let color = |what| Some((what, work.color(what)?.to_owned()));
    Details {
        letters: work.stamped_letters().map(String::from),
        colors: ColorUse::ALL.into_iter().filter_map(color).collect(),
        designs: work.decorations().into_iter().map(String::from).collect(),
        feats: run.map(missions::feats).unwrap_or_default(),
    }
}

impl Trade<'_> {
    /// The order that the player makes now, if it is for this item. Practice has no orders.
    fn order_for<'a>(&self, save: &'a SaveGame, item: &str, mode: Mode) -> Option<&'a Order> {
        let order = save.shop().chosen_order().filter(|order| order.item == item);
        order.filter(|_| self.is_open() && mode == Mode::Shop)
    }

    /// The order that the item on the bench is for.
    pub fn order_of<'a>(&self, save: &'a SaveGame, work: &ItemWork) -> Option<&'a Order> {
        self.order_for(save, work.item(), self.mode()).filter(|_| self.has(work))
    }

    /// The letters that the customer wants on this item.
    pub fn order_letters(&self, save: &SaveGame, item: &str, mode: Mode) -> Option<String> {
        self.order_for(save, item, mode)?.letters().map(String::from)
    }

    /// The name of the customer who gets the item on the bench.
    pub fn customer_name(&self, save: &SaveGame, work: &ItemWork) -> Option<&'static str> {
        let order = self.order_for(save, work.item(), self.mode())?;
        Some(&order.customer()?.name)
    }

    /// A line for the step where the player selects a colour or a design that the customer wants.
    pub fn wish_line(&self, save: &SaveGame, work: &ItemWork) -> Option<String> {
        let order = self.order_for(save, work.item(), self.mode())?;
        let is_design = matches!(work.target(), Target::Design { .. });
        let what = if is_design { None } else { Some(work.open_color()?) };
        let wish = match what {
            None => order.design().map(|design| format!("the {}", design_text(design))),
            Some(what) => order.color(what).map(|color| color_text(what, color)),
        };
        let Some(wish) = wish else { return missions::choice_line(order, what) };
        Some(format!("{} wants {}.", order.customer()?.name, wish.to_lowercase()))
    }

    /// Selects the order, its item and a leather for it. The player can still change the leather.
    pub fn make_order(
        &mut self,
        save: &mut SaveGame,
        id: &str,
        choice: &mut Choice,
    ) -> Result<(), String> {
        let order = Some(read_id(id, ShopError::NoOrder)?);
        self.act(save, ShopAction::ChooseOrder { order }).map_err(|error| explain(&error))?;
        let Some(order) = save.shop().chosen_order() else { return Ok(()) };
        let leather = best_leather(save.shop(), &self.catalog.0, order);
        *choice = Choice {
            item: Some(order.item.clone()),
            leather: leather.or_else(|| choice.leather.take()),
        };
        Ok(())
    }

    pub fn put_back_order(&mut self, save: &mut SaveGame) {
        let _ = self.act(save, ShopAction::ChooseOrder { order: None });
    }

    pub fn refuse_order(&mut self, save: &mut SaveGame, id: &str) -> Result<(), String> {
        let order = read_id(id, ShopError::NoOrder)?;
        self.act(save, ShopAction::RefuseOrder { order }).map(drop).map_err(|e| explain(&e))
    }

    pub fn give_order(
        &mut self,
        save: &mut SaveGame,
        order: &str,
        made: &str,
        finds: &mut Finds,
        used: &BTreeSet<String>,
        pictures: &Pictures,
    ) -> Result<(), String> {
        let order = read_id(order, ShopError::NoOrder)?;
        let made = read_id(made, ShopError::NoItem)?;
        let event = self.act(save, ShopAction::Deliver { order, made }).map_err(|e| explain(&e))?;
        self.on_bench.gift = None;
        if let ShopEvent::Delivered { is_first: true, .. } = event {
            let gift = finds.add_gift(save, &self.catalog.0, made, used, pictures);
            self.on_bench.gift = gift.map(|gift| (made, gift));
        }
        Ok(())
    }
}

fn read_id(id: &str, error: ShopError) -> Result<u32, String> {
    id.parse().map_err(|_| error.to_string())
}

/// The leathers that the customer accepts.
fn leathers_for<'a>(
    catalog: &'a Catalog,
    order: &'a Order,
) -> impl Iterator<Item = &'static str> + use<'a> {
    let facts = catalog.facts().items.get(&order.item);
    let leathers = crate::views::LEATHERS.into_iter();
    let leathers =
        leathers.filter(move |l| facts.is_some_and(|facts| facts.leathers.contains_key(*l)));
    leathers.filter(|leather| order.leather().is_none_or(|wish| wish == *leather))
}

/// A leather that the player has, when the player also has the tools. Then the work can start.
fn leather_in_stock(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<String> {
    let wanted_grade = order.grade();
    leathers_for(catalog, order).find_map(|leather| {
        let fits = |g: &Grade| trade::has_leather(shop, catalog, &order.item, leather, *g);
        let grades: Vec<_> = trade::grades(shop, leather).filter(fits).collect();
        // The lowest grade that is good enough costs the player the least.
        let good = grades.iter().find(|grade| wanted_grade.is_none_or(|wanted| **grade >= wanted));
        let grade = good.or(grades.last())?;
        shop.check_start(catalog, &order.item, leather).is_ok().then(|| leather_id(leather, *grade))
    })
}

/// The leather for the first screen. It is one that the player has, if possible.
fn best_leather(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<String> {
    let suits = |leather: &&str| order.leather().is_none_or(|wish| wish == *leather);
    // If not, it is one that the shop sells. The first screen tells what is missing.
    leather_in_stock(shop, catalog, order).or_else(|| {
        let mut sold = trade::leathers_to_buy(shop, catalog, &order.item).into_iter();
        let leather = sold.find(suits).or_else(|| leathers_for(catalog, order).next())?;
        let grade = trade::grades(shop, leather).last();
        Some(grade.map_or_else(|| leather.into(), |grade| leather_id(leather, grade)))
    })
}

/// For example `Blue thread`.
pub fn color_text(what: ColorUse, id: &str) -> String {
    let work = match what {
        ColorUse::Dye => "dye",
        ColorUse::Thread => "thread",
        ColorUse::Edge => "edge paint",
        ColorUse::Metal => "metal",
    };
    data().color(what, Some(id)).map_or_else(String::new, |color| format!("{} {work}", color.name))
}

/// For example `Star design`.
pub fn design_text(id: &str) -> String {
    find_design(id).map_or_else(String::new, |design| format!("{} design", design.name))
}

fn wish_text(catalog: &Catalog, wish: &Wish) -> String {
    let score = catalog.prices().orders.part_score;
    match wish {
        Wish::Leather(id) => data().leather(id).map_or_else(|| id.clone(), |l| l.name.clone()),
        Wish::Letters(letters) => format!("Letters {letters}"),
        Wish::Grade(Grade::Prime) => "Prime leather".into(),
        Wish::Grade(grade) => {
            let mut name = trade::grade_id(*grade).to_string();
            name[..1].make_ascii_uppercase();
            format!("{name} leather or better")
        }
        Wish::Color(what, id) => color_text(*what, id),
        Wish::Design(id) => design_text(id),
        Wish::Part(WorkPart::Stitches) => format!("Stitches {score} or more"),
        Wish::Part(WorkPart::Edges) => format!("Edges {score} or more"),
    }
}

/// `met` is `None` without an item.
fn wish_views(catalog: &Catalog, order: &Order, met: Option<&[bool]>) -> Vec<WishView> {
    let wish = |(i, wish)| WishView {
        text: wish_text(catalog, wish),
        bonus: (catalog.prices().orders.bonus(wish) * 100.0).round() as u32,
        met: met.map(|met| met[i]),
    };
    order.wishes.iter().enumerate().map(wish).collect()
}

fn goal_of(catalog: &Catalog, order: &Order, met: Option<bool>) -> Option<BonusView> {
    let bonus = (catalog.prices().orders.goal_bonus * 100.0).round() as u32;
    order.goal.as_ref().map(|goal| goal_view(goal, bonus, met))
}

/// For each wish, then for the goal: the best order of this item is met. For the reveal.
pub fn order_marks(shop: &Shop, catalog: &Catalog, made: u32) -> Vec<bool> {
    let Some(order) = best_order(shop, catalog, None, made) else { return Vec::new() };
    let wishes = order.wishes.iter().map(|wish| wish.met);
    let goal = order.goal.as_ref().map(|goal| goal.met);
    wishes.chain(goal).map(|met| met == Some(true)).collect()
}

/// What the customer pays for this item. `None` when the order is for a different item.
fn offer_view(
    shop: &Shop,
    catalog: &Catalog,
    faces: Option<&Faces>,
    order: &Order,
    made: u32,
) -> Option<OrderOffer> {
    let offer = shop.order_offer(catalog, order.id, made).ok()?;
    let quality = shop.made().iter().find(|m| m.id == made)?.quality;
    Some(OrderOffer {
        order: order.id.to_string(),
        made: made.to_string(),
        customer: order.customer()?.name.clone(),
        price: offer.price,
        quality,
        wishes: wish_views(catalog, order, Some(&offer.met)),
        goal: goal_of(catalog, order, Some(offer.goal)),
        face: faces.and_then(|faces| faces.get(&order.customer)),
    })
}

/// The best price of all orders for this item. The order that the player selected comes first.
fn best_order(
    shop: &Shop,
    catalog: &Catalog,
    faces: Option<&Faces>,
    made: u32,
) -> Option<OrderOffer> {
    let offers = shop.orders().iter().filter_map(|order| {
        let is_chosen = shop.chosen_order() == Some(order);
        Some((is_chosen, offer_view(shop, catalog, faces, order, made)?))
    });
    offers.max_by_key(|(is_chosen, offer)| (*is_chosen, offer.price)).map(|(_, offer)| offer)
}

/// The price of good work that meets all wishes and the goal, and the price of the shop for it.
fn price_line(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<String> {
    let facts = catalog.facts();
    let is_open = |leather: &&str| facts.leathers.get(*leather) <= Some(&shop.open_tier());
    let leathers = facts.items.get(&order.item)?.leathers.keys().map(String::as_str);
    let leathers = leathers.filter(is_open).filter(|l| order.leather().is_none_or(|o| o == *l));
    let grade = order.grade().unwrap_or(Grade::Standard);
    let price = |leather| catalog.sale_price(&order.item, leather, grade, SHOWN_QUALITY);
    let price = leathers.filter_map(price).min()?;
    let more = if order.leather().is_some() { "" } else { " or more" };
    let pays = catalog.order_price(price, order.wishes.iter(), true);
    Some(format!("Pays {pays} coins{more}. The shop: {price}."))
}

fn order_view(shop: &Shop, catalog: &Catalog, faces: &Faces, order: &Order) -> Option<OrderView> {
    let customer = order.customer()?;
    let offers =
        shop.shelf().filter_map(|made| offer_view(shop, catalog, Some(faces), order, made.id));
    let mut leathers = catalog.facts().items.get(&order.item)?.leathers.keys();
    let starts = leathers.clone().filter(|l| order.leather().is_none_or(|o| o == *l));
    let mut starts = starts.map(|leather| shop.check_start(catalog, &order.item, leather));
    let need = if starts.clone().any(|start| start.is_ok()) {
        None
    } else {
        // The free leather is the simplest start, if the customer accepts it.
        let scrap = &catalog.prices().scrap_leather;
        let leather = order
            .leather()
            .or_else(|| leathers.find(|leather| *leather == scrap).map(String::as_str));
        let error = leather.map(|leather| shop.check_start(catalog, &order.item, leather));
        error.or_else(|| starts.next())?.err().map(|error| explain(&error))
    };
    Some(OrderView {
        id: order.id.to_string(),
        item: item_name(&order.item),
        picture: None,
        customer: format!("{}, {}", customer.name, customer.work),
        face: faces.get(&order.customer),
        reason: order.reason().into(),
        wishes: wish_views(catalog, order, None),
        goal: goal_of(catalog, order, None),
        starts: leather_in_stock(shop, catalog, order).is_some(),
        price: price_line(shop, catalog, order).unwrap_or_default(),
        need,
        chosen: shop.chosen_order() == Some(order),
        offer: offers.max_by_key(|offer| offer.price),
    })
}

/// The line on the first screen about the selected order.
pub fn order_line(shop: &Shop, catalog: &Catalog) -> Option<(String, String)> {
    let order = shop.chosen_order()?;
    let goal = order.goal.as_ref().map(|goal| goal_view(goal, 0, None).name);
    let wishes: Vec<_> =
        order.wishes.iter().map(|wish| wish_text(catalog, wish)).chain(goal).collect();
    let line = format!("For {}: {}.", order.customer()?.name, wishes.join(", "));
    Some((order.item.clone(), line))
}

/// Fills the screen with the orders. The thanks go away when the player leaves the screen.
pub fn show_orders(
    known: Res<Known>,
    catalog: Res<ShopCatalog>,
    (pictures, faces): (Res<Pictures>, Res<Faces>),
    on_bench: Res<OnBench>,
    screens: Res<Screens>,
    mut outputs: MessageReader<ShopOutput>,
    mut view: ResMut<OrdersView>,
) {
    let Some(shop) = &known.0 else { return };
    let mut thanks = view.thanks.clone().filter(|_| screens.place() == Place::Orders);
    for ShopOutput(result) in outputs.read() {
        if let Ok(ShopEvent::Delivered { made, price, all_met, .. }) = result {
            thanks = thanks_line(shop, *made, *all_met).map(|(name, words)| {
                let gift = on_bench.gift_for(*made);
                let gift = gift.map_or(String::new(), |gift| format!(" A parcel! {}", gift.line()));
                format!("{name} pays {price} coins: \"{words}\"{gift}")
            });
        }
    }
    if known.is_changed() {
        let orders = shop.orders().iter().filter_map(|order| {
            let picture = pictures.get(&order.item);
            Some(OrderView { picture, ..order_view(shop, &catalog.0, &faces, order)? })
        });
        let done = shop.made().iter().filter(|made| made.customer.is_some()).count();
        let orders = orders.collect();
        *view =
            OrdersView { coins: shop.coins(), done, orders, thanks, people: faces.people(shop) };
    } else if view.thanks != thanks {
        view.thanks = thanks;
    }
}

/// What the customer says about the item `made`, after the name of the customer.
pub fn thanks_line(shop: &Shop, made: u32, all_met: bool) -> Option<(String, String)> {
    let made = shop.made().iter().find(|m| m.id == made)?;
    let customer = customers().get(made.customer.as_ref()?)?;
    let words = match made.quality {
        _ if made.goal_met => &customer.lines.happy,
        _ if all_met => "It is exactly what I want. Thank you!",
        75.. => "Good work. Thank you!",
        _ => "I can use it. Thank you!",
    };
    Some((customer.name.clone(), words.into()))
}

/// The customer on the result screen.
pub fn show_order_offer(
    known: Res<Known>,
    on_bench: Res<OnBench>,
    catalog: Res<ShopCatalog>,
    (stages, faces): (Res<Stages>, Res<Faces>),
    mut view: ResMut<ResultView>,
) {
    let made = on_bench.made.zip(known.0.as_ref()).filter(|_| stages.orders);
    let order = made.and_then(|(made, shop)| best_order(shop, &catalog.0, Some(&faces), made));
    if view.order != order {
        view.order = order;
    }
}
