//! The exercises on a scrap of leather, one for each technique.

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
            p.spawn(theme.text(TextStyle::Title, "Choose an exercise"));
            place_buttons(p, theme, &v.stages, Place::Exercises);
        });
        let line = "Each exercise is one technique on a scrap of leather. \
                    Then the leather shows what is good and what to change.";
        p.spawn(Node { flex_shrink: 0.0, ..default() })
            .with_child(theme.soft_text(TextStyle::Body, line));
        scroll_column(p, theme, "exercises", 0.0, |p| {
            p.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Stretch,
                ..row(theme.gap)
            })
            .with_children(|p| {
                for exercise in &v.exercises.0 {
                    let node = Node { width: px(222), padding: UiRect::all(px(14)), ..column(6.0) };
                    card(p, theme, &exercise.name, false, node, |p| {
                        p.spawn(picture(theme, exercise.picture.as_ref(), percent(100), px(104)));
                        p.spawn(theme.text(TextStyle::Name, exercise.name.clone()));
                        p.spawn(theme.soft_text(TextStyle::Body, exercise.goal.clone()));
                        if let Some(best) = exercise.best {
                            p.spawn(theme.text(TextStyle::Body, format!("Your best: {best}")));
                        }
                    })
                    .insert((
                        Do::Send(UiAction::StartExercise(exercise.id.clone())),
                        FocusKey(format!("exercise {}", exercise.id)),
                    ));
                }
            });
        });
    });
}
