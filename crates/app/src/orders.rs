//! The orders of the customers in the game. The rules are in `shop::orders`.
//!
//! The player selects a customer and makes the item in the leather that the customer brought. After
//! the last step, the customer takes the item at once.

use std::collections::BTreeSet;

use bevy::prelude::*;
use craft::ecs::Bench;
use craft::{ItemWork, Run, Target};
use game_ui::guide::CustomerCame;
use game_ui::view::{
    Delivery, OrderView, OrdersView, ResultView, Stages, StepView, ToBuy, WishView,
};
use game_ui::{Place, Screens};
use leather_core::ecs::BenchSet;
use leather_data::{ColorUse, catalog as data, find_design};
use shop::ecs::{Save, ShopCatalog};
use shop::{
    Catalog, Details, Grade, Job, Mode, Order, SaveGame, Shop, ShopAction, ShopError, ShopEvent,
    ToolLevel, Wish, WorkPart,
};

use crate::levels;
use crate::missions::{self, Faces};
use crate::pictures::Pictures;
use crate::rush::Rush;
use crate::shop_views::Known;
use crate::trade::{OnBench, Trade, explain, item_name};

/// The customer brings leather of this grade.
pub const BROUGHT: Grade = Grade::Select;
/// A new customer comes when this part of the work is complete.
const NEWCOMER_AT: f32 = 0.5;

pub struct OrdersPlugin;

impl Plugin for OrdersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            bring_customer
                .after(BenchSet::Record)
                .run_if(resource_exists_and_changed::<Bench>)
                .run_if(|stages: Res<Stages>| stages.orders),
        );
    }
}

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

/// What the customer did with the finished item.
#[derive(Clone, Debug, PartialEq)]
pub struct Delivered {
    pub order: Order,
    pub price: u32,
    pub stars: u8,
    /// One for each wish.
    pub met: Vec<bool>,
    /// The customer is happy for the first time.
    pub is_first: bool,
    /// The level of the workshop that starts now.
    pub new_level: Option<u8>,
    /// The stars of the level before this item.
    pub stars_before: u32,
}

/// The work on the bench that is not for a customer.
pub fn own_job(shop: &Shop) -> Option<&Job> {
    shop.job(Mode::Shop).filter(|job| job.order.is_none())
}

impl Trade<'_> {
    /// The order that the player makes now, if it is for this item. Practice has no orders.
    fn order_for<'a>(&self, save: &'a SaveGame, item: &str, mode: Mode) -> Option<&'a Order> {
        let order = save.shop().order_on_bench().filter(|order| order.item == item);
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

    /// The name of the customer, and the line for the step where the player selects a colour or a
    /// design that the customer wants.
    pub fn name_order(&self, save: &SaveGame, work: &ItemWork, view: &mut StepView) {
        let Some(order) = self.order_of(save, work) else { return };
        let Some(customer) = order.customer() else { return };
        view.item.push_str(&format!(" for {}", customer.name));
        if let Some(line) = wish_line(order, &customer.name, work) {
            view.note =
                Some(view.note.take().map_or(line.clone(), |note| format!("{note} {line}")));
        }
    }

    /// Puts the order on the bench, or continues it. The missing tools are bought first. Other work
    /// on the bench is lost. Gives the item and its leather.
    pub fn make_order(
        &mut self,
        save: &mut SaveGame,
        id: &str,
    ) -> Result<(String, String), String> {
        let id: u32 = id.parse().map_err(|_| ShopError::NoOrder.to_string())?;
        let order = save.shop().orders().iter().find(|order| order.id == id).cloned();
        let order = order.ok_or_else(|| ShopError::NoOrder.to_string())?;
        let job = save.shop().job(Mode::Shop);
        if job.is_none_or(|job| job.order != Some(id)) {
            for tool in save.shop().missing_tools(&self.catalog.0, &order.item, &order.leather) {
                let action = ShopAction::BuyTool { tool, level: ToolLevel::Basic };
                self.act(save, action).map_err(|error| explain(&error))?;
            }
            if save.shop().job(Mode::Shop).is_some() {
                self.give_up(save, Mode::Shop);
            }
            let action = ShopAction::StartOrder { order: id };
            self.act(save, action).map_err(|error| explain(&error))?;
        }
        *self.on_bench = OnBench { grade: Some(BROUGHT), ..default() };
        Ok((order.item, order.leather))
    }

    /// The customer takes the finished item.
    pub fn deliver(&mut self, save: &mut SaveGame, order: Order, made: u32) -> Result<(), String> {
        let before = save.shop().level_stars(&self.catalog.0).map_or(0, |(now, _)| now);
        let action = ShopAction::Deliver { order: order.id, made };
        let event = self.act(save, action).map_err(|error| explain(&error))?;
        if let ShopEvent::Delivered { price, stars, met, is_first, new_level, .. } = event {
            let stars_before = before;
            self.on_bench.delivered =
                Some(Delivered { order, price, stars, met, is_first, new_level, stars_before });
        }
        Ok(())
    }
}

