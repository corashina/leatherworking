//! The menu above the bench. Rush mode has a shorter one.

use super::*;
use crate::UiAction;
use crate::nav::Question;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    if v.rush.on {
        return in_rush(p, v);
    }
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

/// The clock stands still while this is open.
fn in_rush(p: &mut ChildSpawnerCommands, v: &Views) {
    panel(p, v, "Pause", Panel::Menu, (430.0, auto()), |p| {
        p.spawn(v.theme.text(TextStyle::Body, "The clock stands still."));
        let mut entry = |look, name: &str, control: Do| {
            button(p, &v.theme, look, name).insert(control);
        };
        entry(ButtonLook::Main, "Go on", Do::Close(Panel::Menu));
        let (name, start) = if v.rush.is_daily {
            ("Start again", UiAction::StartDaily)
        } else {
            ("New round", UiAction::StartRush)
        };
        entry(ButtonLook::Normal, name, Do::Send(start));
        entry(ButtonLook::Normal, "Settings", Do::Open(Panel::Settings));
        entry(ButtonLook::Normal, "Leave the round", Do::Go(Place::Rush));
    });
}
