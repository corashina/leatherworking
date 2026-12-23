//! The panel of the photo mode.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, SliderValue, ValueChange};
use game_ui::screens::{EDGE, SIDE};
use game_ui::scroll::scroll_column;
use game_ui::widgets::{ButtonLook, button, column, dark_panel, paper_sheet, row, slider};
use game_ui::{Do, Place, ScreenRoot, TextStyle, Theme};

use crate::photo::{PhotoLook, SaveNow};

/// One slider. Its numbers are from 0 to 100, except for the direction of the light.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Focus,
    Blur,
    Window,
    Turn,
    Lamp,
}

impl Control {
    const ALL: [Self; 5] = [Self::Focus, Self::Blur, Self::Window, Self::Turn, Self::Lamp];

    fn name(self) -> &'static str {
        match self {
            Self::Focus => "Focus",
            Self::Blur => "Blur",
            Self::Window => "Window light",
            Self::Turn => "Direction of the window light",
            Self::Lamp => "Lamp",
        }
    }

    /// The words at the two ends of the slider.
    fn ends(self) -> (&'static str, &'static str) {
        match self {
            Self::Focus => ("Near", "Far"),
            Self::Blur => ("All sharp", "Strong"),
            Self::Window | Self::Lamp => ("Off", "Bright"),
            Self::Turn => ("Left", "Right"),
        }
    }

    fn range(self) -> (f32, f32) {
        if self == Self::Turn { (-120.0, 120.0) } else { (0.0, 100.0) }
    }

    /// Twice the usual light is 100, so the usual light is 50.
    fn read(self, look: &PhotoLook) -> f32 {
        match self {
            Self::Focus => (look.focus + 1.0) * 50.0,
            Self::Blur => look.blur * 100.0,
            Self::Window => look.window * 50.0,
            Self::Turn => look.turn,
            Self::Lamp => look.lamp * 50.0,
        }
    }

    fn write(self, look: &mut PhotoLook, value: f32) {
        match self {
            Self::Focus => look.focus = value / 50.0 - 1.0,
            Self::Blur => look.blur = value / 100.0,
            Self::Window => look.window = value / 50.0,
            Self::Turn => look.turn = value,
            Self::Lamp => look.lamp = value / 50.0,
        }
    }
}

pub(crate) fn build(
    mut commands: Commands,
    theme: Res<Theme>,
    look: Res<PhotoLook>,
    roots: Query<(Entity, Ref<ScreenRoot>)>,
) {
    let here = |r: &ScreenRoot| *r == ScreenRoot::Place(Place::Photo);
    let Some((root, _)) = roots.iter().find(|(_, r)| here(r) && r.is_added()) else { return };
    let theme = &*theme;
    commands.entity(root).with_children(|p| {
        p.spawn(dark_panel(Node {
            position_type: PositionType::Absolute,
            right: px(EDGE),
            top: px(EDGE),
            bottom: px(EDGE),
            width: px(SIDE - EDGE),
            max_width: percent(50),
            padding: UiRect::axes(px(30), px(26)),
            ..column(theme.gap)
        }))
        .with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Title, "Photo"));
            p.spawn(theme.soft_light_text(
                TextStyle::Body,
                "Drag to turn the view. Use the wheel to go nearer. Click the item to focus there.",
            ));
            let sheet = Node {
                min_height: px(0),
                flex_grow: 1.0,
                flex_basis: px(0),
                padding: UiRect::axes(px(22), px(18)),
                ..column(0.0)
            };
            p.spawn(paper_sheet(sheet)).with_children(|p| {
                scroll_column(p, theme, "photo", theme.gap, |p| {
                    for control in Control::ALL {
                        p.spawn(Node { flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
                            p.spawn(theme.text(TextStyle::Name, control.name()));
                            let (low, high) = control.ends();
                            p.spawn(row(12.0)).with_children(|p| {
                                p.spawn(theme.soft_text(TextStyle::Small, low));
                                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..default() })
                                    .with_children(|p| add_slider(p, theme, control, &look));
                                p.spawn(theme.soft_text(TextStyle::Small, high));
                            });
                        });
                    }
                });
            });
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..row(10.0) })
                .with_children(|p| {
                    button(p, theme, ButtonLook::Main, "Save photo").observe(
                        |_: On<Activate>, mut save: MessageWriter<SaveNow>| {
                            save.write(SaveNow);
                        },
                    );
                    button(p, theme, ButtonLook::Normal, "Reset").observe(
                        |_: On<Activate>, mut look: ResMut<PhotoLook>| {
                            *look = PhotoLook::default();
                        },
                    );
                    button(p, theme, ButtonLook::Normal, "Back").insert(Do::Go(Place::Result));
                });
        });
    });
}

fn add_slider(p: &mut ChildSpawnerCommands, theme: &Theme, control: Control, look: &PhotoLook) {
    slider(p, theme, control.name(), control.read(look), control.range(), 1.0)
        .insert(control)
        .observe(move |new: On<ValueChange<f32>>, mut look: ResMut<PhotoLook>| {
            control.write(&mut look, new.value);
        });
}

/// A click on the item and the Reset button also change the sliders.
pub(crate) fn show_values(
    mut commands: Commands,
    look: Res<PhotoLook>,
    sliders: Query<(Entity, &Control, &SliderValue)>,
) {
    if look.is_changed() {
        for (entity, control, shown) in &sliders {
            let value = control.read(&look);
            if (shown.0 - value).abs() > 1e-3 {
                commands.entity(entity).insert(SliderValue(value));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_slider_keeps_its_value() {
        for control in Control::ALL {
            let (low, high) = control.range();
            for value in [low, high, (low + high) / 2.0, 30.0] {
                let mut look = PhotoLook::default();
                control.write(&mut look, value);
                assert!((control.read(&look) - value).abs() < 1e-3, "{control:?} {value}");
            }
        }
    }

    #[test]
    fn the_usual_light_is_in_the_middle() {
        let look = PhotoLook::default();
        assert_eq!(Control::Window.read(&look), 50.0);
        assert_eq!(Control::Lamp.read(&look), 50.0);
        assert_eq!(Control::Turn.read(&look), 0.0);
    }
}
