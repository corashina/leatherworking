//! The way through the game: choice, bench, result, shelf.
//!
//! `Bench` exists only while the bench, the result or the photo is open. An item goes on the shelf
//! immediately when it is finished, so it is safe if the player closes the page then.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput};
use craft::robot::{self, Player};
use craft::{Change, Gesture, ItemWork, Refused};
use game_ui::view::{Choice, Notice, Stages};
use game_ui::{Panel, Place, Screens, Settings, UiAction};
use leather_core::ecs::BenchSet;
use leather_data::{Step, StepKind};
use shop::Mode;
use shop::ecs::{Save, SaveInput, SaveOutput, ShopCatalog};

use crate::designs;
use crate::exercises::{self, Results, is_exercise};
use crate::finds::{self, Finds};
use crate::levels::Progress;
use crate::pictures::Pictures;
use crate::rush::Rush;
use crate::save::{self, Made};
use crate::score::Score;
use crate::tool_help;
use crate::trade::{self, CannotStart, Trade};

/// The letters when the player removed the initials in the settings.
const INITIALS: &str = "AB";

/// The systems that change the place in the game. They run before and after `BenchSet::Record`.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FlowSet {
    /// Does each `UiAction`.
    Act,
    /// Removes `Bench` when the player leaves.
    Leave,
}

pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Made>()
            .configure_sets(
                Update,
                (FlowSet::Act.before(BenchSet::Input), FlowSet::Leave.after(BenchSet::Record)),
            )
            .add_systems(
                Update,
                (
                    (act, change_letters).chain().in_set(FlowSet::Act),
                    record.in_set(BenchSet::Record),
                    leave.in_set(FlowSet::Leave),
                ),
            );
    }
}

