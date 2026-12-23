//! The orders of the customers in the game. The rules are in `shop::orders`.
//!
//! An order does not hold the bench. The player selects an order, makes the item in the usual way,
//! and then gives an item to the customer. Any item of the correct kind is possible.

use bevy::prelude::*;
use craft::{ItemWork, Target};
use game_ui::view::{Choice, OrderOffer, OrderView, OrdersView, ResultView, Stages, WishView};
use game_ui::{Place, Screens};
use leather_data::{ColorUse, catalog as data, find_design};
use shop::ecs::{ShopCatalog, ShopOutput};
use shop::{
    Catalog, Details, Grade, Mode, Order, SaveGame, Shop, ShopAction, ShopError, ShopEvent, Wish,
    WorkPart, customers,
};

use crate::pictures::Pictures;
use crate::shop_views::Known;
use crate::trade::{self, OnBench, Trade, explain, item_name, leather_id};

/// The order slips show the price at this quality.
const SHOWN_QUALITY: u8 = 80;

/// What the shop must know about a finished item, for the wishes of the customers.
pub fn details(work: &ItemWork) -> Details {
    let color = |what| Some((what, work.color(what)?.to_owned()));
    Details {
        letters: work.stamped_letters().map(String::from),
        colors: ColorUse::ALL.into_iter().filter_map(color).collect(),
        designs: work.decorations().into_iter().map(String::from).collect(),
    }
}

impl Trade<'_> {
    /// The order that the player makes now, if it is for this item. Practice has no orders.
    fn order_for<'a>(&self, save: &'a SaveGame, item: &str, mode: Mode) -> Option<&'a Order> {
        let order = save.shop().chosen_order().filter(|order| order.item == item);
        order.filter(|_| self.is_open() && mode == Mode::Shop)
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
        let wish = if matches!(work.target(), Target::Design { .. }) {
            format!("the {}", design_text(order.design()?))
        } else {
            let what = work.open_color()?;
            color_text(what, order.color(what)?)
        };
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
    ) -> Result<(), String> {
        let order = read_id(order, ShopError::NoOrder)?;
        let made = read_id(made, ShopError::NoItem)?;
        self.act(save, ShopAction::Deliver { order, made }).map(drop).map_err(|e| explain(&e))
    }
}

fn read_id(id: &str, error: ShopError) -> Result<u32, String> {
    id.parse().map_err(|_| error.to_string())
}

