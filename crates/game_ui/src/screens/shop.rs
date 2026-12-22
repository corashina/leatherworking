//! The shop: tools, leathers and the sale of finished items.

use super::*;
use crate::action::UiAction;
use crate::nav::{ShopPage, ShopTab};
use crate::widgets::{FocusKey, bar, column, list_choice, picture, row};

/// The width of one column with prices.
const PRICE_WIDTH: f32 = 134.0;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    p.spawn((full_screen(), BackgroundColor(theme.palette.sheet))).with_children(|p| {
        p.spawn(Node {
            flex_grow: 1.0,
            min_width: px(0),
            padding: UiRect { left: px(48), right: px(36), top: px(32), bottom: px(32) },
            ..column(theme.gap)
        })
        .with_children(|p| {
            p.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..wrapped_row(theme.gap)
            })
            .with_children(|p| {
                p.spawn(theme.text(TextStyle::Title, "Shop"));
                place_buttons(p, theme, &v.stages, Place::Shop);
            });
            p.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                for (name, tab) in [
                    ("Tools", ShopTab::Tools),
                    ("Leathers", ShopTab::Leathers),
                    ("Sell", ShopTab::Sell),
                ] {
                    list_choice(p, theme, "tab", name, v.shop_page.tab == tab)
                        .insert(Do::ShowGoods(ShopPage { tab, index: 0 }));
                }
            });
            p.spawn(Node {
                flex_grow: 1.0,
                min_height: px(0),
                column_gap: px(theme.gap * 2.0),
                ..default()
            })
            .with_children(|p| match v.shop_page.tab {
                ShopTab::Tools => goods(p, v, &v.shop.tools),
                ShopTab::Leathers => goods(p, v, &v.shop.leathers),
                ShopTab::Sell => sell(p, v),
            });
        });
        p.spawn((
            Node {
                width: px(300),
                height: percent(100),
                flex_shrink: 0.0,
                border: UiRect::left(px(theme.stroke)),
                padding: UiRect::axes(px(28), px(28)),
                ..column(0.0)
            },
            BorderColor::all(theme.palette.ink),
        ))
        .with_children(|p| side(p, v));
    });
}

/// The coins, the next tier and the free scrap.
fn side(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let shop = &v.shop;
    scroll_column(p, theme, "shop side", theme.gap * 1.5, |p| {
        p.spawn(Node { flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
            p.spawn(theme.soft_text(TextStyle::Body, "Coins"));
            p.spawn(theme.text(TextStyle::Title, shop.coins.to_string()));
        });
        if let Some(next) = &shop.next {
            p.spawn(Node { flex_shrink: 0.0, ..column(6.0) }).with_children(|p| {
                p.spawn(theme.text(TextStyle::Name, "Next items"));
                p.spawn(theme.text(TextStyle::Body, next.text.clone()));
                bar(p, theme, (100 * next.done.min(next.needed) / next.needed.max(1)) as u8, false);
                let line = format!("{} of {}", next.done, next.needed);
                p.spawn(theme.soft_text(TextStyle::Small, line));
            });
        }
        if let Some(scrap) = &shop.scrap {
            p.spawn(Node { flex_shrink: 0.0, ..column(6.0) }).with_children(|p| {
                p.spawn(theme.text(TextStyle::Name, "Free scrap"));
                p.spawn(theme.text(TextStyle::Body, scrap.clone()));
                button(p, theme, ButtonLook::Normal, "Get new scrap")
                    .insert(Do::Send(UiAction::NewScrap));
            });
        }
    });
}

/// A list on the left. `entries` gives the group, the name and the focus key.
fn list(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    key: &str,
    selected: usize,
    entries: impl Iterator<Item = (String, String, String)>,
) {
    let theme = &v.theme;
    p.spawn(Node { width: px(250), flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
        scroll_column(p, theme, key, 6.0, |p| {
            let mut last = String::new();
            for (index, (group, name, focus)) in entries.enumerate() {
                if group != last {
                    p.spawn(theme.text(TextStyle::Name, group.clone()));
                    last = group;
                }
                list_choice(p, theme, key, &name, index == selected)
                    .insert((Do::ShowGoods(ShopPage { index, ..*v.shop_page }), FocusKey(focus)));
            }
        });
    });
}

