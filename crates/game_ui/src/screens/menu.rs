//! The menu above the bench.

use super::*;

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
        entry("Leave the bench", Do::Go(Place::Choose));
    });
}
