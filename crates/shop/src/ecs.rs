//! The shop in Bevy: `app` adds `ShopPlugin`, the screens send `ShopInput` and `SaveInput`.
//!
//! In the browser, the plugin loads the save at the start and writes each change immediately.
//! On the desktop, the game is only in memory.

use bevy::prelude::*;

use crate::catalog::Catalog;
use crate::save::{SaveError, SaveGame};
use crate::state::{ShopAction, ShopError, ShopEvent};

/// The error of `save.js` when a different tab wrote a newer save. A new try does not help.
pub const OTHER_TAB: &str = "The game is open in a different tab.";

pub const EXPORT_NAME: &str = "leatherworking-save.json";

/// Prices and facts. They do not change while the game runs.
#[derive(Resource)]
pub struct ShopCatalog(pub Catalog);

/// The game of the player. Read `shop()` and use `set_part` here.
/// Use `ShopInput` for an action, so that sounds and screens get the event.
#[derive(Resource)]
pub struct Save(pub SaveGame);

#[derive(Message, Clone, Debug)]
pub struct ShopInput(pub ShopAction);

/// The result of each `ShopInput`, in the same order.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct ShopOutput(pub Result<ShopEvent, ShopError>);

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveInput {
    /// Gives the player a save file.
    Export,
    /// The player selects a file. It replaces the current game, so ask the player first.
    Import,
    /// Starts again. The current game is lost, so ask the player first.
    NewGame,
}

#[derive(Message, Clone, Debug, PartialEq)]
pub enum SaveOutput {
    /// A different game is in `Save` now. Read all parts again.
    Loaded,
    Exported,
    ImportFailed(String),
}

/// Shop actions work only in `Ready`. The other states need a message on the screen.
#[derive(Resource, Clone, Debug, PartialEq)]
pub enum SaveState {
    Loading,
    Ready,
    /// The save in the browser cannot be read. It stays there until the player starts a new game.
    CannotLoad(String),
    /// The game works, but the last change is not in the browser.
    CannotSave(String),
}

#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ShopSet {
    /// Puts each `ShopInput` into the `Save`. It is in `Update`.
    Act,
}

/// `seed` sets the places of the flaws in a new game.
pub struct ShopPlugin {
    pub catalog: Catalog,
    pub seed: u64,
}

#[derive(Resource)]
struct Seed(u64);

impl Plugin for ShopPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ShopCatalog(self.catalog.clone()))
            .insert_resource(Save(SaveGame::new(&self.catalog, self.seed)))
            .insert_resource(Seed(self.seed))
            .insert_resource(SaveState::Loading)
            .init_resource::<storage::Storage>()
            .add_message::<ShopInput>()
            .add_message::<ShopOutput>()
            .add_message::<SaveInput>()
            .add_message::<SaveOutput>()
            .add_systems(Startup, storage::start_load)
            .add_systems(PreUpdate, storage::receive)
            .add_systems(Update, (save_input, act).chain().in_set(ShopSet::Act))
            .add_systems(Last, storage::send);
    }
}

fn act(
    mut inputs: MessageReader<ShopInput>,
    mut outputs: MessageWriter<ShopOutput>,
    catalog: Res<ShopCatalog>,
    state: Res<SaveState>,
    mut save: ResMut<Save>,
) {
    if matches!(*state, SaveState::Loading | SaveState::CannotLoad(_)) {
        inputs.clear();
        return;
    }
    for ShopInput(action) in inputs.read() {
        let result = save.bypass_change_detection().0.act(&catalog.0, action.clone());
        if result.is_ok() {
            save.set_changed();
        }
        outputs.write(ShopOutput(result));
    }
}

fn save_input(
    mut inputs: MessageReader<SaveInput>,
    mut outputs: MessageWriter<SaveOutput>,
    catalog: Res<ShopCatalog>,
    storage: Res<storage::Storage>,
    mut seed: ResMut<Seed>,
    mut save: ResMut<Save>,
    mut state: ResMut<SaveState>,
) {
    for input in inputs.read() {
        match input {
            _ if *state == SaveState::Loading => {}
            // The game in memory is not the game of the player then.
            SaveInput::Export if matches!(*state, SaveState::CannotLoad(_)) => {}
            SaveInput::Export => {
                storage::download(&save.0);
                outputs.write(SaveOutput::Exported);
            }
            SaveInput::Import => storage::pick(&storage),
            SaveInput::NewGame => {
                seed.0 = seed.0.wrapping_add(1);
                save.0 = SaveGame::new(&catalog.0, seed.0);
                *state = SaveState::Ready;
                outputs.write(SaveOutput::Loaded);
            }
        }
    }
}

