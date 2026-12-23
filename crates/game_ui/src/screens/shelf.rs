//! The finished items.

use super::*;
use crate::action::UiAction;
use crate::widgets::{card, picture};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    page(
        p,
        v,
        Place::Shelf,
        "Your shelf",
        |_| {},
        |p| {
            if v.shelf.items.is_empty() {
                p.spawn(Node {
                    margin: UiRect::all(auto()),
                    align_items: AlignItems::Center,
                    ..column(theme.gap)
                })
                .with_children(|p| {
                    p.spawn(theme.light_text(TextStyle::Heading, "The shelf is empty"));
                    p.spawn(theme.light_text(TextStyle::Body, "Your finished items go here."));
                    button(p, theme, ButtonLook::Main, "Make an item")
                        .insert(Do::Go(Place::Choose));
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
                        let node =
                            Node { width: px(270), padding: UiRect::all(px(14)), ..column(4.0) };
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
        },
    );
}
