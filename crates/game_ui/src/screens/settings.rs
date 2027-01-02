//! The settings: first the few that a new player needs, then the others, and the letters.

use bevy::ui_widgets::{SliderValue, ValueChange};

use super::*;
use crate::action::UiAction;
use crate::nav::{Question, SetTo};
use crate::settings::{LETTERS, TEXT_SIZES};
use crate::units::Units;
use crate::widgets::{list_choice, slider};

const WIDTH: f32 = 680.0;
/// The width of the name of a setting, and of its slider.
const TEXT: f32 = 270.0;
const SLIDER: f32 = 280.0;

/// The settings that a new player needs. `build_more` has the others.
pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let now = &*v.settings;
    panel(p, v, "Settings", Panel::Settings, (WIDTH, auto()), |p| {
        scroll_column(p, theme, "settings", theme.gap * 1.25, |p| {
            if v.stages.levels {
                let auto = on_off(now.auto_tools, SetTo::AutoTools);
                choices(p, v, "Automatic tools", "You always have the correct tool.", &auto);
            }
            slider_for(p, v, "Tool sounds", "", now.sound, |s, value| s.sound = value);
            slider_for(p, v, "Music", "", now.music, |s, value| s.music = value);
            let sizes = TEXT_SIZES
                .map(|size| (format!("{size} %"), now.text_size == size, SetTo::TextSize(size)));
            choices(p, v, "Text size", "", &sizes);
            button(p, theme, ButtonLook::Normal, "More settings")
                .insert(Do::Open(Panel::MoreSettings));
        });
    });
}

fn on_off(now: bool, set: fn(bool) -> SetTo) -> [(String, bool, SetTo); 2] {
    [("Off", false), ("On", true)].map(|(name, on)| (name.into(), now == on, set(on)))
}

pub(super) fn build_more(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let now = &*v.settings;
    panel(p, v, "More settings", Panel::MoreSettings, (WIDTH, auto()), |p| {
        scroll_column(p, theme, "more settings", theme.gap * 1.25, |p| {
            let letters = if now.initials.is_empty() { "None" } else { &now.initials };
            setting(p, v, &format!("Your letters: {letters}"), "You stamp them into items.", |p| {
                button(p, theme, ButtonLook::Normal, "Change").insert(Do::Open(Panel::Letters));
            });
            if v.stages.levels {
                let help = on_off(now.first_help, SetTo::FirstHelp);
                let about = "Signs show each new kind of step.";
                choices(p, v, "First-time help", about, &help);
            }
            if v.stages.quick {
                let quick = on_off(now.quick_steps, SetTo::QuickSteps);
                choices(p, v, "Fast steps", "Work that you know goes on by itself.", &quick);
            }
            let easy = on_off(now.easy_mouse, SetTo::EasyMouse);
            choices(p, v, "Easy mouse", "The tools stay nearer to the lines.", &easy);
            let less = on_off(now.less_motion, SetTo::LessMotion);
            let about = "No slow camera, and no shake.";
            choices(p, v, "Less movement", about, &less);
            let about = "How strong the picture shakes after a hit.";
            slider_for(p, v, "Shake", about, now.shake, |s, value| s.shake = value);
            let fewer = on_off(now.fewer_flashes, SetTo::FewerFlashes);
            choices(p, v, "Fewer flashes", "No bright light after hits.", &fewer);
            let glow = on_off(now.glow, SetTo::Glow);
            choices(p, v, "Glow", "Off makes the game a little faster.", &glow);
            let simple = on_off(now.simple_room, SetTo::SimpleRoom);
            choices(p, v, "Simple room", "On makes the game faster.", &simple);
            let units = Units::ALL
                .map(|units| (units.name().into(), now.units == units, SetTo::Units(units)));
            choices(p, v, "Sizes", "", &units);
            setting(p, v, "Save file", "", |p| {
                p.spawn(wrapped_row(8.0)).with_children(|p| {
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
                        text: "You lose your current game, also the items of free mode. \
                               Export it first to keep it."
                            .into(),
                        yes: "Start a new game".into(),
                        action: UiAction::NewGame,
                    }));
                });
            });
        });
    });
}

/// The letters that the player stamps into an item.
pub(super) fn build_letters(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let now = &v.settings.initials;
    panel(p, v, "Your letters", Panel::Letters, (WIDTH, auto()), |p| {
        scroll_column(p, theme, "letters", theme.gap, |p| {
            let shown = if now.is_empty() { "Select up to three" } else { now };
            p.spawn(theme.text(TextStyle::Title, shown));
            p.spawn(wrapped_row(4.0)).with_children(|p| {
                for letter in LETTERS.chars() {
                    button(p, theme, ButtonLook::Normal, &letter.to_string())
                        .insert(Do::Set(SetTo::Letter(letter)));
                }
                button(p, theme, ButtonLook::Normal, "Clear").insert(Do::Set(SetTo::NoInitials));
            });
        });
    });
}

/// The name at the left and the control at the right. Large text puts the control below.
fn setting(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    name: &str,
    about: &str,
    control: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let line = Node {
        justify_content: JustifyContent::SpaceBetween,
        flex_shrink: 0.0,
        ..wrapped_row(12.0)
    };
    p.spawn(line).with_children(|p| {
        p.spawn(Node { max_width: px(TEXT * v.grow()), ..column(0.0) }).with_children(|p| {
            p.spawn(v.theme.text(TextStyle::Name, name));
            if !about.is_empty() {
                p.spawn(v.theme.soft_text(TextStyle::Small, about));
            }
        });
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
        let mut entity = slider(p, &v.theme, name, value * 100.0, (0.0, 100.0), 5.0);
        entity.entry::<Node>().and_modify(|mut node| node.width = px(SLIDER));
        entity.observe(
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