/// What the browser tells the game.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum Reply {
    /// `None` when there is no save.
    Loaded(Result<Option<SaveGame>, String>),
    Written(Result<(), String>),
    Picked(Result<SaveGame, String>),
}

/// Puts one reply into the game.
fn apply_reply(
    reply: Reply,
    save: &mut Save,
    state: &mut SaveState,
    outputs: &mut MessageWriter<SaveOutput>,
) {
    match reply {
        Reply::Loaded(Ok(loaded)) => {
            if let Some(loaded) = loaded {
                save.0 = loaded;
            }
            *state = SaveState::Ready;
            outputs.write(SaveOutput::Loaded);
        }
        Reply::Loaded(Err(error)) => *state = SaveState::CannotLoad(error),
        Reply::Written(Ok(())) => {
            if matches!(state, SaveState::CannotSave(_)) {
                *state = SaveState::Ready;
            }
        }
        Reply::Written(Err(error)) => {
            save.0.save_all_again();
            *state = SaveState::CannotSave(error);
        }
        Reply::Picked(Ok(picked)) => {
            save.0 = picked;
            *state = SaveState::Ready;
            outputs.write(SaveOutput::Loaded);
        }
        Reply::Picked(Err(error)) => {
            outputs.write(SaveOutput::ImportFailed(error));
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn read_file(catalog: &Catalog, text: &str) -> Reply {
    Reply::Picked(SaveGame::import(catalog, text).map_err(|error: SaveError| error.to_string()))
}

#[cfg(target_arch = "wasm32")]
mod storage {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use wasm_bindgen_futures::spawn_local;

    use super::*;
    use crate::web::{self, Revision};

    /// After a failed write, the next try is not immediate.
    const RETRY: Duration = Duration::from_secs(5);

    #[derive(Resource, Clone)]
    pub struct Storage {
        catalog: Arc<Catalog>,
        shared: Arc<Mutex<Shared>>,
    }

    #[derive(Default)]
    struct Shared {
        replies: Vec<Reply>,
        revision: Revision,
        /// Only one write runs at a time, so the order of the writes is correct.
        writing: bool,
        failed: bool,
        wait: Timer,
    }

    impl FromWorld for Storage {
        fn from_world(world: &mut World) -> Self {
            let catalog = Arc::new(world.resource::<ShopCatalog>().0.clone());
            Self { catalog, shared: default() }
        }
    }

    impl Storage {
        fn with<T>(&self, change: impl FnOnce(&mut Shared) -> T) -> T {
            change(&mut self.shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
        }
    }

    pub fn start_load(storage: Res<Storage>) {
        let storage = storage.clone();
        spawn_local(async move {
            let loaded = match web::load().await {
                Ok((revision, entries)) => {
                    storage.with(|s| s.revision = revision);
                    SaveGame::from_storage(&storage.catalog, entries).map_err(|e| e.to_string())
                }
                Err(error) => Err(error),
            };
            storage.with(|s| s.replies.push(Reply::Loaded(loaded)));
        });
    }

    pub fn receive(
        storage: Res<Storage>,
        mut save: ResMut<Save>,
        mut state: ResMut<SaveState>,
        mut outputs: MessageWriter<SaveOutput>,
    ) {
        for reply in storage.with(|s| std::mem::take(&mut s.replies)) {
            apply_reply(reply, &mut save, &mut state, &mut outputs);
        }
    }

    pub fn send(
        time: Res<Time<Real>>,
        storage: Res<Storage>,
        state: Res<SaveState>,
        mut save: ResMut<Save>,
    ) {
        if matches!(*state, SaveState::Loading | SaveState::CannotLoad(_)) {
            return;
        }
        let busy = storage.with(|s| {
            s.wait.tick(time.delta());
            s.writing || (s.failed && !s.wait.is_finished())
        });
        if busy {
            return;
        }
        let Some(changes) = save.bypass_change_detection().0.take_changes() else { return };
        let revision = storage.with(|s| {
            s.writing = true;
            s.revision
        });
        let storage = storage.clone();
        spawn_local(async move {
            let result = web::write(revision, changes).await;
            storage.with(|s| {
                s.writing = false;
                s.failed = result.is_err();
                s.wait = Timer::new(RETRY, TimerMode::Once);
                s.replies.push(Reply::Written(result.map(|next| s.revision = next)));
            });
        });
    }

    pub fn download(save: &SaveGame) {
        web::download(EXPORT_NAME, &save.export());
    }

    pub fn pick(storage: &Storage) {
        let storage = storage.clone();
        spawn_local(async move {
            let reply = match web::pick_file().await {
                Ok(None) => return,
                Ok(Some(text)) => read_file(&storage.catalog, &text),
                Err(error) => Reply::Picked(Err(error)),
            };
            storage.with(|s| s.replies.push(reply));
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    use super::*;

    #[derive(Resource, Default)]
    pub struct Storage;

    pub fn start_load() {}

    pub fn receive(
        mut save: ResMut<Save>,
        mut state: ResMut<SaveState>,
        mut outputs: MessageWriter<SaveOutput>,
    ) {
        if *state == SaveState::Loading {
            apply_reply(Reply::Loaded(Ok(None)), &mut save, &mut state, &mut outputs);
        }
    }

    pub fn send() {}

    pub fn download(_: &SaveGame) {}

    pub fn pick(_: &Storage) {}
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{Facts, Mode, Prices};

    fn shop_app() -> App {
        let facts = Facts::from_data(leather_data::catalog());
        let catalog = Catalog::new(Prices::built_in(), facts).unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ShopPlugin { catalog, seed: 1 }));
        app
    }

    fn outputs<M: Message>(app: &mut App) -> Vec<M> {
        app.world_mut().resource_mut::<Messages<M>>().drain().collect()
    }

    fn reply(app: &mut App, reply: Reply) {
        fn put(
            In(reply): In<Reply>,
            mut save: ResMut<Save>,
            mut state: ResMut<SaveState>,
            mut out: MessageWriter<SaveOutput>,
        ) {
            apply_reply(reply, &mut save, &mut state, &mut out);
        }
        app.world_mut().run_system_once_with(put, reply).unwrap();
    }

    #[test]
    fn an_action_gives_an_event_or_an_error() {
        let mut app = shop_app();
        app.update();
        assert_eq!(*app.world().resource::<SaveState>(), SaveState::Ready);
        assert_eq!(outputs::<SaveOutput>(&mut app), [SaveOutput::Loaded]);
        let free = ShopAction::NewFreeSheet { mode: Mode::Shop };
        app.world_mut().write_message(ShopInput(free));
        app.world_mut().write_message(ShopInput(ShopAction::Sell { made: 5 }));
        app.update();
        let results = outputs::<ShopOutput>(&mut app);
        assert!(matches!(results[0].0, Ok(ShopEvent::NewFreeSheet { .. })));
        assert_eq!(results[1].0, Err(ShopError::NoItem));
    }

    #[test]
    fn a_save_that_cannot_be_read_stops_the_shop_until_a_new_game() {
        let mut app = shop_app();
        reply(&mut app, Reply::Loaded(Err("damaged".into())));
        let before = app.world().resource::<Save>().0.clone();
        let free = ShopInput(ShopAction::NewFreeSheet { mode: Mode::Shop });
        app.world_mut().write_message(free.clone());
        app.update();
        assert_eq!(*app.world().resource::<SaveState>(), SaveState::CannotLoad("damaged".into()));
        assert_eq!(app.world().resource::<Save>().0, before);
        assert!(outputs::<ShopOutput>(&mut app).is_empty());

        app.world_mut().write_message(SaveInput::NewGame);
        app.world_mut().write_message(free);
        app.update();
        assert_eq!(*app.world().resource::<SaveState>(), SaveState::Ready);
        assert_eq!(outputs::<ShopOutput>(&mut app).len(), 1);
    }

    #[test]
    fn a_bad_import_keeps_the_game() {
        let mut app = shop_app();
        app.update();
        outputs::<SaveOutput>(&mut app);
        let before = app.world().resource::<Save>().0.clone();
        let bad = read_file(&app.world().resource::<ShopCatalog>().0, "not a save");
        reply(&mut app, bad);
        assert_eq!(app.world().resource::<Save>().0, before);
        assert!(matches!(outputs::<SaveOutput>(&mut app)[..], [SaveOutput::ImportFailed(_)]));
        let good = read_file(&app.world().resource::<ShopCatalog>().0, &before.export());
        reply(&mut app, good);
        assert_eq!(outputs::<SaveOutput>(&mut app), [SaveOutput::Loaded]);
    }

    #[test]
    fn a_failed_write_sends_the_full_game_again() {
        let mut app = shop_app();
        app.update();
        app.world_mut().resource_mut::<Save>().0.take_changes();
        reply(&mut app, Reply::Written(Err("disk full".into())));
        assert_eq!(*app.world().resource::<SaveState>(), SaveState::CannotSave("disk full".into()));
        let mut save = app.world_mut().resource_mut::<Save>();
        assert!(save.0.take_changes().unwrap().clear);
        reply(&mut app, Reply::Written(Ok(())));
        assert_eq!(*app.world().resource::<SaveState>(), SaveState::Ready);
    }
}
