//! The workshop: customers wait behind the counter, and each one shows what to make. A click on a
//! customer opens the card of the order.

use super::*;
use crate::action::UiAction;
use crate::guide::Cutout;
use crate::lively::Calls;
use crate::nav::Question;
use crate::view::{Bust, ToBuy};
use crate::widgets::{coin, coins, face, star};

/// The height of the counter.
const COUNTER: f32 = 116.0;
/// The space below the tabs.
const TOP: f32 = 66.0;
/// The space for one customer.
const WIDEST: f32 = 300.0;
/// The bubble is this part of the width of the customer.
const BUBBLE: f32 = 0.46;
/// This part of the bubble is above the head.
const RAISED: f32 = 0.5;
/// The time between two customers who arrive.
const STEP_SECONDS: f32 = 0.09;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let full = Node { width: percent(100), height: percent(100), ..column(0.0) };
    p.spawn((full, Pickable::IGNORE)).with_children(|p| {
        p.spawn((Node { min_height: px(TOP), flex_shrink: 0.0, ..default() }, Pickable::IGNORE))
            .with_children(|p| place_buttons(p, theme, &v.stages, Place::Choose));
        sign(p, v);
        customers(p, v);
        counter(p, v);
    });
}

/// The level of the workshop and the coins.
fn sign(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let view = &v.orders;
    let line = Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::FlexStart,
        margin: UiRect { left: px(EDGE), right: px(EDGE), top: px(8), bottom: px(0) },
        flex_shrink: 0.0,
        ..row(16.0)
    };
    p.spawn((line, Pickable::IGNORE)).with_children(|p| {
        let plate = Node { padding: UiRect::axes(px(24), px(13)), ..row(16.0) };
        p.spawn((dark_panel(plate), Pickable::IGNORE)).with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Heading, format!("Workshop {}", view.level)));
            let Some((now, all)) = view.stars else { return };
            p.spawn((
                Node { width: px(150), height: px(18), flex_shrink: 0.0, ..default() },
                Skin::row(now, all, 12, Ground::Dark),
            ));
            p.spawn(row(5.0)).with_children(|p| {
                p.spawn(star(25.0, true, Ground::Dark));
                p.spawn(theme.light_text(TextStyle::Name, format!("{now} of {all}")));
            });
        });
        let purse = Node { padding: UiRect::axes(px(20), px(13)), ..row(0.0) };
        p.spawn((dark_panel(purse), Pickable::IGNORE)).with_children(|p| coins(p, theme, &v.purse));
    });
}

/// The width of one customer.
fn width(v: &Views) -> f32 {
    let count = v.orders.orders.len().max(1) as f32;
    // The head and the bubble must fit below the sign.
    let shape = Bust::SIZE.y / Bust::SIZE.x + BUBBLE * RAISED;
    let high = (v.canvas.0.y - COUNTER - TOP - 76.0) / shape;
    ((v.canvas.0.x - 2.0 * EDGE) / count).min(WIDEST).min(high.max(120.0))
}

fn customers(p: &mut ChildSpawnerCommands, v: &Views) {
    let node = Node {
        flex_grow: 1.0,
        min_height: px(0),
        justify_content: JustifyContent::SpaceEvenly,
        align_items: AlignItems::FlexEnd,
        padding: UiRect::horizontal(px(EDGE)),
        ..default()
    };
    let width = width(v);
    p.spawn((node, Pickable::IGNORE)).with_children(|p| {
        for (i, order) in v.orders.orders.iter().enumerate() {
            customer(p, v, order, width, i);
        }
    });
}

