//! The finished item, its quality and one thing to practise.

use super::*;
use crate::action::UiAction;
use crate::widgets::{bar, column, picture, row};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let (good, practise) = result.feedback();
    // Without a picture, the left side is open and shows the 3D item.
    let mut left = p.spawn(Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        bottom: px(0),
        right: px(SIDE),
        padding: UiRect::axes(px(48), px(32)),
        justify_content: JustifyContent::SpaceBetween,
        ..column(theme.gap)
    });
    if result.picture.is_some() {
        left.insert(BackgroundColor(theme.palette.sheet));
    } else {
        left.insert(Pickable::IGNORE);
    }
    left.with_children(|p| {
        p.spawn((
            Node {
                align_self: AlignSelf::Start,
                padding: UiRect::axes(px(12), px(6)),
                ..default()
            },
            BackgroundColor(theme.palette.sheet),
        ))
        .with_child(theme.text(TextStyle::Title, format!("Your {}", result.item.to_lowercase())));
        if result.picture.is_some() {
            let mut picture =
                p.spawn(picture(theme, result.picture.as_ref(), percent(100), px(440)));
            // With large text, the picture gives its space to the text.
            picture.entry::<Node>().and_modify(|mut node| {
                node.flex_shrink = 1.0;
                node.min_height = px(120);
            });
        }
        p.spawn(Node { align_items: AlignItems::Stretch, ..row(theme.gap) }).with_children(|p| {
            for (title, text) in [
                ("You did this well", good.map(|part| &part.good)),
                ("Practise this", practise.map(|part| &part.practise)),
            ] {
                let Some(text) = text else { continue };
                p.spawn((
                    Node { width: px(350), padding: UiRect::all(px(14)), ..column(4.0) },
                    BackgroundColor(theme.palette.sheet),
                ))
                .with_children(|p| {
                    p.spawn(theme.text(TextStyle::Name, title));
                    p.spawn(theme.text(TextStyle::Body, text.clone()));
                });
            }
        });
    });
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(0),
            top: px(0),
            bottom: px(0),
            width: px(SIDE),
            border: UiRect::left(px(theme.stroke)),
            padding: UiRect::axes(px(34), px(28)),
            ..column(theme.gap)
        },
        BorderColor::all(theme.palette.ink),
        BackgroundColor(theme.palette.sheet),
    ))
    .with_children(|p| {
        scroll_column(p, theme, "result", theme.gap * 1.25, |p| {
            p.spawn(Node { flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
                p.spawn(theme.soft_text(TextStyle::Body, "Quality"));
                p.spawn(theme.text(TextStyle::Figure, result.quality.to_string()));
                if let Some(price) = result.price {
                    if result.order.is_some() {
                        let line = format!("The shop pays {price} coins");
                        p.spawn(theme.text(TextStyle::Body, line));
                    } else {
                        p.spawn(theme.text(TextStyle::Heading, format!("{price} coins")));
                    }
                }
            });
            if let Some(order) = &result.order {
                p.spawn(Node { flex_shrink: 0.0, ..column(6.0) }).with_children(|p| {
                    let line = format!("{} pays {} coins", order.customer, order.price);
                    p.spawn(theme.text(TextStyle::Heading, line));
                    super::orders::wish_list(p, theme, &order.wishes);
                });
            }
            for part in &result.parts {
                p.spawn(Node { flex_shrink: 0.0, ..column(5.0) }).with_children(|p| {
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() })
                        .with_children(|p| {
                            p.spawn(theme.text(TextStyle::Body, part.name.clone()));
                            p.spawn(theme.text(TextStyle::Name, part.value.to_string()));
                        });
                    bar(p, theme, part.value, practise == Some(part));
                });
            }
        });
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..row(10.0) }).with_children(
            |p| {
                let mut entry = |look, name: &str, action| {
                    button(p, theme, look, name).insert(Do::Send(action));
                };
                if result.practice {
                    entry(ButtonLook::Main, "Again", UiAction::MakeAgain);
                    button(p, theme, ButtonLook::Normal, "Leave").insert(Do::Go(Place::Choose));
                    return;
                }
                let shelf_look = if let Some(order) = &result.order {
                    entry(ButtonLook::Main, &format!("Give to {}", order.customer), order.action());
                    ButtonLook::Normal
                } else {
                    ButtonLook::Main
                };
                entry(shelf_look, "Put on shelf", UiAction::PutOnShelf);
                if result.price.is_some() && v.stages.shop {
                    entry(ButtonLook::Normal, "Sell", UiAction::Sell);
                }
                entry(ButtonLook::Normal, "Photo", UiAction::SavePhoto);
                entry(ButtonLook::Normal, "Again", UiAction::MakeAgain);
            },
        );
    });
}

/// The width of the side with the numbers. The 3D item is in the middle of the space at its left.
pub const SIDE: f32 = 452.0;