pub fn initials(settings: &Settings) -> &str {
    if settings.initials.is_empty() { INITIALS } else { &settings.initials }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Game<'w, 's> {
    commands: Commands<'w, 's>,
    save: ResMut<'w, Save>,
    screens: ResMut<'w, Screens>,
    notice: ResMut<'w, Notice>,
    trade: Trade<'w>,
    settings: Res<'w, Settings>,
    choice: ResMut<'w, Choice>,
    stages: Res<'w, Stages>,
    progress: Res<'w, Progress>,
    finds: ResMut<'w, Finds>,
}

impl Game<'_, '_> {
    fn initials(&self) -> &str {
        initials(&self.settings)
    }

    /// Continues the saved work on this item, or starts a new item.
    fn start(&mut self, item: &str, leather: &str, mode: Mode) {
        if self.trade.is_open() {
            return self.start_job(item, leather, mode);
        }
        let saved = save::read_work(&mut self.save.0, item, leather, &mut self.notice);
        match saved.map_or_else(|| ItemWork::start(item, leather, self.initials()), Ok) {
            Ok(mut work) => {
                self.go_to_first_cut(&mut work);
                save::open_work(&mut self.save.0, &save::old_work_name(&work), &work);
                self.commands.insert_resource(Bench(work));
            }
            Err(reason) => {
                self.notice.0 = Some(reason);
                self.screens.go(Place::Leather);
            }
        }
    }

    /// The very first item starts with the knife on the line. The game does the steps before it.
    fn go_to_first_cut(&mut self, work: &mut ItemWork) {
        let is_cut = |step: &Step| step.action.kind() == StepKind::Cut;
        if !self.stages.quick
            || !self.progress.is_new_player()
            || work.own_steps().first().map(|step| &step.id) != work.step().map(|step| &step.id)
            || !work.own_steps().into_iter().any(is_cut)
        {
            return;
        }
        while work.step().is_some_and(|step| !is_cut(step)) {
            robot::play_step(work, &Player::PERFECT);
            if self.apply(work, &Gesture::NextStep).is_err() {
                return;
            }
        }
    }

    /// An exercise always starts from the beginning.
    fn start_exercise(&mut self, id: &str) {
        match ItemWork::start(id, exercises::LEATHER, self.initials()) {
            Ok(work) => {
                // The result has no price.
                self.trade.on_bench.made = None;
                save::open_work(&mut self.save.0, &save::old_work_name(&work), &work);
                self.commands.insert_resource(Bench(work));
            }
            Err(reason) => {
                self.notice.0 = Some(reason);
                self.screens.go(Place::Exercises);
            }
        }
    }

    /// The same with the rules of the shop.
    fn start_job(&mut self, item: &str, leather: &str, mode: Mode) {
        let letters = self.trade.order_letters(&self.save.0, item, mode);
        let initials = letters.clone().unwrap_or_else(|| self.initials().to_owned());
        let save = &mut self.save.0;
        match self.trade.start(save, item, leather, mode) {
            Ok(()) => {}
            Err(CannotStart::Reason(reason)) => {
                self.notice.0 = Some(reason);
                return self.screens.go(Place::Leather);
            }
            Err(CannotStart::OtherItem(other)) => {
                self.trade.ask_to_replace(&other, item, leather);
                self.screens.go(Place::Leather);
                return self.screens.open(Panel::Question);
            }
        }
        let (leather, _) = trade::read_leather_id(leather);
        let mut saved = save::read_job(save, mode, &mut self.notice);
        if let (Some(work), Some(letters)) = (&mut saved, &letters) {
            // Letters that are already on the leather stay.
            let _ = work.set_initials(letters);
        }
        let mut on_sheet =
            |mut work: ItemWork| self.trade.lay_sheet(save, &mut work).then_some(work);
        let work = match saved.and_then(&mut on_sheet) {
            Some(work) => Ok(work),
            None => ItemWork::start(item, leather, &initials)
                .map(|work| on_sheet(work.clone()).unwrap_or(work)),
        };
        match work {
            Ok(mut work) => {
                self.go_to_first_cut(&mut work);
                let save = &mut self.save.0;
                if mode == Mode::Shop {
                    save::store_grade(save, self.trade.on_bench.grade);
                }
                save::open_work(save, &self.trade.work_name(&work), &work);
                self.commands.insert_resource(Bench(work));
                if self.screens.place() != Place::Bench {
                    self.screens.go(Place::Bench);
                }
            }
            Err(reason) => {
                self.notice.0 = Some(reason);
                self.screens.go(Place::Choose);
            }
        }
    }

    /// The purchase stays when the item cannot start, for example because other work is open.
    fn buy_and_start(&mut self, item: &str, leather: &str, offers: &[String]) {
        for offer in offers {
            if let Err(reason) = self.trade.buy(&mut self.save.0, offer) {
                self.show_error(Err(reason));
                return self.screens.go(Place::Leather);
            }
        }
        // The leather before can be a scrap that is too small.
        let good = self.trade.leather_to_use(&self.save.0, item, leather);
        let leather = good.unwrap_or_else(|| leather.into());
        self.choice.leather = Some(leather.clone());
        self.start(item, &leather, Mode::Shop);
    }

    /// The same item, leather and grade again.
    fn start_again(&mut self, work: &ItemWork) {
        if is_exercise(work) {
            return self.start_exercise(work.item());
        }
        let (mode, grade) = (self.trade.mode(), self.trade.on_bench.grade);
        let leather = match grade {
            Some(grade) => trade::leather_id(work.leather(), grade),
            None => work.leather().into(),
        };
        self.start(work.item(), &leather, mode);
    }

    /// Stops the work on the bench and makes the same item from the beginning.
    fn start_over(&mut self, work: &ItemWork) {
        let (item, leather) = (work.item(), work.leather());
        if !is_exercise(work) {
            save::remove_work(&mut self.save.0, &self.trade.work_name(work));
            if self.trade.is_open() {
                self.trade.give_up(&mut self.save.0, self.trade.mode());
                // The other sheets can be too small. Then the first screen says what to buy.
                let leather = self.trade.leather_to_use(&self.save.0, item, leather);
                let leather = leather.unwrap_or_else(|| work.leather().into());
                *self.choice = Choice { item: Some(item.into()), leather: Some(leather) };
            }
        }
        // If the new work cannot start, `leave` must not save the old work again.
        self.commands.remove_resource::<Bench>();
        self.screens.close(Panel::Menu);
        self.start_again(work);
    }

    fn show_error(&mut self, result: Result<(), String>) {
        if let Err(reason) = result {
            self.notice.0 = Some(reason);
        }
    }

    fn show(&mut self, id: &str) {
        let work = if self.trade.is_open() {
            self.trade.show(&self.save.0, id)
        } else {
            save::read_made(&self.save.0, id)
        };
        match work {
            Ok(work) => {
                self.commands.insert_resource(Bench(work));
                self.screens.go(Place::Result);
            }
            Err(reason) => self.notice.0 = Some(reason),
        }
    }
}

fn act(
    mut actions: MessageReader<UiAction>,
    mut gestures: MessageWriter<CraftInput>,
    mut saves: MessageWriter<SaveInput>,
    mut loaded: MessageWriter<SaveOutput>,
    bench: Option<Res<Bench>>,
    (made_before, pictures): (Res<Made>, Res<Pictures>),
    mut game: Game,
) {
    for action in actions.read() {
        let mut send = |gesture| {
            gestures.write(CraftInput(gesture));
        };
        match action {
            UiAction::Start { item, leather } => game.start(item, leather, Mode::Shop),
            UiAction::StartPractice { item, leather } => {
                game.start(item, leather, Mode::Practice);
            }
            UiAction::Replace { item, leather } => {
                game.trade.give_up(&mut game.save.0, Mode::Shop);
                game.start(item, leather, Mode::Shop);
            }
            UiAction::StartOver => match &bench {
                Some(bench) => game.start_over(&bench.0),
                None => game.screens.go(Place::Choose),
            },
            UiAction::MakeAgain => match &bench {
                Some(bench) => game.start_again(&bench.0),
                None => game.screens.go(Place::Choose),
            },
            UiAction::NextStep => send(Gesture::NextStep),
            UiAction::FinishRow => send(Gesture::FinishRow),
            UiAction::SkipStep => send(Gesture::Skip),
            UiAction::StepBack => send(Gesture::Back),
            UiAction::SelectColor(id) => {
                if let Some(what) = bench.as_ref().and_then(|b| b.0.open_color()) {
                    send(Gesture::Color { what, id: id.clone() });
                }
            }
            UiAction::SelectDesign(id) => {
                let design = bench.as_ref().and_then(|b| designs::select(&b.0, id));
                design.into_iter().for_each(&mut send);
            }
            UiAction::ChangeDesign(change) => {
                let design = bench.as_ref().and_then(|b| designs::change(&b.0, *change));
                design.into_iter().for_each(&mut send);
            }
            UiAction::ShowItem(id) => game.show(id),
            UiAction::SavePhoto => game.screens.go(Place::Photo),
            UiAction::ChangeSettings(new) => save::store_settings(&mut game.save.0, new),
            UiAction::ExportSave => drop(saves.write(SaveInput::Export)),
            UiAction::ImportSave => drop(saves.write(SaveInput::Import)),
            UiAction::NewGame => drop(saves.write(SaveInput::NewGame)),
            // The item is on the shelf since it was finished.
            UiAction::PutOnShelf => {}
            // The buttons for these exist only while the shop is open.
            UiAction::Sell => {
                let result = game.trade.sell(&mut game.save.0, None);
                game.show_error(result);
            }
            UiAction::SellItem(id) => {
                let result = game.trade.sell(&mut game.save.0, Some(id));
                game.show_error(result);
            }
            UiAction::Buy(id) => {
                let result = game.trade.buy(&mut game.save.0, id);
                game.show_error(result);
            }
            UiAction::BuyAll(ids) => {
                let result = ids.iter().try_for_each(|id| game.trade.buy(&mut game.save.0, id));
                if let Some(leather) = ids.iter().find_map(|id| trade::bought_leather(id)) {
                    game.choice.leather = Some(leather);
                }
                if let Choice { item: Some(item), leather: Some(leather) } = &*game.choice
                    && let Some(good) = game.trade.leather_to_use(&game.save.0, item, leather)
                {
                    game.choice.leather = Some(good);
                }
                game.show_error(result);
            }
            UiAction::BuyAndStart { item, leather, offers } => {
                game.buy_and_start(item, leather, offers);
            }
            UiAction::NewScrap => game.trade.new_scrap(&mut game.save.0),
            UiAction::StartExercise(id) => game.start_exercise(id),
            UiAction::MakeOrder(id) => {
                let result = game.trade.make_order(&mut game.save.0, id, &mut game.choice);
                let is_good = result.is_ok();
                game.show_error(result);
                // The screen goes to the bench when the player has the leather and the tools.
                if game.screens.place() == Place::Bench {
                    let Choice { item, leather } = game.choice.clone();
                    match item.zip(leather).filter(|_| is_good) {
                        Some((item, leather)) => game.start(&item, &leather, Mode::Shop),
                        None => game.screens.go(Place::Orders),
                    }
                }
            }
            // The names of the parts for the open work are different in the two modes.
            UiAction::SetFreeMode(free) => {
                if bench.is_none() {
                    save::store_mode(&mut game.save.0, *free);
                    loaded.write(SaveOutput::Loaded);
                }
            }
            UiAction::PutBackOrder => game.trade.put_back_order(&mut game.save.0),
            UiAction::RefuseOrder(id) => {
                let result = game.trade.refuse_order(&mut game.save.0, id);
                game.show_error(result);
            }
            UiAction::UseFinish(id) => game.finds.choose(&mut game.save.0, id.as_deref()),
            // `guide` does these.
            UiAction::TakeTool(_) | UiAction::ShowMe | UiAction::UseRuler => {}
            // `quick` does this.
            UiAction::QuickFinish => {}
            // `rush` does this.
            UiAction::StartRush | UiAction::StartDaily => {}
            UiAction::GiveOrder { order, made } => {
                let used = finds::used_leathers(&game.save.0, &made_before);
                let result = game.trade.give_order(
                    &mut game.save.0,
                    order,
                    made,
                    &mut game.finds,
                    &used,
                    &pictures,
                );
                game.show_error(result);
            }
        }
    }
}

/// New letters in the settings are also for the item on the bench, until the player stamps it.
fn change_letters(mut game: Game, bench: Option<ResMut<Bench>>, mut last: Local<Option<String>>) {
    let new = game.initials().to_owned();
    let old = last.replace(new.clone());
    let Some(mut bench) = bench.filter(|_| old.is_some_and(|old| old != new)) else { return };
    let work = &bench.0;
    let ordered = game.trade.order_letters(&game.save.0, work.item(), game.trade.mode());
    if ordered.is_none() && work.step().is_some() && bench.0.set_initials(&new).is_ok() {
        save::store_work(&mut game.save.0, &game.trade.work_name(&bench.0), &bench.0);
    }
}

impl Game<'_, '_> {
    /// With the shop, the tools help, and the end of the layout step uses the leather.
    fn apply(&mut self, work: &mut ItemWork, gesture: &Gesture) -> Result<Change, Refused> {
        let help = self.trade.help_points(&self.save.0, work);
        let layout = |step: &Step| step.action.kind() == StepKind::ChooseLeather;
        if self.trade.has(work)
            && *gesture == Gesture::NextStep
            && work.can_go_next()
            && work.step().is_some_and(layout)
            && let Err(reason) = self.trade.use_leather(&mut self.save.0, work)
        {
            self.notice.0 = Some(reason);
            return Err(Refused::TooEarly("Put the patterns on free leather."));
        }
        work.apply(tool_help::assist(work, gesture.clone(), help))
    }
}

/// Puts each gesture into the work, and saves it after each complete action.
#[expect(clippy::too_many_arguments, reason = "each part keeps its own records")]
fn record(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageWriter<CraftOutput>,
    bench: Option<ResMut<Bench>>,
    catalog: Res<ShopCatalog>,
    mut made: ResMut<Made>,
    mut results: ResMut<Results>,
    rush: Res<Rush>,
    mut game: Game,
    mut score: Score,
) {
    if inputs.is_empty() {
        return;
    }
    let Some(mut bench) = bench else {
        for _ in inputs.read() {
            outputs.write(CraftOutput(Err(Refused::WrongGesture)));
        }
        return;
    };
    let work = &mut bench.bypass_change_detection().0;
    let before = work.clone();
    let (mut complete, mut finished) = (false, false);
    for CraftInput(gesture) in inputs.read() {
        // These are parts of a stroke. The stroke is complete at `Lift`.
        complete |= !matches!(
            gesture,
            Gesture::Follow { .. } | Gesture::Cover { .. } | Gesture::Press { .. }
        );
        // In rush mode, all players have the same tools.
        let result =
            if rush.is_on() { work.apply(gesture.clone()) } else { game.apply(work, gesture) };
        if let Ok(change) = result {
            score.follow(work, gesture, change);
        }
        finished |= result == Ok(Change::ItemDone);
        outputs.write(CraftOutput(result));
    }
    if *work == before {
        return;
    }
    bench.set_changed();
    // The save has only the result of a round.
    if rush.is_on() {
        return;
    }
    let quality = || catalog.0.prices().part_weights.quality(&bench.0.part_scores());
    if finished && is_exercise(&bench.0) {
        results.add(&mut game.save.0, &bench.0, quality());
        game.screens.go(Place::Result);
    } else if finished && game.trade.is_open() {
        if let Some(line) = game.trade.finish(&mut game.save.0, &bench.0, score.run()) {
            game.notice.0 = Some(line);
        }
        game.screens.go(Place::Result);
    } else if finished {
        made.add(&mut game.save.0, &bench.0, quality());
        game.screens.go(Place::Result);
    } else if complete {
        save::store_work(&mut game.save.0, &game.trade.work_name(&bench.0), &bench.0);
    }
}

fn leave(
    mut commands: Commands,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    trade: Trade,
    mut save: ResMut<Save>,
) {
    let Some(bench) = bench else { return };
    if matches!(screens.place(), Place::Bench | Place::Result | Place::Photo) {
        return;
    }
    if is_exercise(&bench.0) {
        exercises::remove_work(&mut save.0, &bench.0);
    } else if bench.0.step().is_some() {
        save::store_work(&mut save.0, &trade.work_name(&bench.0), &bench.0);
        save::close_work(&mut save.0);
    }
    commands.remove_resource::<Bench>();
}
