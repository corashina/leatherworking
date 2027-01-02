//! What each control does.

use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerPressState;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button};

use crate::action::UiAction;
use crate::amount::SheetPick;
use crate::cover::Cover;
use crate::guide::Levels;
use crate::rush::{OpenFor, RushView};
use crate::screen::{Panel, Place, Screens};
use crate::settings::Settings;
use crate::units::Units;
use crate::view::{
    Catalog, Choice, Exercises, Id, Notice, OrderView, OrdersView, ResultView, Shelf, Stages,
    StepView, ToolBook,
};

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
    SimpleRoom(bool),
    Glow(bool),
    FewerFlashes(bool),
    FirstHelp(bool),
    AutoTools(bool),
    QuickSteps(bool),
    Units(Units),
    /// Adds this letter to the initials.
    Letter(char),
    NoInitials,
}

/// The leathers that the list below the 3D model shows.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeatherList {
    /// Also the leathers that are not suitable for the item.
    pub all: bool,
    /// `None`: the page with the selected leather.
    pub page: Option<usize>,
}

/// The result and the leathers show only the important parts first. `true`: the player asked for the
/// other parts too. A new screen starts with `false`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShowsMore(pub bool);

pub(crate) fn show_less_again(
    screens: Res<Screens>,
    mut more: ResMut<ShowsMore>,
    mut last: Local<Place>,
) {
    if std::mem::replace(&mut *last, screens.place()) != screens.place() {
        more.set_if_neq(ShowsMore(false));
    }
}

/// A side of the 3D model on the leather screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelSide {
    #[default]
    Full,
    /// So near that the grain shows.
    Near,
    Back,
}

/// The 3D model on the leather screen. The `workshop` crate shows it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelView {
    pub side: ModelSide,
    /// It changes with each click, so the same button works again after the player turned the model.
    pub clicks: u32,
    /// `app` makes the model. Until then, the screen tells the player to wait.
    pub waits: bool,
}

/// What a control does when the player uses it. Add it to a button.
#[derive(Component, Clone, Debug, PartialEq)]
pub enum Do {
    Go(Place),
    Open(Panel),
    /// Opens this panel, and closes all others.
    OpenOnly(Panel),
    Close(Panel),
    Toggle(Panel),
    SelectItem(Id),
    SelectLeather(Id),
    /// Opens the leathers for this level. Unfinished work on it continues immediately. With
    /// `Stages::quick`, new work also starts immediately when the player has the leather.
    PickLevel(Id),
    /// Always opens the leathers for this level.
    ChooseLeather(Id),
    /// Selects a sheet on the page `Place::Plan`.
    PickSheet(Id),
    /// Shows the less important parts of this screen, or hides them.
    ShowMore(bool),
    /// Opens a page of the leathers.
    ListLeathers(LeatherList),
    /// Turns the 3D model.
    ShowSide(ModelSide),
    /// The same as `PickLevel` for the next level after the result.
    NextLevel(Id),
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

/// The leather that the player selected. A level that cannot use it does not change it.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct Liked(Option<Id>);

/// The change to a different 3D scene. With `Stages::covers`, the loading screen comes first.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct SceneChange<'w> {
    stages: Res<'w, Stages>,
    cover: ResMut<'w, Cover>,
    catalog: Res<'w, Catalog>,
    exercises: Res<'w, Exercises>,
    shelf: Res<'w, Shelf>,
    result: Res<'w, ResultView>,
    rush: Res<'w, RushView>,
    orders: Res<'w, OrdersView>,
}

