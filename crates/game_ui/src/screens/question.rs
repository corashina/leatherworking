//! A question before a step that the player cannot undo, and a message from the game.

use super::*;
use crate::widgets::{FocusKey, column, row};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    p.spawn(sheet(theme, 520.0, auto())).with_children(|p| {
        p.spawn(theme.text(TextStyle::Heading, v.question.title.clone()));
        p.spawn(theme.text(TextStyle::Body, v.question.text.clone()));
        p.spawn(Node { justify_content: JustifyContent::End, ..wrapped_row(theme.gap * 0.5) })
            .with_children(|p| {
                // The safe answer is first, so it gets the focus.
                button(p, theme, ButtonLook::Normal, "Cancel").insert(Do::Close(Panel::Question));
                button(p, theme, ButtonLook::Main, &v.question.yes).insert(Do::Yes);
            });
    });
}

pub(super) fn build_notice(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let Some(text) = &v.notice.0 else { return };
    p.spawn((
        Node {
            // Above the bar of the bench, also with large text.
            margin: UiRect { left: auto(), right: auto(), top: auto(), bottom: px(150) },
            max_width: px(640),
            padding: UiRect::axes(px(22), px(14)),
            border: UiRect::all(px(theme.stroke)),
            ..row(theme.gap * 1.5)
        },
        BackgroundColor(theme.palette.sheet),
        BorderColor::all(theme.palette.ink),
    ))
    .with_children(|p| {
        p.spawn(Node { flex_shrink: 1.0, ..column(0.0) })
            .with_child(theme.text(TextStyle::Body, text.clone()));
        button(p, theme, ButtonLook::Normal, "Close")
            .insert((Do::CloseNotice, FocusKey("Close notice".into())));
    });
}
