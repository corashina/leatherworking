//! The tool book: a list on the left, one page on the right.

use super::*;
use crate::nav::OpenPage;
use crate::widgets::picture;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let page = &*v.open_page;
    let entries = if page.leathers { &v.book.leathers } else { &v.book.tools };
    panel(p, v, "Tool book", Panel::ToolBook, (1100.0, percent(94)), |p| {
        p.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
            for (name, leathers) in [("Tools", false), ("Leathers", true)] {
                let look =
                    if page.leathers == leathers { ButtonLook::Chosen } else { ButtonLook::Normal };
                button(p, theme, look, name).insert(Do::ShowPage(OpenPage { leathers, index: 0 }));
            }
        });
        p.spawn(Node {
            flex_grow: 1.0,
            min_height: px(0),
            column_gap: px(theme.gap * 2.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn(Node { width: px(300), flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
                let list = if page.leathers { "leather list" } else { "tool list" };
                scroll_column(p, theme, list, 6.0, |p| {
                    let mut group = "";
                    for (index, entry) in entries.iter().enumerate() {
                        if entry.group != group {
                            group = &entry.group;
                            p.spawn(theme.text(TextStyle::Name, group));
                        }
                        let look = if index == page.index {
                            ButtonLook::Chosen
                        } else {
                            ButtonLook::Normal
                        };
                        button(p, theme, look, &entry.name)
                            .insert(Do::ShowPage(OpenPage { index, ..page.clone() }));
                    }
                });
            });
            let key = format!("page {} {}", page.leathers, page.index);
            scroll_column(p, theme, &key, theme.gap, |p| {
                let Some(entry) = entries.get(page.index) else {
                    p.spawn(theme.soft_text(TextStyle::Body, "There is nothing here yet."));
                    return;
                };
                p.spawn(theme.text(TextStyle::Title, entry.name.clone()));
                if entry.picture.is_some() {
                    p.spawn(picture(theme, entry.picture.as_ref(), px(460), px(260)));
                }
                for (title, text) in &entry.texts {
                    p.spawn(Node { flex_shrink: 0.0, max_width: px(620), ..column(4.0) })
                        .with_children(|p| {
                            p.spawn(theme.text(TextStyle::Name, title));
                            p.spawn(theme.text(TextStyle::Body, text.clone()));
                        });
                }
            });
        });
    });
}