impl SceneChange<'_> {
    fn start(
        &mut self,
        screens: &mut Screens,
        actions: &mut MessageWriter<UiAction>,
        place: Option<Place>,
        action: Option<UiAction>,
    ) {
        if self.stages.covers {
            let title = self.title(place, action.as_ref());
            return self.cover.hide(title, place, action);
        }
        if let Some(place) = place {
            screens.go(place);
        }
        if let Some(action) = action {
            actions.write(action);
        }
    }

    /// A new round. The loading screen comes only before the first one, when the tools are not ready.
    /// `action` is `StartRush` or `StartDaily`.
    pub fn start_rush(
        &mut self,
        screens: &mut Screens,
        actions: &mut MessageWriter<UiAction>,
        action: UiAction,
    ) {
        if self.rush.is_loaded {
            screens.go(Place::Bench);
            actions.write(action);
        } else {
            self.start(screens, actions, Some(Place::Bench), Some(action));
        }
    }

    fn order(&self, id: &Id) -> Option<&OrderView> {
        self.orders.orders.iter().find(|order| order.id == *id)
    }

    fn can_start(&self, action: &UiAction) -> bool {
        let UiAction::MakeOrder(id) = action else { return false };
        self.stages.quick && self.order(id).is_some_and(|order| order.starts)
    }

    /// The name of the item, or the name of the place.
    fn title(&self, place: Option<Place>, action: Option<&UiAction>) -> String {
        let name = match action {
            Some(
                UiAction::Start { item, .. }
                | UiAction::StartPractice { item, .. }
                | UiAction::BuyAndStart { item, .. }
                | UiAction::Replace { item, .. },
            ) => self.catalog.item(item).map(|item| &item.name),
            Some(UiAction::StartExercise(id)) => {
                self.exercises.0.iter().find(|e| e.id == *id).map(|e| &e.name)
            }
            Some(UiAction::ShowItem(id)) => {
                self.shelf.items.iter().find(|item| item.id == *id).map(|item| &item.name)
            }
            Some(UiAction::MakeAgain) => Some(&self.result.item),
            Some(UiAction::MakeOrder(id)) => self.order(id).map(|order| &order.item),
            Some(UiAction::StartRush) => return "Rush".into(),
            Some(UiAction::StartDaily) => return "Today's challenge".into(),
            _ => None,
        };
        let place = match place {
            Some(Place::Shelf) => "Your shelf",
            Some(Place::Character) => "Your character",
            _ => "Your bench",
        };
        name.filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| place.into())
    }
}

