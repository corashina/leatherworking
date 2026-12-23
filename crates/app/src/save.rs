//! Reads and writes the parts of the save that `app` owns. `shop` puts them into the browser.
//!
//! | Part | Content |
//! |---|---|
//! | `bench` | The name of the part with the open work. It does not exist when the bench is closed |
//! | `bench/<item>/<leather>` | Work that is not finished |
//! | `shelf` | The list of finished items |
//! | `shelf/<id>` | The records of a finished item |
//! | `settings`, `character` | Settings and the look of the character |
//! | `exercises` | The quality of each exercise. An open exercise is in `bench/<id>/veg_tan` |
//! | `levels` | The stars and the best quality of each level. See `levels` |
//! | `bench_grade` | The leather grade that the player selected for the item on the bench |
//! | `damaged/<part>/<n>` | A text that the game could not read |
//!
//! With the shop, the open work is in `work` or `practice`, and a finished item is in `item/<id>`.
//! Then the list of the shop replaces `shelf`. The game moves the old items to it.

use bevy::prelude::*;
use character::{Look, PlayerLook};
use craft::ItemWork;
use craft::ecs::Bench;
use game_ui::view::{Choice, Notice};
use game_ui::{Place, Screens, Settings};
use serde::{Deserialize, Serialize};
use shop::ecs::{OTHER_TAB, Save, SaveOutput, SaveState};
use shop::{Grade, Mode, SaveGame, work_part};

use crate::exercises::{Results, is_exercise};
use crate::flow::FlowSet;
use crate::levels::{Progress, old_items};
use crate::trade::Trade;
use crate::views::{ITEMS, LEATHERS};

const OPEN: &str = "bench";
const SHELF: &str = "shelf";
const GRADE: &str = "bench_grade";
const SETTINGS: &str = "settings";
const CHARACTER: &str = "character";
const EXERCISES: &str = "exercises";
const LEVELS: &str = "levels";

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (load.before(FlowSet::Act), store_look.after(load), show_problem.after(load)),
        );
    }
}

/// The finished items, oldest first.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Made(pub Vec<MadeItem>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MadeItem {
    pub id: u32,
    pub item: String,
    pub leather: String,
    pub quality: u8,
}

impl Made {
    /// Moves the work from the bench to the shelf.
    pub fn add(&mut self, save: &mut SaveGame, work: &ItemWork, quality: u8) {
        // A damaged list can have fewer items than the save. Do not replace their records.
        let id = (1..).find(|id| save.part(&made_name(*id)).is_none()).unwrap_or(u32::MAX);
        let (item, leather) = (work.item().to_string(), work.leather().to_string());
        save.set_part(&made_name(id), work.to_text());
        self.0.push(MadeItem { id, item, leather, quality });
        save.set_part(SHELF, to_json(self));
        save.remove_part(&work_name(work.item(), work.leather()));
        close_work(save);
    }
}

fn made_name(id: impl std::fmt::Display) -> String {
    format!("{SHELF}/{id}")
}

/// The part for unfinished work in the version without a shop.
pub fn old_work_name(work: &ItemWork) -> String {
    work_name(work.item(), work.leather())
}

pub fn remove_made(save: &mut SaveGame, id: u32) {
    save.remove_part(&made_name(id));
}

fn work_name(item: &str, leather: &str) -> String {
    format!("{OPEN}/{item}/{leather}")
}

fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("the saved types have only simple values")
}

fn from_json<T: for<'a> Deserialize<'a>>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// `name` is the part for this work. See `Trade::work_name`.
pub fn store_work(save: &mut SaveGame, name: &str, work: &ItemWork) {
    save.set_part(name, work.to_text());
}

/// Saves the work. After a restart, the game opens the bench with it.
pub fn open_work(save: &mut SaveGame, name: &str, work: &ItemWork) {
    store_work(save, name, work);
    save.set_part(OPEN, name.into());
}

pub fn store_grade(save: &mut SaveGame, grade: Option<Grade>) {
    save.set_part(GRADE, to_json(&grade));
}

pub fn read_grade(save: &SaveGame) -> Option<Grade> {
    save.part(GRADE).and_then(|text| from_json(text).ok()).flatten()
}

/// The player starts this work again from the beginning.
pub fn remove_work(save: &mut SaveGame, name: &str) {
    save.remove_part(name);
    close_work(save);
}

/// The work stays in the save, but a restart does not open the bench.
pub fn close_work(save: &mut SaveGame) {
    save.remove_part(OPEN);
}

pub fn store_settings(save: &mut SaveGame, settings: &Settings) {
    save.set_part(SETTINGS, to_json(settings));
}

pub fn store_exercises(save: &mut SaveGame, results: &Results) {
    save.set_part(EXERCISES, to_json(results));
}

pub fn store_levels(save: &mut SaveGame, progress: &Progress) {
    save.set_part(LEVELS, to_json(progress));
}

/// All work that the player can continue. The shop has one item on the bench. This does not change
/// the save.
pub fn unfinished(save: &SaveGame, with_shop: bool) -> Vec<ItemWork> {
    let names = ITEMS.iter().flat_map(|item| LEATHERS.iter().map(|l| work_name(item, l)));
    let parts: Vec<_> =
        if with_shop { vec![work_part(Mode::Shop).to_string()] } else { names.collect() };
    parts.into_iter().filter_map(|name| ItemWork::from_text(save.part(&name)?).ok()).collect()
}

