//! The finished items.

use super::*;
use crate::action::UiAction;
use crate::widgets::{FocusKey, card, column, picture, row};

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
            flex_wrap: FlexWrap::Wrap,
            flex_shrink: 0.0,
            ..row(theme.gap)
        })
        .with_children(|p| {
            p.spawn(theme.text(TextStyle::Title, "Your shelf"));
            place_buttons(p, &v.theme, &v.stages, Place::Shelf);
        });
        if v.shelf.items.is_empty() {
            p.spawn(Node {
                margin: UiRect::all(auto()),
                align_items: AlignItems::Center,
                ..column(theme.gap)
            })
            .with_children(|p| {
                p.spawn(theme.text(TextStyle::Heading, "The shelf is empty"));
                p.spawn(theme.soft_text(TextStyle::Body, "Your finished items go here."));
                button(p, theme, ButtonLook::Main, "Make an item").insert(Do::Go(Place::Choose));
            });
            return;
        }
        scroll_column(p, theme, "shelf", 0.0, |p| {
            p.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Stretch,
                ..row(theme.gap)
            })
            .with_children(|p| {
                for item in &v.shelf.items {
                    let node = Node { width: px(280), padding: UiRect::all(px(14)), ..column(4.0) };
                    card(p, theme, &item.name, false, node, |p| {
                        p.spawn(picture(theme, item.picture.as_ref(), percent(100), px(180)));
                        p.spawn(theme.text(TextStyle::Name, item.name.clone()));
                        p.spawn(theme.soft_text(TextStyle::Body, item.leather.clone()));
                        let sold = if item.sold { " Sold." } else { "" };
                        let line = format!("Quality {}.{sold}", item.quality);
                        p.spawn(theme.text(TextStyle::Body, line));
                    })
                    // Two items can have the same name.
                    .insert((
                        Do::Send(UiAction::ShowItem(item.id.clone())),
                        FocusKey(format!("shelf {}", item.id)),
                    ));
                }
            });
        });
    });
}