/// What the customer wants at this step, for example `Rosa wants blue thread.`
fn wish_line(order: &Order, name: &str, work: &ItemWork) -> Option<String> {
    let is_design = matches!(work.target(), Target::Design { .. });
    let what = if is_design { None } else { Some(work.open_color()?) };
    let wish = match what {
        None => order.design().map(|design| format!("the {}", design_text(design))),
        Some(what) => order.color(what).map(|color| color_text(what, color)),
    };
    let Some(wish) = wish else { return missions::choice_line(order, what) };
    Some(format!("{name} wants {}.", wish.to_lowercase()))
}

/// While the player works, a new customer comes into the workshop. The shop gives an error when all
/// places are full, so the same work brings only one.
fn bring_customer(
    bench: Res<Bench>,
    rush: Res<Rush>,
    faces: Res<Faces>,
    mut save: ResMut<Save>,
    mut trade: Trade,
    mut came: MessageWriter<CustomerCame>,
    mut tried: Local<Option<u32>>,
) {
    let save = save.bypass_change_detection();
    let Some(order) = trade.order_of(&save.0, &bench.0).filter(|_| !rush.is_on()) else { return };
    let id = order.id;
    if *tried == Some(id) || levels::part_done(&bench.0).is_none_or(|part| part < NEWCOMER_AT) {
        return;
    }
    *tried = Some(id);
    // A full workshop is not an error for the player, so it makes no sound.
    let places = trade.catalog.0.prices().orders.places(save.0.shop().level());
    if save.0.shop().waiting().count() >= places {
        return;
    }
    let Ok(ShopEvent::CustomerCame { order }) = trade.act(&mut save.0, ShopAction::AddCustomer)
    else {
        return;
    };
    let order = save.0.shop().orders().iter().find(|one| one.id == order);
    if let Some(customer) = order.and_then(|order| order.customer()) {
        came.write(CustomerCame { name: customer.name.clone(), face: faces.get(&customer.id) });
    }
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

/// What the customer wants, in some words. `met`: the customer has the item.
fn wish_text(catalog: &Catalog, wish: &Wish, met: Option<bool>) -> String {
    let score = catalog.prices().orders.part_score;
    match wish {
        Wish::Letters(letters) => format!("The letters {letters}"),
        Wish::Color(what, id) => color_text(*what, id),
        Wish::Design(id) => design_text(id),
        Wish::Part(WorkPart::Stitches) => format!("Good stitches, {score} or more"),
        Wish::Part(WorkPart::Edges) => format!("Good edges, {score} or more"),
        Wish::Goal(goal) => missions::goal_text(goal, met),
    }
}

fn wish_views(catalog: &Catalog, order: &Order, met: Option<&[bool]>) -> Vec<WishView> {
    let wish = |(i, wish)| {
        let met = met.and_then(|met| met.get(i).copied());
        WishView { text: wish_text(catalog, wish, met), met }
    };
    order.wishes.iter().enumerate().map(wish).collect()
}

/// The wishes that do not change during the work, for the card on the bench.
pub fn plain_wishes(catalog: &Catalog, order: &Order) -> Vec<String> {
    let plain = order.wishes.iter().filter(|wish| !matches!(wish, Wish::Goal(_)));
    plain.map(|wish| wish_text(catalog, wish, None)).collect()
}

/// The tools that the player must buy first. `None` when nothing is missing.
fn tools_to_buy(shop: &Shop, catalog: &Catalog, order: &Order) -> Option<ToBuy> {
    let missing = shop.missing_tools(catalog, &order.item, &order.leather);
    if missing.is_empty() {
        return None;
    }
    let cost = missing.iter().filter_map(|tool| catalog.tool_cost(tool, ToolLevel::Basic));
    let price: u32 = cost.sum();
    let name = |id: &String| data().tool(id).map_or(id.clone(), |tool| tool.name.to_lowercase());
    let names: Vec<String> = missing.iter().map(name).collect();
    let mut text = format!("You need: {}.", names.join(", "));
    if let Some(more) = price.checked_sub(shop.coins()).filter(|more| *more > 0) {
        text.push_str(&format!(" You need {more} more coins. Help the other customers first."));
    }
    let can_pay = price <= shop.coins();
    Some(ToBuy { text, price, offers: Vec::new(), can_pay, needs_leather: false })
}

fn order_view(shop: &Shop, catalog: &Catalog, faces: &Faces, order: &Order) -> Option<OrderView> {
    let customer = order.customer()?;
    let on_bench = shop.order_on_bench() == Some(order);
    let reason = if shop.happy_customers().contains(order.customer.as_str()) {
        format!("Good to see you again! {}", order.reason())
    } else {
        order.reason().into()
    };
    // Work is lost only after the first cut.
    let other = shop.job(Mode::Shop).filter(|job| !on_bench && job.grade.is_some());
    let leather = data().leather(&order.leather);
    Some(OrderView {
        id: order.id.to_string(),
        item: order.item.clone(),
        item_name: item_name(&order.item),
        picture: None,
        name: customer.name.clone(),
        work: customer.work.clone(),
        face: faces.get(&order.customer),
        bust: faces.bust(&order.customer),
        reason,
        leather: leather.map_or(String::new(), |leather| leather.name.to_lowercase()),
        wishes: wish_views(catalog, order, None),
        price: order.price,
        effort: catalog.prices().orders.effort(order.effort).points as u8,
        started: on_bench.then_some(0.0),
        to_buy: tools_to_buy(shop, catalog, order).filter(|_| !on_bench),
        replaces: other.map(|job| item_name(&job.item)),
        is_new: false,
    })
}

/// Fills the workshop with the customers.
pub fn show_orders(
    known: Res<Known>,
    catalog: Res<ShopCatalog>,
    (pictures, faces): (Res<Pictures>, Res<Faces>),
    screens: Res<Screens>,
    save: Res<Save>,
    mut view: ResMut<OrdersView>,
    // The orders that the player saw at the last visit.
    (mut seen, mut was_here): (Local<BTreeSet<u32>>, Local<bool>),
) {
    let Some(shop) = &known.0 else { return };
    let here = screens.place() == Place::Choose;
    let (comes, leaves) = (here && !*was_here, !here && *was_here);
    *was_here = here;
    if leaves {
        *seen = shop.orders().iter().map(|order| order.id).collect();
    }
    if !(known.is_changed() || comes) {
        return;
    }
    let started = levels::started(&save.0, true);
    let orders = shop.orders().iter().filter_map(|order| {
        let view = order_view(shop, &catalog.0, &faces, order)?;
        Some(OrderView {
            picture: pictures.get(&order.item),
            is_new: !seen.is_empty() && !seen.contains(&order.id),
            started: view.started.map(|_| started.get(&order.item).copied().unwrap_or(0.0)),
            ..view
        })
    });
    let stars = shop.level_stars(&catalog.0);
    let new = OrdersView {
        level: shop.level().into(),
        stars: stars.map(|(now, all)| (now as usize, all as usize)),
        places: catalog.0.prices().orders.places(shop.level()),
        orders: orders.collect(),
    };
    view.set_if_neq(new);
}

/// What the customer says about the item.
fn words(order: &Order, stars: u8) -> String {
    match stars {
        3 => order.customer().map_or("", |customer| &customer.lines.happy),
        2 => "Good work. Thank you!",
        _ => "I can use it. Thank you!",
    }
    .into()
}

/// The customer on the result screen.
pub fn show_delivery(
    on_bench: Res<OnBench>,
    catalog: Res<ShopCatalog>,
    faces: Res<Faces>,
    mut view: ResMut<ResultView>,
) {
    let order = on_bench.delivered.as_ref().and_then(|done| {
        Some(Delivery {
            name: done.order.customer()?.name.clone(),
            face: faces.get(&done.order.customer),
            stars: done.stars,
            price: done.price,
            words: words(&done.order, done.stars),
            wishes: wish_views(&catalog.0, &done.order, Some(&done.met)),
        })
    });
    if view.order != order {
        view.order = order;
    }
}
