//! The menu above the bench.

use super::*;
use crate::UiAction;
use crate::nav::Question;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    panel(p, v, "Menu", Panel::Menu, (430.0, auto()), |p| {
        p.spawn(v.theme.text(TextStyle::Body, "Your work is saved after each action."));
        let mut entry = |name: &str, control: Do| {
            button(p, &v.theme, ButtonLook::Normal, name).insert(control);
        };
        entry("Settings", Do::Open(Panel::Settings));
        entry("Tool book", Do::Open(Panel::ToolBook));
        entry("Shelf", Do::Go(Place::Shelf));
        entry("Exercises", Do::Go(Place::Exercises));
        entry(
            "Start again",
            Do::Ask(Question {
                title: "Start again?".into(),
                text: "You make the same item from the beginning. You lose the work on this one, \
                       and the leather that you cut."
                    .into(),
                yes: "Start again".into(),
                action: UiAction::StartOver,
            }),
        );
        entry("Leave the bench", Do::Go(Place::Choose));
    });
}
