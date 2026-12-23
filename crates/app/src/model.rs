//! The finished item for the leather screen. A robot makes it in small parts, so the game does not
//! stop: a satchel needs more than one second of work.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use bevy::platform::time::Instant;
use bevy::prelude::*;
use craft::ecs::Bench;
use craft::robot::{Player, gestures};
use craft::{Gesture, ItemWork};
use game_ui::nav::ModelView;
use game_ui::view::Choice;
use game_ui::{Place, Screens, Settings};
use leather_core::ecs::BenchSet;
use leather_data::{Action, catalog};
use leather_render::{Drawings, finished};
use workshop::StandModel;

use crate::flow::{FlowSet, initials};
use crate::trade::read_leather_id;
use crate::views::LEATHERS;

/// The time in one frame. The player waits for the first model, but not for a new leather, because
/// the old model shows it immediately.
const FIRST: Duration = Duration::from_millis(18);
const NEXT: Duration = Duration::from_millis(7);
/// The player is still on the screen with the levels.
const EARLY: Duration = Duration::from_millis(2);

pub struct ModelPlugin;

impl Plugin for ModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Models>()
            .add_systems(Update, make.after(FlowSet::Act).before(BenchSet::Input));
    }
}

/// The models of one item.
#[derive(Resource, Default)]
struct Models {
    item: String,
    initials: String,
    /// The key is the leather.
    ready: HashMap<String, Drawings>,
    maker: Option<Maker>,
    /// The leather on the stand. `false`: the shape is from a different leather.
    shown: Option<(String, bool)>,
}

/// An unfinished item with the next moves of the robot.
struct Maker {
    leather: String,
    work: ItemWork,
    moves: VecDeque<Gesture>,
}

impl Maker {
    fn new(item: &str, leather: &str, initials: &str) -> Option<Self> {
        let work = ItemWork::start(item, leather, initials).ok()?;
        Some(Self { leather: leather.into(), work, moves: VecDeque::new() })
    }

    /// Makes one move. Gives `true` when the item is finished.
    fn advance(&mut self) -> bool {
        let Some(step) = self.work.step() else { return true };
        let next = self.moves.pop_front();
        // The player selects the dye and the decoration later, so the model shows the leather.
        let is_extra = matches!(step.action, Action::Dye { .. } | Action::Decorate { .. });
        let next = match next {
            Some(next) => next,
            None if step.optional && is_extra => Gesture::Skip,
            None if self.work.progress() >= 1.0 => Gesture::NextStep,
            None => {
                self.moves = gestures(&self.work, &Player::PERFECT).into();
                return false;
            }
        };
        if let Err(refused) = self.work.apply(next) {
            // A test makes all items, so this does not occur in the game.
            error!("the model of {} stops at {}: {refused:?}", self.work.item(), step.id);
            return true;
        }
        false
    }
}

fn make(
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    choice: Res<Choice>,
    settings: Res<Settings>,
    mut models: ResMut<Models>,
    mut stand: ResMut<StandModel>,
    mut view: ResMut<ModelView>,
) {
    let place = screens.place();
    let is_open = place == Place::Leather;
    let models = &mut *models;
    if bench.is_some() || !(is_open || place == Place::Choose) {
        models.maker = None;
        return;
    }
    let Some(item) = choice.item.as_deref() else { return };
    let initials = initials(&settings);
    if models.item != item || models.initials != initials {
        *models = Models { item: item.into(), initials: initials.into(), ..default() };
        stand.0 = None;
    }
    let selected = choice.leather.as_deref().map(|id| read_leather_id(id).0);
    let fits = |leather: &&str| catalog().job(item, leather).is_ok();
    let suitable = selected.filter(fits);
    // For a leather that is not suitable, one model of a different leather is sufficient.
    let wanted =
        suitable.or_else(|| LEATHERS.into_iter().filter(|_| models.ready.is_empty()).find(fits));

    let is_made = |leather: &str| models.ready.contains_key(leather);
    match wanted.filter(|leather| !is_made(leather)) {
        Some(leather) => {
            if models.maker.as_ref().is_none_or(|maker| maker.leather != leather) {
                models.maker = Maker::new(item, leather, initials);
            }
            let time = match () {
                () if !is_open => EARLY,
                () if models.ready.is_empty() => FIRST,
                () => NEXT,
            };
            let start = Instant::now();
            while let Some(maker) = &mut models.maker
                && start.elapsed() < time
            {
                if maker.advance() {
                    let model = finished(&maker.work).item;
                    models.ready.insert(maker.leather.clone(), model);
                    models.maker = None;
                }
            }
        }
        None => models.maker = None,
    }

    if is_open {
        show(models, selected, &mut stand);
        let waits = models.shown.is_none();
        if view.waits != waits {
            view.waits = waits;
        }
    }
}

/// Shows the exact model, or the shape of a different leather with the new look.
fn show(models: &mut Models, selected: Option<&str>, stand: &mut StandModel) {
    let any = || models.ready.keys().min().map(String::as_str);
    let Some(leather) = selected.or_else(any) else { return };
    let exact = models.ready.get(leather);
    let new = Some((leather.to_string(), exact.is_some()));
    if models.shown == new {
        return;
    }
    let old = models.shown.as_ref().map(|(leather, _)| leather.as_str());
    let from = old.filter(|old| models.ready.contains_key(*old)).or_else(any);
    let model = exact.cloned().or_else(|| {
        let from = from?;
        Some(models.ready.get(from)?.in_leather(from, leather))
    });
    if model.is_some() {
        stand.0 = model;
        models.shown = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::ITEMS;

    #[test]
    fn the_robot_makes_a_model_of_each_item() {
        for item in ITEMS {
            let leather = LEATHERS.into_iter().find(|leather| catalog().job(item, leather).is_ok());
            let mut maker = Maker::new(item, leather.unwrap(), "AB").unwrap();
            while !maker.advance() {}
            assert!(maker.work.step().is_none(), "{item} is not finished");
            assert!(finished(&maker.work).item.bounds().is_some(), "{item}");
        }
    }
}
