//! Text size, volumes, mouse control and the save file.

use bevy::ui_widgets::{SliderValue, ValueChange};

use super::*;
use crate::action::UiAction;
use crate::nav::{Question, SetTo};
use crate::settings::{LETTERS, TEXT_SIZES};
use crate::units::Units;
use crate::widgets::{list_choice, slider};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let now = &*v.settings;
    panel(p, v, "Settings", Panel::Settings, (680.0, auto()), |p| {
        scroll_column(p, theme, "settings", theme.gap * 1.25, |p| {
            let shown = if now.initials.is_empty() { "None" } else { &now.initials };
            let name = format!("Initials: {shown}");
            let about = "Select up to three letters. You stamp them into your items.";
            setting(p, v, &name, about, |p| {
                p.spawn(wrapped_row(4.0)).with_children(|p| {
                    for letter in LETTERS.chars() {
                        button(p, theme, ButtonLook::Normal, &letter.to_string())
                            .insert(Do::Set(SetTo::Letter(letter)));
                    }
                    button(p, theme, ButtonLook::Normal, "Clear")
                        .insert(Do::Set(SetTo::NoInitials));
                });
            });
            let sizes = TEXT_SIZES
                .map(|size| (format!("{size} %"), now.text_size == size, SetTo::TextSize(size)));
            choices(p, v, "Text size", "", &sizes);
            slider_for(p, v, "Tool sounds", "", now.sound, |s, value| s.sound = value);
            slider_for(p, v, "Music", "", now.music, |s, value| s.music = value);
            let units = Units::ALL
                .map(|units| (units.name().into(), now.units == units, SetTo::Units(units)));
            choices(p, v, "Sizes", "The units of the leather and of its pieces.", &units);
            let on_off = |now: bool, set: fn(bool) -> SetTo| {
                [("Off", false), ("On", true)].map(|(name, on)| (name.into(), now == on, set(on)))
            };
            let easy = on_off(now.easy_mouse, SetTo::EasyMouse);
            choices(
                p,
                v,
                "Easy mouse",
                "The tools stay nearer to the lines, the edges and the rings.",
                &easy,
            );
            if v.stages.levels {
                let auto = on_off(now.auto_tools, SetTo::AutoTools);
                let about = "The game gives you the correct tool in each step.";
                choices(p, v, "Automatic tools", about, &auto);
                let help = on_off(now.first_help, SetTo::FirstHelp);
                let about = "Signs show what to do at each new kind of step.";
                choices(p, v, "First-time help", about, &help);
            }
            if v.stages.quick {
                let quick = on_off(now.quick_steps, SetTo::QuickSteps);
                let about =
                    "Complete steps go on. Known lines and second coats come by themselves.";
                choices(p, v, "Fast steps", about, &quick);
            }
            let less = on_off(now.less_motion, SetTo::LessMotion);
            let about = "The camera goes to each view immediately. The picture does not shake.";
            choices(p, v, "Less movement", about, &less);
            let about = "How strong the picture shakes after a hit.";
            slider_for(p, v, "Shake", about, now.shake, |s, value| s.shake = value);
            let fewer = on_off(now.fewer_flashes, SetTo::FewerFlashes);
            choices(p, v, "Fewer flashes", "Hits and rewards make no bright light.", &fewer);
            let simple = on_off(now.simple_room, SetTo::SimpleRoom);
            let about = "The game is faster, but nothing in the room moves.";
            choices(p, v, "Simple room", about, &simple);
            let glow = on_off(now.glow, SetTo::Glow);
            let about = "Lamps, metal and the sun shine. Without it, the game is a little faster.";
            choices(p, v, "Glow", about, &glow);
            setting(p, v, "Save file", "Keep a copy, or continue from a copy.", |p| {
                p.spawn(row(8.0)).with_children(|p| {
                    let normal = ButtonLook::Normal;
                    button(p, theme, normal, "Export").insert(Do::Send(UiAction::ExportSave));
                    button(p, theme, normal, "Import").insert(Do::Ask(Question {
                        title: "Replace your game?".into(),
                        text: "The file replaces your current game. Export it first to keep it."
                            .into(),
                        yes: "Select a file".into(),
                        action: UiAction::ImportSave,
                    }));
                    button(p, theme, normal, "New game").insert(Do::Ask(Question {
                        title: "Start a new game?".into(),
                        text: "You lose your current game, also the items of free mode. Export it first to keep it.".into(),
                        yes: "Start a new game".into(),
                        action: UiAction::NewGame,
                    }));
                });
            });
        });
    });
}

fn setting(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    name: &str,
    about: &str,
    control: impl FnOnce(&mut ChildSpawnerCommands),
) {
    p.spawn(Node { flex_shrink: 0.0, ..column(6.0) }).with_children(|p| {
        p.spawn(v.theme.text(TextStyle::Name, name));
        if !about.is_empty() {
            p.spawn(v.theme.soft_text(TextStyle::Body, about));
        }
        control(p);
    });
}

fn choices(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    name: &str,
    about: &str,
    values: &[(String, bool, SetTo)],
) {
    setting(p, v, name, about, |p| {
        p.spawn(wrapped_row(8.0)).with_children(|p| {
            for (label, current, new) in values {
                list_choice(p, &v.theme, name, label, *current).insert(Do::Set(*new));
            }
        });
    });
}

/// A slider from 0 % to 100 %.
fn slider_for(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    name: &'static str,
    about: &str,
    value: f32,
    set: fn(&mut Settings, f32),
) {
    setting(p, v, name, about, |p| {
        slider(p, &v.theme, name, value * 100.0, (0.0, 100.0), 5.0).observe(
            move |change: On<ValueChange<f32>>,
                  mut commands: Commands,
                  mut settings: ResMut<Settings>,
                  mut actions: MessageWriter<UiAction>| {
                commands.entity(change.source).insert(SliderValue(change.value));
                let mut new = settings.clone();
                set(&mut new, change.value / 100.0);
                if new != *settings {
                    // The panel must not be built again while the player moves the slider.
                    *settings.bypass_change_detection() = new.clone();
                    actions.write(UiAction::ChangeSettings(new));
                }
            },
        );
    });
}
