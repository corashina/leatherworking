//! The list of the items that the player sold. A button on the shelf opens it.

use super::*;
use crate::reveal::coins_text;
use crate::widgets::picture;

/// Opens the list. It shows only after the first sale.
pub fn sold_button(p: &mut ChildSpawnerCommands, theme: &Theme, shelf: &Shelf) {
    if !shelf.sold.is_empty() {
        let name = format!("Sold items ({})", shelf.sold.len());
        button(p, theme, ButtonLook::Normal, &name)
            .insert((Do::Open(Panel::Sold), FocusKey("Sold items".into())));
    }
}

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let sold = &v.shelf.sold;
    panel(p, v, "Sold items", Panel::Sold, (820.0, percent(86)), |p| {
        let coins: u32 = sold.iter().map(|item| item.price).sum();
        let items = if sold.len() == 1 { "item" } else { "items" };
        let line = format!("You sold {} {items} for {}.", sold.len(), coins_text(coins));
        p.spawn(Node { flex_shrink: 0.0, ..default() })
            .with_child(theme.text(TextStyle::Body, line));
        scroll_column(p, theme, "sold", 10.0, |p| {
            for item in sold {
                entry(p, theme, item);
            }
        });
    });
}

fn entry(p: &mut ChildSpawnerCommands, theme: &Theme, item: &SoldItem) {
    let node = Node {
        flex_shrink: 0.0,
        border: UiRect::bottom(px(1)),
        // The scroll bar needs a free space on the right.
        padding: UiRect { bottom: px(10), right: px(16), ..default() },
        ..row(18.0)
    };
    p.spawn((node, BorderColor::all(theme.palette.line))).with_children(|p| {
        p.spawn(picture(theme, item.picture.as_ref(), px(132), px(84)));
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..column(2.0) }).with_children(|p| {
            p.spawn(theme.text(TextStyle::Name, item.name.clone()));
            p.spawn(theme.soft_text(TextStyle::Body, item.leather.clone()));
            p.spawn(theme.text(TextStyle::Body, format!("Quality {}.", item.quality)));
        });
        let price = Node { align_items: AlignItems::End, flex_shrink: 0.0, ..column(2.0) };
        p.spawn(price).with_children(|p| {
            p.spawn(theme.text(TextStyle::Name, coins_text(item.price)));
            p.spawn(theme.soft_text(TextStyle::Body, format!("Sold to {}", item.buyer)));
        });
    });
}
