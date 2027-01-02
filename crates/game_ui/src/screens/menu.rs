//! The menu: on the first screen, above the bench, and the short one of rush mode.

use super::*;
use crate::UiAction;
use crate::nav::Question;

const WIDTH: f32 = 430.0;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    match v.screens.place() {
        _ if v.rush.on => in_rush(p, v),
        Place::Bench => on_bench(p, v),
        _ => at_home(p, v),
    }
}

/// The places that the player needs less often than the work.
fn at_home(p: &mut ChildSpawnerCommands, v: &Views) {
    let (has_goals, has_collection) = (v.goals.count().1 > 0, v.collection.count().1 > 0);
    panel(p, v, "Menu", Panel::Menu, (WIDTH, auto()), |p| {
        let mut entry = |exists: bool, name: &str, control: Do| {
            if exists {
                button(p, &v.theme, ButtonLook::Normal, name).insert(control);
            }
        };
        entry(true, "Exercises", Do::Go(Place::Exercises));
        entry(true, "Tool book", Do::Open(Panel::ToolBook));
        entry(has_goals, "Goals", Do::Open(Panel::Goals));
        entry(has_collection, "Collection", Do::Open(Panel::Collection));
        entry(v.stages.character, "Character", Do::Go(Place::Character));
        let (name, free) =
            if v.stages.free { ("Back to my game", false) } else { ("Free mode", true) };
        entry(v.stages.levels, name, Do::Send(UiAction::SetFreeMode(free)));
        entry(true, "Settings", Do::Open(Panel::Settings));
    });
}

fn on_bench(p: &mut ChildSpawnerCommands, v: &Views) {
    panel(p, v, "Menu", Panel::Menu, (WIDTH, auto()), |p| {
        let mut entry = |name: &str, control: Do| {
            button(p, &v.theme, ButtonLook::Normal, name).insert(control);
        };
        if v.step.can_go_back {
            entry("Go back one step", Do::Send(UiAction::StepBack));
        }
        entry("Help", Do::OpenOnly(Panel::Help));
        entry("Settings", Do::Open(Panel::Settings));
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
    panel(p, v, "Pause", Panel::Menu, (WIDTH, auto()), |p| {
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
