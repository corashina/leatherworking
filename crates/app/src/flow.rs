//! The way through the game: choice, bench, result, shelf.
//!
//! `Bench` exists only while the bench or the result is open. An item goes on the shelf
//! immediately when it is finished, so it is safe if the player closes the page then.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput};
use craft::{Change, Gesture, ItemWork, Refused};
use game_ui::view::Notice;
use game_ui::{Place, Screens, Settings, UiAction};
use leather_core::ecs::BenchSet;
use shop::ecs::{Save, SaveInput, ShopCatalog};

use crate::save::{self, Made};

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
                    act.in_set(FlowSet::Act),
                    record.in_set(BenchSet::Record),
                    leave.in_set(FlowSet::Leave),
                ),
            );
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Game<'w, 's> {
    commands: Commands<'w, 's>,
    save: ResMut<'w, Save>,
    screens: ResMut<'w, Screens>,
    notice: ResMut<'w, Notice>,
    settings: Res<'w, Settings>,
}

impl Game<'_, '_> {
    fn initials(&self) -> &str {
        if self.settings.initials.is_empty() { INITIALS } else { &self.settings.initials }
    }

    /// Continues the saved work on this item, or starts a new item.
    fn start(&mut self, item: &str, leather: &str) {
        let saved = save::read_work(&mut self.save.0, item, leather, &mut self.notice);
        match saved.map_or_else(|| ItemWork::start(item, leather, self.initials()), Ok) {
            Ok(work) => {
                save::open_work(&mut self.save.0, &work);
                self.commands.insert_resource(Bench(work));
            }
            Err(reason) => {
                self.notice.0 = Some(reason);
                self.screens.go(Place::Choose);
            }
        }
    }

    fn show(&mut self, id: &str) {
        match save::read_made(&self.save.0, id) {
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
    bench: Option<Res<Bench>>,
    mut game: Game,
) {
    for action in actions.read() {
        let mut send = |gesture| {
            gestures.write(CraftInput(gesture));
        };
        match action {
            UiAction::Start { item, leather } | UiAction::StartPractice { item, leather } => {
                game.start(item, leather);
            }
            UiAction::MakeAgain => match &bench {
                Some(bench) => game.start(bench.0.item(), bench.0.leather()),
                None => game.screens.go(Place::Choose),
            },
            UiAction::NextStep => send(Gesture::NextStep),
            UiAction::FinishRow => send(Gesture::FinishRow),
            UiAction::SkipStep => send(Gesture::Skip),
            UiAction::StepBack => send(Gesture::Back),
            UiAction::ShowItem(id) => game.show(id),
            UiAction::SavePhoto => {
                game.notice.0 = Some("This version cannot save a photo yet.".into());
            }
            UiAction::ChangeSettings(new) => save::store_settings(&mut game.save.0, new),
            UiAction::ExportSave => drop(saves.write(SaveInput::Export)),
            UiAction::ImportSave => drop(saves.write(SaveInput::Import)),
            UiAction::NewGame => drop(saves.write(SaveInput::NewGame)),
            // The item is on the shelf since it was finished.
            UiAction::PutOnShelf => {}
            // Stage 2.
            UiAction::Sell | UiAction::SellItem(_) | UiAction::Buy(_) | UiAction::NewScrap => {}
        }
    }
}

/// Puts each gesture into the work, and saves it after each complete action.
fn record(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageWriter<CraftOutput>,
    bench: Option<ResMut<Bench>>,
    catalog: Res<ShopCatalog>,
    mut made: ResMut<Made>,
    mut game: Game,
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
        let result = work.apply(gesture.clone());
        finished |= result == Ok(Change::ItemDone);
        outputs.write(CraftOutput(result));
    }
    if *work == before {
        return;
    }
    bench.set_changed();
    if finished {
        let quality = catalog.0.prices().part_weights.quality(&bench.0.part_scores());
        made.add(&mut game.save.0, &bench.0, quality);
        game.screens.go(Place::Result);
    } else if complete {
        save::store_work(&mut game.save.0, &bench.0);
    }
}

fn leave(
    mut commands: Commands,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    mut save: ResMut<Save>,
) {
    let Some(bench) = bench else { return };
    if matches!(screens.place(), Place::Bench | Place::Result) {
        return;
    }
    if bench.0.step().is_some() {
        save::store_work(&mut save.0, &bench.0);
        save::close_work(&mut save.0);
    }
    commands.remove_resource::<Bench>();
}
