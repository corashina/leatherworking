//! A question before a step that the player cannot undo, and a message from the game.

use super::*;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let node = Node {
        width: px(540),
        max_width: percent(94),
        margin: UiRect::all(auto()),
        padding: UiRect::all(px(24)),
        ..column(0.0)
    };
    p.spawn(dark_panel(node)).with_children(|p| {
        let node = Node { padding: UiRect::axes(px(28), px(24)), ..column(theme.gap) };
        p.spawn(paper_sheet(node)).with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, v.question.title.clone()));
            p.spawn(theme.text(TextStyle::Body, v.question.text.clone()));
            p.spawn(Node { justify_content: JustifyContent::End, ..wrapped_row(12.0) })
                .with_children(|p| {
                    // The safe answer is first, so it gets the focus.
                    button(p, theme, ButtonLook::Normal, "Cancel")
                        .insert(Do::Close(Panel::Question));
                    button(p, theme, ButtonLook::Main, &v.question.yes).insert(Do::Yes);
                });
        });
    });
}

pub(super) fn build_notice(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let Some(text) = &v.notice.0 else { return };
    let node = Node {
        // Above the tools of the bench, also with large text.
        margin: UiRect { left: auto(), right: auto(), top: auto(), bottom: px(240) },
        max_width: px(680),
        padding: UiRect { left: px(26), right: px(18), top: px(14), bottom: px(14) },
        ..row(theme.gap * 1.5)
    };
    p.spawn((paper_sheet(node), GlobalZIndex(20))).with_children(|p| {
        p.spawn(Node { flex_shrink: 1.0, ..column(0.0) })
            .with_child(theme.text(TextStyle::Body, text.clone()));
        button(p, theme, ButtonLook::Normal, "Close")
            .insert((Do::CloseNotice, FocusKey("Close notice".into())));
    });
}