fn goods(p: &mut ChildSpawnerCommands, v: &Views, all: &[Goods]) {
    let theme = &v.theme;
    // The list can become shorter after an action.
    let index = v.shop_page.index.min(all.len().saturating_sub(1));
    let key = format!("{:?} list", v.shop_page.tab);
    let entries = all.iter().map(|g| {
        let name = if g.locked.is_some() { format!("{}, locked", g.name) } else { g.name.clone() };
        (g.group.clone(), name, format!("goods {}", g.id))
    });
    list(p, v, &key, index, entries);
    let page = all.get(index).map(|g| g.id.as_str()).unwrap_or_default();
    scroll_column(p, theme, &format!("goods page {page}"), theme.gap, |p| {
        let Some(goods) = all.get(index) else {
            p.spawn(theme.soft_text(TextStyle::Body, "There is nothing here yet."));
            return;
        };
        p.spawn(theme.text(TextStyle::Heading, goods.name.clone()));
        if goods.picture.is_some() {
            p.spawn(picture(theme, goods.picture.as_ref(), px(300), px(150)));
        }
        p.spawn(theme.text(TextStyle::Body, goods.text.clone()));
        if let Some(reason) = &goods.locked {
            p.spawn(theme.text(TextStyle::Name, format!("Locked. {reason}")));
        }
        if let Some(stock) = &goods.stock {
            p.spawn(theme.text(TextStyle::Name, stock.clone()));
        }
        prices(p, v, goods);
    });
}

/// One row for each size, one column for each level or grade.
fn prices(p: &mut ChildSpawnerCommands, v: &Views, goods: &Goods) {
    let theme = &v.theme;
    let has_names = goods.rows.iter().any(|r| !r.name.is_empty());
    let line = || Node { flex_shrink: 0.0, ..row(8.0) };
    let cell = |width| Node { width: px(width), flex_shrink: 0.0, ..column(0.0) };
    p.spawn(Node { flex_shrink: 0.0, ..column(8.0) }).with_children(|p| {
        p.spawn(line()).with_children(|p| {
            if has_names {
                p.spawn(cell(PRICE_WIDTH));
            }
            for name in &goods.columns {
                p.spawn(cell(PRICE_WIDTH)).with_child(theme.text(TextStyle::Name, name.clone()));
            }
        });
        for size in &goods.rows {
            p.spawn(line()).with_children(|p| {
                if has_names {
                    p.spawn(cell(PRICE_WIDTH))
                        .with_child(theme.text(TextStyle::Body, size.name.clone()));
                }
                for offer in &size.offers {
                    p.spawn(cell(PRICE_WIDTH)).with_children(|p| {
                        let label = if offer.owned {
                            "You have it".to_string()
                        } else {
                            format!("{} coins", offer.price)
                        };
                        let mut entity = button(p, theme, ButtonLook::Normal, &label);
                        entity.insert((
                            Do::Send(UiAction::Buy(offer.id.clone())),
                            FocusKey(format!("buy {}", offer.id)),
                        ));
                        if offer.owned || goods.locked.is_some() || offer.price > v.shop.coins {
                            entity.insert(bevy::ui::InteractionDisabled);
                        }
                    });
                }
            });
        }
    });
    let offers = goods.rows.iter().flat_map(|r| &r.offers).filter(|o| !o.owned);
    let cheapest = offers.map(|o| o.price).min();
    if let Some(more) = cheapest.and_then(|price| price.checked_sub(v.shop.coins))
        && more > 0
    {
        p.spawn(theme.text(TextStyle::Body, format!("You need {more} more coins.")));
    }
}

fn sell(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let items: Vec<(&ShelfItem, u32)> =
        v.shelf.items.iter().filter_map(|i| i.offer.map(|price| (i, price))).collect();
    let index = v.shop_page.index.min(items.len().saturating_sub(1));
    let Some((item, price)) = items.get(index).copied() else {
        p.spawn(column(theme.gap)).with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, "You have nothing to sell"));
            p.spawn(theme.text(TextStyle::Body, "Make an item and put it on the shelf."));
            button(p, theme, ButtonLook::Main, "Make an item").insert(Do::Go(Place::Choose));
        });
        return;
    };
    let entries = items.iter().map(|(i, price)| {
        (String::new(), format!("{}, {price}", i.name), format!("sell {}", i.id))
    });
    list(p, v, "sell list", index, entries);
    scroll_column(p, theme, &format!("sell page {}", item.id), theme.gap, |p| {
        p.spawn(theme.text(TextStyle::Heading, item.name.clone()));
        if item.picture.is_some() {
            p.spawn(picture(theme, item.picture.as_ref(), px(380), px(240)));
        }
        let line = format!("{}. Quality {}.", item.leather, item.quality);
        p.spawn(theme.text(TextStyle::Body, line));
        p.spawn(theme.soft_text(TextStyle::Body, "The item leaves the shelf. Its photo stays."));
        p.spawn(row(8.0)).with_children(|p| {
            button(p, theme, ButtonLook::Main, &format!("Sell for {price} coins"))
                .insert((Do::Send(UiAction::SellItem(item.id.clone())), FocusKey("Sell".into())));
        });
    });
}