#[expect(clippy::too_many_arguments, reason = "each control can change a different resource")]
pub(crate) fn on_activate(
    activate: On<Activate>,
    controls: Query<&Do>,
    mut screens: ResMut<Screens>,
    mut choice: ResMut<Choice>,
    (mut liked, mut more): (ResMut<Liked>, ResMut<ShowsMore>),
    (mut list, mut model): (ResMut<LeatherList>, ResMut<ModelView>),
    mut settings: ResMut<Settings>,
    mut page: ResMut<OpenPage>,
    (mut shop_page, mut sheet): (ResMut<ShopPage>, ResMut<SheetPick>),
    mut question: ResMut<Question>,
    mut notice: ResMut<Notice>,
    mut actions: MessageWriter<UiAction>,
    book: Res<ToolBook>,
    step: Res<StepView>,
    mut scene: SceneChange,
    mut focus: ResMut<InputFocus>,
    (keyboard, open): (Res<InputFocusVisible>, Res<OpenFor>),
) {
    let Ok(control) = controls.get(activate.entity) else { return };
    if scene.cover.is_on() {
        return;
    }
    // After a click, the Space key belongs to the camera, not to the button.
    if !keyboard.0 {
        focus.clear();
    }
    match control.clone() {
        Do::Go(place @ (Place::Shelf | Place::Character)) => {
            scene.start(&mut screens, &mut actions, Some(place), None);
        }
        Do::Go(place) => {
            if place == Place::Plan {
                *sheet = SheetPick::default();
            }
            screens.go(place);
        }
        Do::PickSheet(id) => sheet.pick(id),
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
        Do::OpenOnly(panel) => {
            while screens.close_top() {}
            screens.open(panel);
        }
        Do::Close(panel) => screens.close(panel),
        Do::Toggle(panel) => screens.toggle(panel),
        Do::SelectItem(id) => choice.item = Some(id),
        Do::SelectLeather(id) => {
            liked.0 = Some(id.clone());
            choice.leather = Some(id);
        }
        Do::ShowPage(new) => *page = new,
        Do::ShowMore(new) => more.0 = new,
        Do::ListLeathers(new) => *list = new,
        Do::ShowSide(side) => {
            (model.side, model.clicks) = (side, model.clicks.wrapping_add(1));
        }
        start @ (Do::Start | Do::PickLevel(_) | Do::NextLevel(_) | Do::ChooseLeather(_)) => {
            let wants_leathers = matches!(start, Do::ChooseLeather(_));
            if let Do::PickLevel(id) | Do::NextLevel(id) | Do::ChooseLeather(id) = start {
                if choice.item.as_ref() != Some(&id) || choice.check(&scene.catalog).is_err() {
                    select_level(&mut choice, &scene.catalog, &liked, id);
                }
                // The leather of the item on the bench is already cut.
                let ready = choice.check(&scene.catalog).ok();
                let on_bench = ready.is_some() && ready == scene.catalog.on_bench;
                // The locks of the leathers are still for the level before, so they do not count.
                let has_leather = ready.as_ref().is_some_and(|(item, leather)| {
                    let item = scene.catalog.item(item);
                    !scene.stages.shop || item.is_some_and(|item| item.ready.contains(leather))
                });
                let starts = on_bench || scene.stages.quick && has_leather;
                if wants_leathers || !starts {
                    *list = LeatherList::default();
                    (model.side, model.clicks) = (ModelSide::Full, model.clicks.wrapping_add(1));
                    return screens.go(Place::Leather);
                }
            }
            if let Ok((item, leather)) = choice.check(&scene.catalog) {
                let start = UiAction::Start { item, leather };
                scene.start(&mut screens, &mut actions, Some(Place::Bench), Some(start));
            }
        }
        Do::ShowGoods(new) => *shop_page = new,
        Do::Practice => {
            if let Ok((item, leather)) = choice.check_practice(&scene.catalog) {
                let start = UiAction::StartPractice { item, leather };
                scene.start(&mut screens, &mut actions, Some(Place::Bench), Some(start));
            }
        }
        Do::Ask(new) => {
            *question = new;
            screens.open(Panel::Question);
        }
        Do::Yes => {
            screens.close(Panel::Question);
            let action = question.action.clone();
            if matches!(action, UiAction::Replace { .. }) {
                scene.start(&mut screens, &mut actions, None, Some(action));
            } else {
                actions.write(action);
            }
        }
        Do::CloseNotice => notice.0 = None,
        Do::Set(value) => {
            match value {
                SetTo::TextSize(size) => settings.text_size = size,
                SetTo::EasyMouse(on) => settings.easy_mouse = on,
                SetTo::LessMotion(on) => settings.less_motion = on,
                SetTo::SimpleRoom(on) => settings.simple_room = on,
                SetTo::Glow(on) => settings.glow = on,
                SetTo::FewerFlashes(on) => settings.fewer_flashes = on,
                SetTo::FirstHelp(on) => settings.first_help = on,
                SetTo::QuickSteps(on) => settings.quick_steps = on,
                SetTo::AutoTools(on) => settings.auto_tools = on,
                SetTo::Units(units) => settings.units = units,
                SetTo::Letter(letter) => settings.add_letter(letter),
                SetTo::NoInitials => settings.initials.clear(),
            }
            actions.write(UiAction::ChangeSettings(settings.clone()));
        }
        // The player clicked for the piece, not for this button.
        Do::Send(UiAction::StartRush | UiAction::StartDaily)
            if screens.place() == Place::Rush && !open.is_ready() => {}
        Do::Send(action @ (UiAction::StartRush | UiAction::StartDaily)) => {
            scene.start_rush(&mut screens, &mut actions, action);
        }
        // One click starts the work, as on a level.
        Do::Send(action @ UiAction::MakeOrder(_)) if scene.can_start(&action) => {
            scene.start(&mut screens, &mut actions, Some(Place::Bench), Some(action));
        }
        Do::Send(action) => {
            let place = match action {
                UiAction::PutOnShelf => Some(Place::Shelf),
                UiAction::MakeAgain | UiAction::StartExercise(_) | UiAction::BuyAndStart { .. } => {
                    Some(Place::Bench)
                }
                // `app` goes to the result.
                UiAction::ShowItem(_) => None,
                _ => return send(action, &mut screens, &mut actions),
            };
            scene.start(&mut screens, &mut actions, place, Some(action));
        }
    }
}

/// Sends an action that does not change the 3D scene.
fn send(action: UiAction, screens: &mut Screens, actions: &mut MessageWriter<UiAction>) {
    match action {
        UiAction::MakeOrder(_) => screens.go(Place::Leather),
        // These are in the menu of the bench. The player must see the work again.
        UiAction::StepBack => screens.close(Panel::Menu),
        // The coins fly to the purse on the result, so the player stays there.
        UiAction::GiveOrder { .. } if screens.place() != Place::Result => {
            screens.go(Place::Orders);
        }
        _ => {}
    }
    actions.write(action);
}

