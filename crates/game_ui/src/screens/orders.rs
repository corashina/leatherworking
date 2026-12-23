//! What the customers ask for. Each order is one slip of paper.

use super::*;
use crate::action::UiAction;
use crate::widgets::{coins, picture, rivet};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let done = match v.orders.done {
        0 => String::new(),
        1 => "1 order complete".into(),
        done => format!("{done} orders complete"),
    };
    let beside = |p: &mut ChildSpawnerCommands| {
        p.spawn(row(theme.gap)).with_children(|p| {
            p.spawn(theme.soft_light_text(TextStyle::Body, done));
            coins(p, theme, v.orders.coins);
        });
    };
    page(p, v, Place::Orders, "Orders", beside, |p| {
        let line = v.orders.thanks.clone().unwrap_or_else(|| {
            "Customers pay more than the shop. There is no time limit, and you can refuse.".into()
        });
        p.spawn(Node { flex_shrink: 0.0, ..default() })
            .with_child(theme.light_text(TextStyle::Body, line));
        scroll_column(p, theme, "orders", 0.0, |p| {
            p.spawn(Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Stretch,
                // The rivets are above the papers.
                padding: UiRect::top(px(6)),
                ..wrapped_row(theme.gap)
            })
            .with_children(|p| {
                for order in &v.orders.orders {
                    slip(p, theme, order);
                }
            });
        });
    });
}

fn slip(p: &mut ChildSpawnerCommands, theme: &Theme, order: &OrderView) {
    p.spawn((
        Node {
            // Three slips fill the row.
            width: px(374),
            padding: UiRect { left: px(24), right: px(24), top: px(30), bottom: px(20) },
            border_radius: BorderRadius::all(px(theme.radius)),
            justify_content: JustifyContent::SpaceBetween,
            ..column(theme.gap)
        },
        Skin::PAPER.select(order.chosen),
        shadow(6.0),
    ))
    .with_children(|p| {
        p.spawn(rivet(percent(48), auto(), px(9), auto()));
        p.spawn(column(theme.gap * 0.5)).with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, order.item.clone()));
            p.spawn(theme.soft_text(TextStyle::Name, order.customer.clone()));
            if order.picture.is_some() {
                p.spawn(picture(theme, order.picture.as_ref(), percent(100), px(120)));
            }
            p.spawn(theme.text(TextStyle::Body, format!("\"{}\"", order.reason)));
            let wishes = order.offer.as_ref().map_or(&order.wishes, |offer| &offer.wishes);
            wish_list(p, theme, wishes);
            p.spawn(theme.text(TextStyle::Body, order.price.clone()));
            if let Some(need) = &order.need {
                p.spawn(theme.soft_text(TextStyle::Body, need.clone()));
            }
        });
        p.spawn(column(theme.gap * 0.5)).with_children(|p| {
            let status = match &order.offer {
                Some(offer) => Some(format!("You have one with quality {}.", offer.quality)),
                None if order.chosen => Some("You make this order now.".into()),
                None => None,
            };
            if let Some(status) = status {
                p.spawn(theme.text(TextStyle::Name, status));
            }
            p.spawn(wrapped_row(8.0)).with_children(|p| {
                let mut entry = |look, name: &str, key: &str, action| {
                    let key = FocusKey(format!("{key} {}", order.id));
                    button(p, theme, look, name).insert((Do::Send(action), key));
                };
                let make = match &order.offer {
                    _ if order.chosen => "Continue",
                    Some(_) => "Make a new one",
                    None => "Make this",
                };
                match &order.offer {
                    Some(offer) => {
                        let name = format!("Give it for {} coins", offer.price);
                        entry(ButtonLook::Main, &name, "give", offer.action());
                        entry(
                            ButtonLook::Normal,
                            make,
                            "make",
                            UiAction::MakeOrder(order.id.clone()),
                        );
                    }
                    None => {
                        entry(ButtonLook::Main, make, "make", UiAction::MakeOrder(order.id.clone()))
                    }
                }
                if order.chosen {
                    entry(ButtonLook::Normal, "Put back", "put back", UiAction::PutBackOrder);
                } else {
                    let refuse = UiAction::RefuseOrder(order.id.clone());
                    entry(ButtonLook::Normal, "Refuse", "refuse", refuse);
                }
            });
        });
    });
}

/// One line for each wish. With an item, it says which wishes the item meets.
pub(super) fn wish_list(p: &mut ChildSpawnerCommands, theme: &Theme, wishes: &[WishView]) {
    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
        for wish in wishes {
            p.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(px(1)),
                padding: UiRect::bottom(px(3)),
                column_gap: px(12),
                ..default()
            })
            .insert(BorderColor::all(theme.palette.line))
            .with_children(|p| {
                let (text, bonus) = match wish.met {
                    Some(false) => (
                        theme.soft_text(TextStyle::Body, wish.text.clone()),
                        theme.soft_text(TextStyle::Body, "No"),
                    ),
                    met => {
                        let yes = if met.is_some() { "Yes, " } else { "" };
                        let bonus = format!("{yes}+{}%", wish.bonus);
                        (
                            theme.text(TextStyle::Body, wish.text.clone()),
                            theme.text_in(
                                TextStyle::Body,
                                Weight::Strong,
                                theme.palette.ink,
                                bonus,
                            ),
                        )
                    }
                };
                p.spawn(text);
                p.spawn(Node { flex_shrink: 0.0, ..default() }).with_child(bonus);
            });
        }
    });
}
