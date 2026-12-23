//! What each control does.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::action::UiAction;
use crate::screen::{Panel, Place, Screens};
use crate::settings::Settings;
use crate::view::{Catalog, Choice, Id, Notice, StepView, ToolBook};

/// The page that is open in the tool book.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenPage {
    pub leathers: bool,
    /// The number in the list. The first page is open when the game starts.
    pub index: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShopTab {
    #[default]
    Tools,
    Leathers,
    Sell,
}

/// The page that is open in the shop.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShopPage {
    pub tab: ShopTab,
    /// The number in the list.
    pub index: usize,
}

/// The open question. See `Do::Ask`.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Question {
    pub title: String,
    pub text: String,
    /// The button that does the action, for example `Start a new game`.
    pub yes: String,
    pub action: UiAction,
}

impl Default for Question {
    fn default() -> Self {
        let empty = String::new;
        Self { title: empty(), text: empty(), yes: empty(), action: UiAction::ExportSave }
    }
}

/// One new value for a setting. It keeps the other settings, which can be newer than the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetTo {
    TextSize(u16),
    EasyMouse(bool),
    LessMotion(bool),
    /// Adds this letter to the initials.
    Letter(char),
    NoInitials,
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
    ShowGoods(ShopPage),
    Start,
    Practice,
    /// Ask first, then send the action.
    Ask(Question),
    /// The answer to the question.
    Yes,
    CloseNotice,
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
    mut shop_page: ResMut<ShopPage>,
    mut question: ResMut<Question>,
    mut notice: ResMut<Notice>,
    mut actions: MessageWriter<UiAction>,
    book: Res<ToolBook>,
    step: Res<StepView>,
) {
    let Ok(control) = controls.get(activate.entity) else { return };
    match control.clone() {
        Do::Go(place) => screens.go(place),
        Do::Open(panel) => {
            // On the bench, the tool book opens at the tool in use.
            if panel == Panel::ToolBook
                && screens.place() == Place::Bench
                && let Some(index) = book.tools.iter().position(|t| t.name == step.tool)
            {
                *page = OpenPage { leathers: false, index };
            }
            screens.open(panel);
        }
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
        Do::ShowGoods(new) => *shop_page = new,
        Do::Practice => {
            if let Ok((item, leather)) = choice.check_practice(&catalog) {
                screens.go(Place::Bench);
                actions.write(UiAction::StartPractice { item, leather });
            }
        }
        Do::Ask(new) => {
            *question = new;
            screens.open(Panel::Question);
        }
        Do::Yes => {
            screens.close(Panel::Question);
            actions.write(question.action.clone());
        }
        Do::CloseNotice => notice.0 = None,
        Do::Set(value) => {
            match value {
                SetTo::TextSize(size) => settings.text_size = size,
                SetTo::EasyMouse(on) => settings.easy_mouse = on,
                SetTo::LessMotion(on) => settings.less_motion = on,
                SetTo::Letter(letter) => settings.add_letter(letter),
                SetTo::NoInitials => settings.initials.clear(),
            }
            actions.write(UiAction::ChangeSettings(settings.clone()));
        }
        Do::Send(action) => {
            match action {
                UiAction::PutOnShelf => screens.go(Place::Shelf),
                UiAction::Sell => screens.go(Place::Shop),
                UiAction::MakeAgain | UiAction::StartExercise(_) => screens.go(Place::Bench),
                UiAction::MakeOrder(_) => screens.go(Place::Choose),
                UiAction::GiveOrder { .. } => screens.go(Place::Orders),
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