fn customer(p: &mut ChildSpawnerCommands, v: &Views, order: &OrderView, width: f32, number: usize) {
    let theme = &v.theme;
    let size = Vec2::new(width, width * Bust::SIZE.y / Bust::SIZE.x);
    let node = Node {
        width: px(size.x),
        height: px(size.y),
        flex_shrink: 0.0,
        align_items: AlignItems::FlexEnd,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let label = format!("{}: {}", order.name, order.item_name);
    let mut button = own_button(p, ButtonLook::Clear, &label, false, node, |p| {
        match &order.bust {
            Some(bust) => {
                let image = ImageNode::new(bust.image.clone()).with_rect(bust.rect(false));
                // The bubble is on the right side.
                let node = Node {
                    width: percent(100),
                    height: percent(100),
                    right: percent(6),
                    ..default()
                };
                p.spawn((node, image, Pickable::IGNORE));
            }
            None => _ = p.spawn(face(order.face.as_ref(), false, width * 0.5)),
        }
        bubble(p, v, order, width * BUBBLE);
        if order.is_new {
            new_label(p, theme);
        }
    });
    button.insert(Do::ShowOrder(order.id.clone()));
    // Unfinished work calls. A new player has one customer, who calls too.
    if order.started.is_some() || v.orders.orders.len() == 1 {
        button.insert(Calls);
    }
    let delay = STEP_SECONDS * (number as f32 + 1.0);
    button.insert(if order.is_new {
        Arrive::from_right(size.x * 1.4, delay + 0.25)
    } else {
        Arrive::from_below(size.y * 0.35, delay)
    });
}

/// What the customer thinks of: the item in a white bubble beside the head.
fn bubble(p: &mut ChildSpawnerCommands, v: &Views, order: &OrderView, size: f32) {
    let small = |right: f32, top: f32, size: f32| {
        let node = Node {
            position_type: PositionType::Absolute,
            right: px(right),
            top: px(top),
            width: px(size),
            height: px(size),
            border_radius: BorderRadius::MAX,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        (node, Skin::PAPER, shadow(3.0), Pickable::IGNORE)
    };
    let top = -size * RAISED;
    p.spawn(small(size * 0.82, top + size * 0.95, size * 0.15));
    p.spawn(small(0.0, top, size)).with_children(|p| {
        item(p, v, order, size * 0.84);
        if let Some(part) = order.started {
            let bar = Node {
                position_type: PositionType::Absolute,
                bottom: px(size * 0.06),
                width: percent(56),
                height: px(16),
                ..default()
            };
            let done = (part * 100.0).round() as usize;
            p.spawn((bar, Skin::row(done, 100, 6, Ground::Paper), Pickable::IGNORE));
        }
    });
}

fn item(p: &mut ChildSpawnerCommands, v: &Views, order: &OrderView, size: f32) {
    let cutout: Option<&Cutout> = v.cutouts.items.get(&order.item);
    match cutout {
        Some(cutout) => _ = p.spawn(cutout_in(cutout, Vec2::splat(size))),
        None => {
            let name = v.theme.text(TextStyle::Name, order.item_name.clone());
            p.spawn((name, TextLayout { justify: Justify::Center, ..default() }, Pickable::IGNORE));
        }
    }
}

fn new_label(p: &mut ChildSpawnerCommands, theme: &Theme) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: percent(8),
        top: percent(12),
        padding: UiRect::axes(px(12), px(5)),
        border_radius: BorderRadius::all(px(8)),
        ..default()
    };
    let turn = UiTransform::from_rotation(Rot2::degrees(-9.0));
    p.spawn((node, turn, Skin::sewn(Hide::Red, 3), shadow(4.0), Pickable::IGNORE))
        .with_child((theme.light_text(TextStyle::Name, "New"), Pickable::IGNORE));
}

/// The counter in front of the customers, with a tag for each one.
fn counter(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let node = Node {
        height: px(COUNTER),
        flex_shrink: 0.0,
        justify_content: JustifyContent::SpaceEvenly,
        align_items: AlignItems::Center,
        padding: UiRect::horizontal(px(EDGE)),
        border: UiRect::top(px(5)),
        ..default()
    };
    let edge = BorderColor::all(Color::srgb_u8(150, 96, 52));
    let width = width(v);
    p.spawn((node, Skin::Wood, edge, shadow(12.0), ZIndex(1))).with_children(|p| {
        for order in &v.orders.orders {
            let place = Node {
                width: px(width),
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..default()
            };
            p.spawn((place, Pickable::IGNORE)).with_children(|p| {
                let node = Node {
                    padding: UiRect::axes(px(18), px(9)),
                    border_radius: BorderRadius::all(px(6)),
                    align_items: AlignItems::Center,
                    ..column(1.0)
                };
                p.spawn((node, Skin::PAPER, shadow(4.0), Pickable::IGNORE)).with_children(|p| {
                    p.spawn(theme.text(TextStyle::Heading, order.name.clone()));
                    p.spawn(row(7.0)).with_children(|p| {
                        p.spawn(coin(19.0));
                        p.spawn(theme.text(TextStyle::Name, order.price.to_string()));
                        p.spawn(theme.soft_text(TextStyle::Body, effort_name(order.effort)));
                    });
                });
            });
        }
    });
}

fn effort_name(effort: u8) -> &'static str {
    match effort {
        0 | 1 => "Easy",
        2 => "Medium",
        _ => "Hard",
    }
}