/// `None` when there is no work that the player can continue.
pub fn read_work(
    save: &mut SaveGame,
    item: &str,
    leather: &str,
    notice: &mut Notice,
) -> Option<ItemWork> {
    read_part(save, &work_name(item, leather), notice, ItemWork::from_text)
}

/// The unfinished work of a job in the shop. It is never another item, because a new job removes
/// the work of the job before it.
pub fn read_job(save: &mut SaveGame, mode: Mode, notice: &mut Notice) -> Option<ItemWork> {
    read_part(save, work_part(mode), notice, ItemWork::from_text)
}

/// The error is a line for the player.
pub fn read_made(save: &SaveGame, id: &str) -> Result<ItemWork, String> {
    ItemWork::from_text(save.part(&made_name(id)).ok_or("This item is not in the save.")?)
}

/// `None` when the part does not exist or is damaged. A damaged text gets a different name,
/// so the game does not write over it.
fn read_part<T>(
    save: &mut SaveGame,
    name: &str,
    notice: &mut Notice,
    read: impl FnOnce(&str) -> Result<T, String>,
) -> Option<T> {
    let text = save.part(name)?.to_string();
    match read(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            warn!("the saved part {name} is damaged: {error}");
            let kept = (1..).map(|n| format!("damaged/{name}/{n}"));
            let free = kept.into_iter().find(|kept| save.part(kept).is_none())?;
            save.set_part(&free, text);
            save.remove_part(name);
            let line = "The game cannot read a part of your save. The part stays in the save file.";
            notice.0 = Some(format!("{line} {error}"));
            None
        }
    }
}

/// Reads all parts after the start, an import or a new game.
#[expect(clippy::too_many_arguments, reason = "each part of the save fills a different resource")]
fn load(
    mut outputs: MessageReader<SaveOutput>,
    mut commands: Commands,
    mut save: ResMut<Save>,
    mut screens: ResMut<Screens>,
    mut notice: ResMut<Notice>,
    mut made: ResMut<Made>,
    mut settings: ResMut<Settings>,
    mut look: ResMut<PlayerLook>,
    mut exercises: ResMut<Results>,
    mut progress: ResMut<Progress>,
    mut choice: ResMut<Choice>,
    mut trade: Trade,
) {
    let mut loaded = false;
    for output in outputs.read() {
        match output {
            SaveOutput::Loaded => loaded = true,
            SaveOutput::ImportFailed(reason) => notice.0 = Some(reason.clone()),
            SaveOutput::Exported => {}
        }
    }
    if !loaded {
        return;
    }
    // The first screen selects a level before the browser gives the save. That level can be wrong.
    choice.set_if_neq(Choice::default());
    // A line about the old game, for example about a file that was not a save, is not correct now.
    notice.set_if_neq(Notice::default());
    let save = &mut save.0;
    match read_part(save, SETTINGS, &mut notice, from_json::<Settings>) {
        Some(saved) => drop(settings.set_if_neq(saved.repaired())),
        // A new game keeps the settings.
        None => store_settings(save, &settings),
    }
    let saved = read_part(save, CHARACTER, &mut notice, from_json::<Look>);
    look.set_if_neq(PlayerLook(saved.unwrap_or_default()));
    *made = read_part(save, SHELF, &mut notice, from_json).unwrap_or_default();
    *exercises = read_part(save, EXERCISES, &mut notice, from_json).unwrap_or_default();

    if trade.is_open() && !made.0.is_empty() {
        trade.take_old_items(save, &mut made);
        save.set_part(SHELF, to_json(&*made));
    }
    let mut reached: Progress = read_part(save, LEVELS, &mut notice, from_json).unwrap_or_default();
    reached.add_old_items(old_items(&made, save));
    *progress = reached;

    let open = save.part(OPEN).map(str::to_string);
    let work = open.and_then(|name| {
        let work = read_part(save, &name, &mut notice, ItemWork::from_text)?;
        (!trade.is_open() || is_exercise(&work) || trade.load(save, &name, &work)).then_some(work)
    });
    match work {
        Some(work) => {
            commands.insert_resource(Bench(work));
            screens.go(Place::Bench);
        }
        None => {
            close_work(save);
            trade.close(save);
            commands.remove_resource::<Bench>();
            screens.go(Place::Choose);
        }
    }
}

fn store_look(look: Res<PlayerLook>, mut save: ResMut<Save>) {
    if look.is_changed() && !look.is_added() {
        save.0.set_part(CHARACTER, to_json(&look.0));
    }
}

/// Tells the player when the browser cannot read or write the save.
fn show_problem(
    state: Res<SaveState>,
    mut notice: ResMut<Notice>,
    mut shown: Local<Option<String>>,
) {
    let line = match &*state {
        SaveState::Loading | SaveState::Ready => None,
        SaveState::CannotLoad(reason) => Some(format!(
            "The game cannot read your save. It stays in the browser. \
             Nothing new is saved until you start a new game in Settings. {reason}"
        )),
        SaveState::CannotSave(reason) if reason == OTHER_TAB => Some(
            "The game is also open in a different tab, so this tab cannot save your work. \
             Close the other tab, then load this page again."
                .into(),
        ),
        SaveState::CannotSave(reason) => {
            Some(format!("The last change is not saved. The game tries again. {reason}"))
        }
    };
    // A failed write repeats, but the player closes the line only once.
    if *shown == line {
        return;
    }
    if line.is_some() || notice.0 == *shown {
        notice.0.clone_from(&line);
    }
    *shown = line;
}
