//! What the customers ask for. Each order is one slip of paper, and its bonus goal is a red strap.

use super::*;
use crate::action::UiAction;
use crate::reveal::{Act, Show};
use crate::view::{BonusView, Person};
use crate::widgets::{coins, face, picture, rivet};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let beside = |p: &mut ChildSpawnerCommands| {
        p.spawn(row(theme.gap)).with_children(|p| coins(p, theme, &v.purse));
    };
    page(p, v, Place::Orders, "Orders", beside, |p| {
        people(p, theme, &v.orders.people);
        if let Some(thanks) = &v.orders.thanks {
            p.spawn(Node { flex_shrink: 0.0, ..default() })
                .with_child(theme.light_text(TextStyle::Name, thanks.clone()));
        }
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

/// All customers. The happy ones have colour, so the player sees who is next.
fn people(p: &mut ChildSpawnerCommands, theme: &Theme, people: &[Person]) {
    if people.is_empty() {
        return;
    }
    p.spawn(Node { flex_shrink: 0.0, ..wrapped_row(8.0) }).with_children(|p| {
        for person in people {
            let mut face = p.spawn(face(person.face.as_ref(), person.happy, 44.0));
            if !person.happy {
                let dark = Color::srgb(0.24, 0.19, 0.16);
                face.entry::<ImageNode>().and_modify(move |mut image| image.color = dark);
                face.insert(BorderColor::all(theme.palette.soft_cream.with_alpha(0.3)));
            }
        }
        let happy = people.iter().filter(|person| person.happy).count();
        let text = format!("{happy} of {} happy", people.len());
        p.spawn(Node { margin: UiRect::left(px(8)), ..column(0.0) }).with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Name, text));
            p.spawn(theme.light_text(TextStyle::Small, "The bonus makes them happy."));
        });
    });
}

fn slip(p: &mut ChildSpawnerCommands, theme: &Theme, order: &OrderView) {
    p.spawn((
        Node {
            // Three slips fill the row.
            width: px(374),
            padding: UiRect { left: px(24), right: px(24), top: px(24), bottom: px(18) },
            border_radius: BorderRadius::all(px(theme.radius)),
            ..column(theme.gap)
        },
        Skin::PAPER.select(order.chosen),
        shadow(6.0),
    ))
    .with_children(|p| {
        p.spawn(rivet(percent(48), auto(), px(9), auto()));
        p.spawn(column(theme.gap * 0.5)).with_children(|p| {
            p.spawn(row(14.0)).with_children(|p| {
                p.spawn(face(order.face.as_ref(), false, 74.0));
                p.spawn(Node { flex_shrink: 1.0, ..column(0.0) }).with_children(|p| {
                    p.spawn(theme.text(TextStyle::Heading, order.item.clone()));
                    p.spawn(theme.soft_text(TextStyle::Name, order.customer.clone()));
                });
            });
            // Beside the text, so the buttons are visible in a small window too.
            let node = Node { justify_content: JustifyContent::SpaceBetween, ..row(12.0) };
            p.spawn(node).with_children(|p| {
                p.spawn(Node { flex_shrink: 1.0, ..default() })
                    .with_child(theme.text(TextStyle::Body, format!("\"{}\"", order.reason)));
                if order.picture.is_some() {
                    p.spawn(picture(theme, order.picture.as_ref(), px(104), px(78)));
                }
            });
            let goal = order.offer.as_ref().map_or(&order.goal, |offer| &offer.goal);
            if let Some(goal) = goal {
                self::goal(p, theme, goal);
            }
            let wishes = order.offer.as_ref().map_or(&order.wishes, |offer| &offer.wishes);
            wish_list(p, theme, wishes, &[]);
            // With an item, the button tells the price.
            if order.offer.is_none() {
                p.spawn(theme.text(TextStyle::Name, order.price.clone()));
            }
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

/// The bonus goal: a strap of red leather. With an item, it says if the item meets the goal.
pub(super) fn goal<'a>(
    p: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    goal: &BonusView,
) -> EntityCommands<'a> {
    let node = Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        padding: UiRect::axes(px(16), px(10)),
        border_radius: BorderRadius::all(px(10)),
        column_gap: px(12),
        flex_shrink: 0.0,
        ..default()
    };
    let hide = if goal.met == Some(false) { Hide::Dark } else { Hide::Red };
    let mut strap = p.spawn((node, Skin::sewn(hide, 4), shadow(3.0)));
    strap.with_children(|p| {
        p.spawn(Node { flex_shrink: 1.0, ..column(0.0) }).with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Name, goal.name.clone()));
            p.spawn(theme.light_text(TextStyle::Small, goal.text.clone()));
        });
        p.spawn(Node { flex_shrink: 0.0, ..default() }).with_child(match goal.met {
            Some(false) => theme.soft_light_text(TextStyle::Small, "Next time"),
            _ => {
                let bonus = format!("+{}%", goal.bonus);
                let gold = theme.palette.gold;
                theme.light_text_in(TextStyle::Heading, Weight::Bold, gold, bonus)
            }
        });
    });
    strap
}

/// One line for each wish. With an item, it says which wishes the item meets.
/// `times`: when each line comes on the result. Empty: all lines are there.
pub(super) fn wish_list(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    wishes: &[WishView],
    times: &[f32],
) {
    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
        for (i, wish) in wishes.iter().enumerate() {
            let show = times.get(i).map(|at| Show::new(Act::Appear, *at));
            let mut line = p.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(px(1)),
                padding: UiRect::bottom(px(3)),
                column_gap: px(12),
                ..default()
            });
            line.insert(BorderColor::all(theme.palette.line));
            if let Some(show) = show {
                line.insert(show);
            }
            line.with_children(|p| {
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
