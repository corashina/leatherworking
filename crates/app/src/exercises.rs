//! The exercises: one technique on a scrap of leather.
//!
//! An exercise uses no leather of the shop and does not go on the shelf. The save has the quality of
//! each exercise in the part `exercises`. Work that is not finished stays in the save only while the
//! bench is open, because an exercise is short.

use std::collections::BTreeMap;

use bevy::prelude::*;
use craft::{Finding, ItemWork};
use game_ui::guide::Cutouts;
use game_ui::view::{ChangeView, ExerciseResult, ExerciseView, Exercises};
use leather_data::catalog;
use serde::{Deserialize, Serialize};
use shop::SaveGame;

use crate::cutouts::add_cutouts;
use crate::save;

/// All exercises use this leather. It shows each mark well.
pub const LEATHER: &str = "veg_tan";

pub struct ExercisesPlugin;

impl Plugin for ExercisesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Results>()
            .add_systems(Startup, fill.after(add_cutouts))
            .add_systems(Update, show_best.run_if(resource_changed::<Results>));
    }
}

/// The quality of each exercise that the player finished.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Results(BTreeMap<String, Quality>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quality {
    pub last: u8,
    pub best: u8,
    /// The best quality before the last time.
    pub best_before: Option<u8>,
}

impl Results {
    /// Stores the quality, and removes the work from the bench of the save.
    pub fn add(&mut self, save: &mut SaveGame, work: &ItemWork, quality: u8) {
        let before = self.0.get(work.item()).map(|old| old.best);
        let best = before.map_or(quality, |before| before.max(quality));
        let new = Quality { last: quality, best, best_before: before };
        self.0.insert(work.item().into(), new);
        save::store_exercises(save, self);
        remove_work(save, work);
    }
}

pub fn is_exercise(work: &ItemWork) -> bool {
    catalog().exercise(work.item()).is_some()
}

pub fn remove_work(save: &mut SaveGame, work: &ItemWork) {
    save.remove_part(&save::old_work_name(work));
    save::close_work(save);
}

/// The feedback of a finished exercise, with the numbers of the marks on the leather.
pub fn result(work: &ItemWork, results: &Results) -> ExerciseResult {
    let feedback = work.feedback();
    let change = |f: &Finding| ChangeView { text: f.text.clone(), change: f.change.to_string() };
    ExerciseResult {
        good: feedback.best().map(|f| f.text.clone()),
        good_is_marked: feedback.best().is_some_and(|f| !f.marks.is_empty()),
        changes: feedback.first_changes().iter().map(change).collect(),
        best_before: results.0.get(work.item()).and_then(|quality| quality.best_before),
    }
}

/// The picture is the main tool.
fn fill(cutouts: Res<Cutouts>, mut view: ResMut<Exercises>) {
    let all = catalog().exercises.iter().filter_map(|exercise| {
        let job = catalog().job(&exercise.item.id, LEATHER).ok()?;
        let step = job.steps().find(|step| exercise.practise.contains(&step.id))?;
        let tool = step.tools.first().and_then(|tool| cutouts.tools.get(tool));
        Some(ExerciseView {
            id: exercise.item.id.clone(),
            name: exercise.item.name.clone(),
            goal: exercise.goal.clone(),
            picture: tool.map(|cutout| cutout.image.clone()),
            best: None,
        })
    });
    view.0 = all.collect();
}

fn show_best(results: Res<Results>, mut view: ResMut<Exercises>) {
    for exercise in &mut view.0 {
        exercise.best = results.0.get(&exercise.id).map(|quality| quality.best);
    }
}
