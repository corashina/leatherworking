//! The exercises on a scrap of leather, one for each technique.

use super::*;
use crate::action::UiAction;
use crate::skin::Skin;
use crate::widgets::{card, picture};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let line = "Each exercise is one technique on a scrap of leather. \
                Then the leather shows what is good and what to change.";
    page(
        p,
        v,
        Place::Exercises,
        "Exercises",
        |_| {},
        |p| {
            p.spawn(Node { flex_shrink: 0.0, ..default() })
                .with_child(theme.soft_light_text(TextStyle::Body, line));
            scroll_column(p, theme, "exercises", 0.0, |p| {
                p.spawn(Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Stretch,
                    ..wrapped_row(theme.gap)
                })
                .with_children(|p| {
                    for exercise in &v.exercises.0 {
                        let node = Node {
                            width: px(214),
                            padding: UiRect { bottom: px(16), ..UiRect::all(px(12)) },
                            ..column(6.0)
                        };
                        card(p, theme, &exercise.name, false, node, |p| {
                            p.spawn(picture(
                                theme,
                                exercise.picture.as_ref(),
                                percent(100),
                                px(100),
                            ));
                            p.spawn(theme.text(TextStyle::Heading, exercise.name.clone()));
                            p.spawn(theme.text(TextStyle::Small, exercise.goal.clone()));
                            if let Some(best) = exercise.best {
                                let mark = theme.palette.mark;
                                let line = format!("Your best: {best}");
                                p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, mark, line));
                                let node =
                                    Node { width: percent(100), height: px(16), ..default() };
                                p.spawn((node, Skin::row(best.into(), 100, 14, Ground::Paper)));
                            }
                        })
                        .insert((
                            Do::Send(UiAction::StartExercise(exercise.id.clone())),
                            FocusKey(format!("exercise {}", exercise.id)),
                        ));
                    }
                });
            });
        },
    );
}