/// The leather for the first screen. It is one that the player has, if possible.
fn best_leather(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<String> {
    let facts = catalog.facts().items.get(&order.item)?;
    let wanted_grade = order.wishes.iter().find_map(|wish| match wish {
        Wish::Grade(grade) => Some(*grade),
        _ => None,
    });
    let suits = |leather: &&str| order.leather().is_none_or(|wish| wish == *leather);
    let mut leathers = crate::views::LEATHERS
        .into_iter()
        .filter(|l| facts.leathers.contains_key(*l))
        .filter(suits);
    let in_stock = leathers.clone().find_map(|leather| {
        let fits = |g: &Grade| trade::has_leather(shop, catalog, &order.item, leather, *g);
        let grades: Vec<_> = trade::grades(shop, leather).filter(fits).collect();
        // The lowest grade that is good enough costs the player the least.
        let good = grades.iter().find(|grade| wanted_grade.is_none_or(|wanted| **grade >= wanted));
        let grade = good.or(grades.last())?;
        shop.check_start(catalog, &order.item, leather).is_ok().then(|| leather_id(leather, *grade))
    });
    // The first screen tells why the player cannot use this one yet.
    in_stock.or_else(|| {
        let leather = leathers.next()?;
        let grade = trade::grades(shop, leather).last();
        Some(grade.map_or_else(|| leather.into(), |grade| leather_id(leather, grade)))
    })
}

/// For example `Blue thread`.
fn color_text(what: ColorUse, id: &str) -> String {
    let work = match what {
        ColorUse::Dye => "dye",
        ColorUse::Thread => "thread",
        ColorUse::Edge => "edge paint",
        ColorUse::Metal => "metal",
    };
    data().color(what, Some(id)).map_or_else(String::new, |color| format!("{} {work}", color.name))
}

/// For example `Star design`.
fn design_text(id: &str) -> String {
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

/// What the customer pays for this item. `None` when the order is for a different item.
fn offer_view(shop: &Shop, catalog: &Catalog, order: &Order, made: u32) -> Option<OrderOffer> {
    let offer = shop.order_offer(catalog, order.id, made).ok()?;
    let quality = shop.made().iter().find(|m| m.id == made)?.quality;
    Some(OrderOffer {
        order: order.id.to_string(),
        made: made.to_string(),
        customer: order.customer()?.name.clone(),
        price: offer.price,
        quality,
        wishes: wish_views(catalog, order, Some(&offer.met)),
    })
}

/// The best price of all orders for this item. The order that the player selected comes first.
fn best_order(shop: &Shop, catalog: &Catalog, made: u32) -> Option<OrderOffer> {
    let offers = shop.orders().iter().filter_map(|order| {
        let is_chosen = shop.chosen_order() == Some(order);
        Some((is_chosen, offer_view(shop, catalog, order, made)?))
    });
    offers.max_by_key(|(is_chosen, offer)| (*is_chosen, offer.price)).map(|(_, offer)| offer)
}

/// The price when the item meets all wishes, and the price of the shop for the same item.
fn price_line(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<String> {
    let facts = catalog.facts();
    let is_open = |leather: &&str| facts.leathers.get(*leather) <= Some(&shop.open_tier());
    let leathers = facts.items.get(&order.item)?.leathers.keys().map(String::as_str);
    let leathers = leathers.filter(is_open).filter(|l| order.leather().is_none_or(|o| o == *l));
    let grade = |wish: &Wish| if let Wish::Grade(grade) = wish { Some(*grade) } else { None };
    let grade = order.wishes.iter().find_map(grade).unwrap_or(Grade::Standard);
    let price = |leather| catalog.sale_price(&order.item, leather, grade, SHOWN_QUALITY);
    let price = leathers.filter_map(price).min()?;
    let more = if order.leather().is_some() { "" } else { " or more" };
    let pays = catalog.order_price(price, order.wishes.iter());
    let line = format!("Quality {SHOWN_QUALITY} and all wishes: {pays} coins{more}.");
    Some(format!("{line} The shop pays {price}."))
}

fn order_view(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<OrderView> {
    let customer = order.customer()?;
    let offers = shop.shelf().filter_map(|made| offer_view(shop, catalog, order, made.id));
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
        reason: order.reason().into(),
        wishes: wish_views(catalog, order, None),
        price: price_line(shop, catalog, order).unwrap_or_default(),
        need,
        chosen: shop.chosen_order() == Some(order),
        offer: offers.max_by_key(|offer| offer.price),
    })
}

/// The line on the first screen about the selected order.
pub fn order_line(shop: &Shop, catalog: &Catalog) -> Option<(String, String)> {
    let order = shop.chosen_order()?;
    let wishes: Vec<_> = order.wishes.iter().map(|wish| wish_text(catalog, wish)).collect();
    let line = format!("For {}: {}.", order.customer()?.name, wishes.join(", "));
    Some((order.item.clone(), line))
}

/// Fills the screen with the orders. The thanks go away when the player leaves the screen.
pub fn show_orders(
    known: Res<Known>,
    catalog: Res<ShopCatalog>,
    pictures: Res<Pictures>,
    screens: Res<Screens>,
    mut outputs: MessageReader<ShopOutput>,
    mut view: ResMut<OrdersView>,
) {
    let Some(shop) = &known.0 else { return };
    let mut thanks = view.thanks.clone().filter(|_| screens.place() == Place::Orders);
    for ShopOutput(result) in outputs.read() {
        if let Ok(ShopEvent::Delivered { made, price, all_met, .. }) = result {
            thanks = thanks_line(shop, *made, *price, *all_met);
        }
    }
    if known.is_changed() {
        let orders = shop.orders().iter().filter_map(|order| {
            let picture = pictures.get(&order.item);
            Some(OrderView { picture, ..order_view(shop, &catalog.0, order)? })
        });
        let done = shop.made().iter().filter(|made| made.customer.is_some()).count();
        *view = OrdersView { coins: shop.coins(), done, orders: orders.collect(), thanks };
    } else if view.thanks != thanks {
        view.thanks = thanks;
    }
}

fn thanks_line(shop: &Shop, made: u32, price: u32, all_met: bool) -> Option<String> {
    let made = shop.made().iter().find(|m| m.id == made)?;
    let name = &customers().get(made.customer.as_ref()?)?.name;
    let words = match made.quality {
        _ if all_met => "It is exactly what I want. Thank you!",
        75.. => "It is not all that I asked for, but the work is good. Thank you!",
        _ => "It is not all that I asked for, but I can use it. Thank you.",
    };
    Some(format!("{name} pays {price} coins: \"{words}\""))
}

/// The customer on the result screen.
pub fn show_order_offer(
    known: Res<Known>,
    on_bench: Res<OnBench>,
    catalog: Res<ShopCatalog>,
    stages: Res<Stages>,
    mut view: ResMut<ResultView>,
) {
    let made = on_bench.made.zip(known.0.as_ref()).filter(|_| stages.orders);
    let order = made.and_then(|(made, shop)| best_order(shop, &catalog.0, made));
    if view.order != order {
        view.order = order;
    }
}