/// The card of one order: who wants what, and one button.
pub(super) fn build_order(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let order = v.open_order.0.as_deref().and_then(|id| v.orders.order(id));
    let Some(order) = order else { return };
    let grow = v.grow();
    let node = Node {
        width: px((700.0 * grow.sqrt()).min(v.canvas.0.x * 0.96)),
        max_height: percent(96),
        margin: UiRect::all(auto()),
        padding: UiRect::all(px(20)),
        align_items: AlignItems::Stretch,
        column_gap: px(20),
        ..default()
    };
    p.spawn((dark_panel(node), Arrive::new(Way::Grow, 0.0))).with_children(|p| {
        who(p, theme, order);
        let paper = Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            padding: UiRect::axes(px(26), px(20)),
            ..column(12.0)
        };
        p.spawn(paper_sheet(paper)).with_children(|p| {
            scroll_column(p, theme, "order", 12.0, |p| {
                p.spawn(Node { flex_shrink: 0.0, ..row(16.0) }).with_children(|p| {
                    let node = Node {
                        width: px(128),
                        height: px(128),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        flex_shrink: 0.0,
                        ..default()
                    };
                    p.spawn(node).with_children(|p| item(p, v, order, 128.0));
                    p.spawn(Node { flex_shrink: 1.0, ..column(2.0) }).with_children(|p| {
                        p.spawn(theme.text(TextStyle::Title, order.item_name.clone()));
                        let leather = format!("{} brings {}.", order.name, order.leather);
                        p.spawn(theme.soft_text(TextStyle::Body, leather));
                    });
                });
                p.spawn(Node { flex_shrink: 0.0, ..default() })
                    .with_child(theme.text(TextStyle::Body, format!("\"{}\"", order.reason)));
                if !order.wishes.is_empty() {
                    wish_list(p, theme, &order.wishes, &[]);
                }
                p.spawn(Node { flex_shrink: 0.0, ..row(9.0) }).with_children(|p| {
                    p.spawn(coin(28.0));
                    p.spawn(theme.text(TextStyle::Heading, order.price.to_string()));
                    let mut line = effort_name(order.effort).to_string();
                    if order.effort > 1 {
                        line += &format!(": each star counts {} times", order.effort);
                    }
                    p.spawn(theme.soft_text(TextStyle::Body, line));
                });
            });
            buttons(p, theme, order);
        });
    });
}

fn who(p: &mut ChildSpawnerCommands, theme: &Theme, order: &OrderView) {
    let node =
        Node { width: px(178), flex_shrink: 0.0, align_items: AlignItems::Center, ..column(2.0) };
    p.spawn(node).with_children(|p| {
        match &order.bust {
            Some(bust) => {
                let image = ImageNode::new(bust.image.clone()).with_rect(bust.rect(false));
                let size = (px(178), px(178.0 * Bust::SIZE.y / Bust::SIZE.x));
                let node = Node { width: size.0, height: size.1, ..default() };
                p.spawn((node, image, Pickable::IGNORE));
            }
            None => _ = p.spawn(face(order.face.as_ref(), false, 150.0)),
        }
        p.spawn(theme.light_text(TextStyle::Heading, order.name.clone()));
        p.spawn(theme.soft_light_text(TextStyle::Body, order.work.clone()));
    });
}

fn buttons(p: &mut ChildSpawnerCommands, theme: &Theme, order: &OrderView) {
    let make = UiAction::MakeOrder(order.id.clone());
    if let Some(ToBuy { text, .. }) = &order.to_buy {
        p.spawn(Node { flex_shrink: 0.0, ..default() })
            .with_child(theme.text(TextStyle::Body, text.clone()));
    }
    let node = Node { flex_shrink: 0.0, justify_content: JustifyContent::End, ..wrapped_row(12.0) };
    p.spawn(node).with_children(|p| {
        button(p, theme, ButtonLook::Normal, "Not now").insert(Do::Close(Panel::Order));
        let name = match &order.to_buy {
            _ if order.started.is_some() => "Continue".into(),
            Some(tools) => format!("Buy for {} and make", tools.price),
            None => "Make it".into(),
        };
        let mut main = button(p, theme, ButtonLook::Main, &name);
        main.entry::<Node>().and_modify(|mut node| {
            node.min_height = px(56);
            node.min_width = px(190);
        });
        main.insert(Calls);
        match &order.replaces {
            _ if order.to_buy.as_ref().is_some_and(|tools| !tools.can_pay) => {
                main.insert(bevy::ui::InteractionDisabled)
            }
            None => main.insert(Do::Send(make)),
            Some(other) => {
                let other = other.to_lowercase();
                main.insert(Do::Ask(Question {
                    title: format!("Stop the {other}?"),
                    text: format!(
                        "The {other} is not finished. If you stop it, you lose the work."
                    ),
                    yes: format!("Stop the {other}"),
                    action: make,
                }))
            }
        };
    });
}

/// One line for each wish. With an item, it says which wishes the item meets.
/// `times`: when each line comes on the result. Empty: all lines are there.
pub(super) fn wish_list(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    wishes: &[WishView],
    times: &[f32],
) {
    use crate::reveal::{Act, Show};
    p.spawn(Node { flex_shrink: 0.0, ..column(5.0) }).with_children(|p| {
        for (i, wish) in wishes.iter().enumerate() {
            let mut line = p.spawn(row(10.0));
            if let Some(at) = times.get(i) {
                line.insert(Show::new(Act::Appear, *at));
            }
            line.with_children(|p| {
                p.spawn(star(22.0, wish.met != Some(false), Ground::Paper));
                let text = match wish.met {
                    Some(false) => theme.soft_text(TextStyle::Body, wish.text.clone()),
                    _ => {
                        let (ink, text) = (theme.palette.ink, wish.text.clone());
                        theme.text_in(TextStyle::Body, Weight::Strong, ink, text)
                    }
                };
                p.spawn(Node { flex_shrink: 1.0, ..default() }).with_child(text);
            });
        }
    });
}
