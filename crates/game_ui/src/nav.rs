//! What each control does.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::action::UiAction;
use crate::screen::{Panel, Place, Screens};
use crate::settings::Settings;
use crate::view::{Catalog, Choice, Id};

/// The page that is open in the tool book.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenPage {
    pub leathers: bool,
    /// The number in the list. The first page is open when the game starts.
    pub index: usize,
}

/// One new value for a setting. It keeps the other settings, which can be newer than the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetTo {
    TextSize(u16),
    EasyMouse(bool),
    LessMotion(bool),
}

/// What a control does when the player uses it. Add it to a button.
#[derive(Component, Clone, Debug, PartialEq)]
pub enum Do {
    Go(Place),
    Open(Panel),
    Close(Panel),
    Toggle(Panel),
    SelectItem(Id),
    SelectLeather(Id),
    ShowPage(OpenPage),
    Start,
    /// Change one setting.
    Set(SetTo),
    /// Send this to `app`.
    Send(UiAction),
}

#[expect(clippy::too_many_arguments, reason = "each control can change a different resource")]
pub(crate) fn on_activate(
    activate: On<Activate>,
    controls: Query<&Do>,
    catalog: Res<Catalog>,
    mut screens: ResMut<Screens>,
    mut choice: ResMut<Choice>,
    mut settings: ResMut<Settings>,
    mut page: ResMut<OpenPage>,
    mut actions: MessageWriter<UiAction>,
) {
    let Ok(control) = controls.get(activate.entity) else { return };
    match control.clone() {
        Do::Go(place) => screens.go(place),
        Do::Open(panel) => screens.open(panel),
        Do::Close(panel) => screens.close(panel),
        Do::Toggle(panel) => screens.toggle(panel),
        Do::SelectItem(id) => choice.item = Some(id),
        Do::SelectLeather(id) => choice.leather = Some(id),
        Do::ShowPage(new) => *page = new,
        Do::Start => {
            if let Ok((item, leather)) = choice.check(&catalog) {
                screens.go(Place::Bench);
                actions.write(UiAction::Start { item, leather });
            }
        }
        Do::Set(value) => {
            match value {
                SetTo::TextSize(size) => settings.text_size = size,
                SetTo::EasyMouse(on) => settings.easy_mouse = on,
                SetTo::LessMotion(on) => settings.less_motion = on,
            }
            actions.write(UiAction::ChangeSettings(settings.clone()));
        }
        Do::Send(action) => {
            match action {
                UiAction::PutOnShelf => screens.go(Place::Shelf),
                UiAction::Sell => screens.go(Place::Shop),
                UiAction::MakeAgain => screens.go(Place::Bench),
                _ => {}
            }
            actions.write(action);
        }
    }
}

/// Escape closes the top panel. F1 opens and closes help.
pub(crate) fn keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut screens: ResMut<Screens>,
    mut focus: ResMut<InputFocus>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        focus.clear();
        screens.escape();
    }
    if keyboard.just_pressed(KeyCode::F1) && screens.bench_is_active() {
        screens.toggle(Panel::Help);
    }
}