/// Selects the item. A leather that is not possible for it changes to the first good one.
fn select_level(choice: &mut Choice, catalog: &Catalog, liked: &Liked, id: Id) {
    let wanted = [liked.0.clone(), choice.leather.clone()];
    // If nothing is ready, the leather must be one that the shop sells to the player now.
    let lists = catalog.item(&id).map(|item| [&item.ready, &item.can_buy]);
    if let Some(ready) = lists.into_iter().flatten().find(|list| !list.is_empty()) {
        let leather = wanted.into_iter().flatten().find(|leather| ready.contains(leather));
        *choice = Choice { item: Some(id), leather: leather.or_else(|| ready.first().cloned()) };
        return;
    }
    let leathers =
        wanted.into_iter().chain(catalog.leathers.iter().map(|leather| Some(leather.id.clone())));
    let options = leathers.map(|leather| Choice { item: Some(id.clone()), leather });
    // Nothing is locked here, because a locked level still shows a good leather.
    let good = options.into_iter().find(|option| option.check_practice(catalog).is_ok());
    *choice = good.unwrap_or(Choice { item: Some(id), leather: None });
}

/// A fast click can start and end in the frame after a screen is built again. The button is then
/// new, so it gets the start of the click, but not the end. This completes the click.
pub(crate) fn finish_fast_clicks(
    mut commands: Commands,
    pointers: Query<&PointerPressState>,
    pressed: Query<(Entity, &Hovered), (With<Button>, With<Pressed>)>,
) {
    if pointers.iter().any(PointerPressState::is_primary_pressed) {
        return;
    }
    for (entity, hovered) in &pressed {
        commands.entity(entity).remove::<Pressed>();
        if hovered.get() {
            commands.trigger(Activate { entity });
        }
    }
}

/// The mouse must rest on a level for this time. So it can move across the others.
const REST_SECONDS: f32 = 0.16;

/// The tag shows the level below the mouse, or the level with the keyboard focus.
#[expect(clippy::too_many_arguments, reason = "the mouse and the keyboard can show a level")]
pub(crate) fn look_at_level(
    time: Res<Time<Real>>,
    levels: Query<(&Do, &Hovered)>,
    focus: Res<InputFocus>,
    keyboard: Res<InputFocusVisible>,
    pressed: Query<(), With<Pressed>>,
    catalog: Res<Catalog>,
    liked: Res<Liked>,
    mut choice: ResMut<Choice>,
    mut resting: Local<(Option<Id>, f32)>,
) {
    let level = |action: &Do| match action {
        Do::PickLevel(id) => Some(id.clone()),
        _ => None,
    };
    let focused = focus.get().filter(|_| keyboard.0).and_then(|entity| levels.get(entity).ok());
    if let Some(id) = focused.and_then(|(action, _)| level(action)) {
        if choice.item.as_ref() != Some(&id) {
            select_level(&mut choice, &catalog, &liked, id);
        }
        return;
    }
    let below = levels.iter().filter(|(_, hovered)| hovered.get()).find_map(|(a, _)| level(a));
    if below != resting.0 {
        *resting = (below, 0.0);
        return;
    }
    resting.1 += time.delta_secs();
    // A new tag builds the screen again, and a click must not lose its button.
    if resting.1 >= REST_SECONDS
        && pressed.is_empty()
        && let Some(id) = &resting.0
        && choice.item.as_ref() != Some(id)
    {
        select_level(&mut choice, &catalog, &liked, id.clone());
    }
}

/// When the game starts, the next level is ready to start.
pub(crate) fn choose_next_level(
    levels: Res<Levels>,
    catalog: Res<Catalog>,
    liked: Res<Liked>,
    mut choice: ResMut<Choice>,
) {
    if choice.item.is_none()
        && let Some(next) = &levels.next
        && catalog.item(next).is_some()
    {
        // Unfinished work comes first.
        let on_bench = catalog.on_bench.as_ref().map(|(item, _)| item);
        select_level(&mut choice, &catalog, &liked, on_bench.unwrap_or(next).clone());
    }
}

/// A message is for the screen that was open when it came.
pub(crate) fn close_old_notice(
    screens: Res<Screens>,
    mut notice: ResMut<Notice>,
    mut last: Local<Option<Place>>,
) {
    let is_new_place = last.replace(screens.place()).is_some_and(|last| last != screens.place());
    if is_new_place && notice.0.is_some() && !notice.is_changed() {
        notice.0 = None;
    }
}

/// Escape closes the top panel. F1 opens and closes help.
pub(crate) fn keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    rush: Res<RushView>,
    mut screens: ResMut<Screens>,
    mut focus: ResMut<InputFocus>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        focus.clear();
        screens.escape();
    }
    if keyboard.just_pressed(KeyCode::F1) && screens.bench_is_active() && !rush.on {
        screens.toggle(Panel::Help);
    }
}
