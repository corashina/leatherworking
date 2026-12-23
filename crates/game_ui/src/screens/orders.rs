//! What the customers ask for. Each order is one slip of paper.

use super::*;
use crate::action::UiAction;
use crate::theme::Weight;
use crate::widgets::{FocusKey, column, picture, row};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let node = Node {
        padding: UiRect::axes(px(48), px(32)),
        flex_direction: FlexDirection::Column,
        row_gap: px(theme.gap),
        ..full_screen()
    };
    p.spawn((node, BackgroundColor(theme.palette.sheet))).with_children(|p| {
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            ..wrapped_row(theme.gap)
        })
        .with_children(|p| {
            p.spawn(theme.text(TextStyle::Title, "Orders"));
            place_buttons(p, theme, &v.stages, Place::Orders);
        });
        let line = v.orders.thanks.clone().unwrap_or_else(|| {
            "Customers pay more than the shop. There is no time limit, and you can refuse.".into()
        });
        p.spawn(Node {
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            ..wrapped_row(theme.gap)
        })
        .with_children(|p| {
            p.spawn(theme.text(TextStyle::Body, line));
            let done = match v.orders.done {
                0 => String::new(),
                1 => "1 order complete. ".into(),
                done => format!("{done} orders complete. "),
            };
            let line = format!("{done}You have {} coins.", v.orders.coins);
            p.spawn(theme.soft_text(TextStyle::Body, line));
        });
        scroll_column(p, theme, "orders", 0.0, |p| {
            p.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Stretch,
                ..row(theme.gap)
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
    let width = if order.chosen { 3.0 } else { 1.0 };
    let color = if order.chosen { theme.palette.ink } else { theme.palette.line };
    p.spawn((
        Node {
            // Three slips fill the row.
            width: px(383),
            border: UiRect::all(px(width)),
            // The content stays in its place when the line is thick.
            padding: UiRect::axes(px(21.0 - width), px(17.0 - width)),
            border_radius: BorderRadius::all(px(theme.radius)),
            justify_content: JustifyContent::SpaceBetween,
            ..column(theme.gap)
        },
        BorderColor::all(color),
    ))
    .with_children(|p| {
        p.spawn(column(theme.gap * 0.5)).with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, order.item.clone()));
            p.spawn(theme.soft_text(TextStyle::Body, order.customer.clone()));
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
