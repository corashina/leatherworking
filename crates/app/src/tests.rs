//! Plays the full game with its real plugins, but without a window or a graphics card.

mod auto;
mod exercises;
mod free;
mod goals;
mod guide;
mod leather;
mod orders;
mod plan;
mod progress;
mod quick;
mod rewards;
mod rush;
mod score;
mod trade;
mod wear;

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::winit::WinitPlugin;
use character::PlayerLook;
use craft::ecs::{Bench, CraftInput, CraftOutput};
use craft::robot::Player;
use craft::{Gesture, ItemWork};
use game_ui::action::DesignChange;
use game_ui::view::{Catalog, Choice, HelpView, Notice, ResultView, Shelf, Stages, StepView};
use game_ui::{Place, Screens, Settings, UiAction};
use leather_data::ColorUse;
use shop::SaveGame;
use shop::ecs::{Save, SaveInput, SaveOutput, SaveState, ShopCatalog};

use crate::GamePlugin;
use crate::test_hook::{Command, Robot};
use crate::views::Scores;

/// How often `Bench` changed.
#[derive(Resource, Default)]
struct Changes(usize);

/// Each result of a gesture.
#[derive(Resource, Default)]
struct Outputs(Vec<CraftOutput>);

fn game() -> App {
    game_with(|_| {})
}

/// These stages are open before the first load of the save.
fn game_with(open: fn(&mut Stages)) -> App {
    let mut app = App::new();
    let no_graphics = RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            backends: None,
            ..default()
        })),
        ..default()
    };
    let plugins =
        DefaultPlugins.set(no_graphics).disable::<WinitPlugin>().disable::<bevy::log::LogPlugin>();
    app.add_plugins(plugins)
        .add_plugins(GamePlugin)
        .init_resource::<Changes>()
        .init_resource::<Outputs>()
        .add_systems(
            Last,
            |bench: Option<Res<Bench>>,
             mut changes: ResMut<Changes>,
             mut new: MessageReader<CraftOutput>,
             mut outputs: ResMut<Outputs>| {
                changes.0 += usize::from(bench.is_some_and(|b| b.is_changed()));
                outputs.0.extend(new.read().cloned());
            },
        );
    open(&mut app.world_mut().resource_mut::<Stages>());
    app.finish();
    app.cleanup();
    settle(&mut app);
    app
}

fn settle(app: &mut App) {
    for _ in 0..3 {
        app.update();
    }
}

fn command(app: &mut App, command: Command) {
    app.world_mut().write_message(command);
    app.update();
    let mut frames = 0;
    while app.world().resource::<Robot>().is_busy() {
        app.update();
        frames += 1;
        assert!(frames < 5000, "the robot does not stop");
    }
    settle(app);
}

fn start(app: &mut App, item: &str, leather: &str) {
    command(app, Command::Start { item: item.into(), leather: leather.into() });
}

fn play_to(app: &mut App, step: &str) {
    command(app, Command::Play { until: Some(step.into()), player: Player::PERFECT });
}

fn act(app: &mut App, action: UiAction) {
    app.world_mut().write_message(action);
    settle(app);
}

fn go(app: &mut App, place: Place) {
    app.world_mut().resource_mut::<Screens>().go(place);
    settle(app);
}

fn send(app: &mut App, gesture: Gesture) {
    app.world_mut().write_message(CraftInput(gesture));
    app.update();
}

fn place(app: &App) -> Place {
    app.world().resource::<Screens>().place()
}

fn work(app: &App) -> &ItemWork {
    &app.world().resource::<Bench>().0
}

fn step(app: &App) -> &str {
    work(app).step().map_or("done", |s| &s.id)
}

fn save(app: &App) -> &SaveGame {
    &app.world().resource::<Save>().0
}

fn notice(app: &App) -> &str {
    app.world().resource::<Notice>().0.as_deref().unwrap_or_default()
}

/// Starts the game again with the text that the save file has now.
fn restart(old: App) -> App {
    let text = save(&old).export();
    drop(old);
    load(&text)
}

fn load(text: &str) -> App {
    let mut app = game();
    let new = SaveGame::import(&app.world().resource::<ShopCatalog>().0, text).unwrap();
    app.world_mut().resource_mut::<Save>().0 = new;
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    app
}

#[test]
fn the_robot_makes_each_item_and_the_shelf_stays_after_a_restart() {
    let mut app = game();
    assert_eq!(place(&app), Place::Choose);
    for (n, (item, leather)) in
        [("key_fob", "veg_tan"), ("card_holder", "carpincho"), ("folding_wallet", "pull_up")]
            .into_iter()
            .enumerate()
    {
        start(&mut app, item, leather);
        assert_eq!(place(&app), Place::Bench);
        assert_eq!((work(&app).item(), work(&app).leather()), (item, leather));
        play_to(&mut app, "end");
        assert_eq!(place(&app), Place::Result, "{item}");
        let result = app.world().resource::<ResultView>();
        assert!(result.quality >= 95, "{item}: {}", result.quality);
        assert!(result.price.is_none() && !result.parts.is_empty());
        act(&mut app, UiAction::PutOnShelf);
        go(&mut app, Place::Shelf);
        assert!(!app.world().contains_resource::<Bench>());
        assert_eq!(app.world().resource::<Shelf>().items.len(), n + 1);
    }
    assert_eq!(notice(&app), "");
    let app = restart(app);
    assert_eq!(place(&app), Place::Choose, "no item is on the bench");
    let names: Vec<_> =
        app.world().resource::<Shelf>().items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["Folding wallet", "Card holder", "Key fob"]);
}

#[test]
fn work_continues_at_the_same_place_after_a_restart() {
    let mut app = game();
    start(&mut app, "folding_wallet", "veg_tan");
    play_to(&mut app, "stitch_rim");
    for tension in [1.0, 0.9, 1.1] {
        send(&mut app, Gesture::Pull { tension });
    }
    let before = work(&app).clone();
    assert!(before.progress() > 0.0 && before.progress() < 1.0);
    let mut app = restart(app);
    assert_eq!(place(&app), Place::Bench);
    assert!(*work(&app) == before, "the work is the same");
    assert_eq!(app.world().resource::<StepView>().name, "Stitch");
    play_to(&mut app, "end");
    assert_eq!(place(&app), Place::Result);
    assert_eq!(app.world().resource::<Shelf>().items.len(), 1);
}

#[test]
fn a_stroke_is_saved_when_the_tool_goes_up() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "mark");
    let saved = |app: &App| save(app).part("bench/key_fob/veg_tan").unwrap().to_string();
    let before = saved(&app);
    let gestures = craft::robot::gestures(work(&app), &Player::PERFECT);
    for gesture in gestures.into_iter().take(20) {
        send(&mut app, gesture);
    }
    assert_eq!(saved(&app), before, "the stroke is not complete");
    send(&mut app, Gesture::Lift);
    assert_eq!(saved(&app), work(&app).to_text());
    assert_ne!(saved(&app), before);
}

#[test]
fn the_work_stays_when_the_player_leaves() {
    let mut app = game();
    start(&mut app, "card_holder", "pull_up");
    play_to(&mut app, "cut");
    let before = work(&app).clone();
    go(&mut app, Place::Choose);
    assert!(!app.world().contains_resource::<Bench>());
    // Work on a different item does not remove it.
    start(&mut app, "key_fob", "veg_tan");
    assert_eq!(step(&app), "choose");
    go(&mut app, Place::Choose);
    let mut app = restart(app);
    assert_eq!(place(&app), Place::Choose, "the bench was closed");
    start(&mut app, "card_holder", "pull_up");
    assert!(*work(&app) == before, "the work is the same");
}

#[test]
fn each_gesture_gives_one_result_and_only_real_changes_count() {
    let mut app = game();
    send(&mut app, Gesture::NextStep);
    assert_eq!(app.world().resource::<Outputs>().0.len(), 1, "also without an item");
    start(&mut app, "key_fob", "veg_tan");
    app.world_mut().resource_mut::<Outputs>().0.clear();
    app.world_mut().resource_mut::<Changes>().0 = 0;
    for gesture in [Gesture::NextStep, Gesture::Skip, Gesture::Back, Gesture::Lift] {
        send(&mut app, gesture);
    }
    send(&mut app, Gesture::Pull { tension: f32::NAN });
    assert_eq!(app.world().resource::<Outputs>().0.len(), 5);
    assert_eq!(app.world().resource::<Changes>().0, 0);
    command(&mut app, Command::Play { until: None, player: Player::PERFECT });
    assert_eq!(app.world().resource::<Changes>().0, 1, "the robot places all patterns at once");
}

#[test]
fn the_player_can_change_the_letters_until_the_first_one_is_on_the_leather() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    assert_eq!(app.world().resource::<StepView>().letters, None);
    let until = Some("stamp".into());
    command(&mut app, Command::Play { until, player: Player::PERFECT });
    let letters = |app: &App| app.world().resource::<StepView>().letters.clone();
    assert_eq!(letters(&app).as_deref(), Some("AB"));
    let set = |app: &mut App, initials: &str| {
        let settings = Settings { initials: initials.into(), ..default() };
        app.insert_resource(settings.clone());
        act(app, UiAction::ChangeSettings(settings));
        app.update();
    };
    set(&mut app, "KM");
    assert_eq!(letters(&app).as_deref(), Some("KM"));
    let hit = craft::robot::gestures(&app.world().resource::<Bench>().0, &Player::PERFECT);
    send(&mut app, hit[0].clone());
    set(&mut app, "XY");
    assert_eq!(app.world().resource::<Bench>().0.initials(), "KM");
    assert_eq!(letters(&app), None);
}

#[test]
fn the_buttons_of_the_bench_change_the_step() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    let view = app.world().resource::<StepView>();
    assert!(!view.can_go_next && !view.can_go_back && !view.can_skip);
    act(&mut app, UiAction::NextStep);
    assert!(app.world().resource::<StepView>().note.is_some(), "the step is not complete");
    assert!(app.world().resource::<StepView>().task.contains("pattern"), "it says what to do");
    command(&mut app, Command::Play { until: None, player: Player::PERFECT });
    let view = app.world().resource::<StepView>();
    assert!(view.can_go_next && view.note.is_none());
    assert_eq!(view.number, 1);
    act(&mut app, UiAction::NextStep);
    assert_eq!(step(&app), "mark");
    assert_eq!(app.world().resource::<StepView>().number, 2);
    assert!(app.world().resource::<Scores>().parts.surface.is_some());
    act(&mut app, UiAction::StepBack);
    assert_eq!(step(&app), "choose");
    assert!(app.world().resource::<Scores>().parts.surface.is_none());
    play_to(&mut app, "stamp");
    assert!(app.world().resource::<StepView>().can_skip);
    act(&mut app, UiAction::SkipStep);
    assert_eq!(step(&app), "dye");
    assert!(!app.world().resource::<HelpView>().what.is_empty());
}

#[test]
fn the_player_selects_the_colours() {
    let mut app = game();
    start(&mut app, "dog_collar", "veg_tan");
    assert!(app.world().resource::<StepView>().colors.colors.is_empty());
    for (at, id) in [("dye", "blue"), ("stitch_keeper", "red"), ("buckle", "copper")] {
        play_to(&mut app, at);
        assert_eq!(step(&app), at);
        act(&mut app, UiAction::SelectColor("gold".into()));
        act(&mut app, UiAction::SelectColor(id.into()));
        assert_eq!(app.world().resource::<StepView>().colors.selected, id);
        command(&mut app, Command::Play { until: None, player: Player::PERFECT });
        assert!(app.world().resource::<StepView>().colors.colors.is_empty(), "the work started");
    }
    let colors = |work: &ItemWork| ColorUse::ALL.map(|what| work.color(what));
    assert_eq!(colors(work(&app)), [Some("blue"), Some("red"), None, Some("copper")]);
}

#[test]
fn the_player_selects_a_design_and_changes_it() {
    let mut app = game();
    start(&mut app, "notebook_cover", "veg_tan");
    play_to(&mut app, "decorate");
    let choice = |app: &App| app.world().resource::<StepView>().designs.clone();
    let first = choice(&app);
    assert_eq!((first.designs.len(), first.selected), (leather_data::DESIGNS.len(), None));
    assert!(first.designs.iter().all(|d| !d.name.is_empty()));
    assert!(!first.can_turn && !app.world().resource::<StepView>().can_go_next);
    act(&mut app, UiAction::SelectDesign("house".into()));
    act(&mut app, UiAction::ChangeDesign(DesignChange::Larger));
    assert_eq!(choice(&app).selected, None);

    act(&mut app, UiAction::SelectDesign("star".into()));
    let selected = choice(&app);
    assert_eq!(selected.selected.as_deref(), Some("star"));
    assert!(selected.can_be_smaller && !selected.can_be_larger && selected.can_turn);
    act(&mut app, UiAction::ChangeDesign(DesignChange::Smaller));
    act(&mut app, UiAction::ChangeDesign(DesignChange::TurnRight));
    assert!(choice(&app).can_be_larger);
    // A new design keeps the size and the turn, but a pattern does not turn.
    act(&mut app, UiAction::SelectDesign("heart".into()));
    let craft::Target::Design { laid: Some((id, laid)), .. } = work(&app).target() else {
        panic!()
    };
    assert_eq!((id.as_str(), laid.turn_deg), ("heart", 345.0));
    assert!(laid.scale < 1.0);
    act(&mut app, UiAction::SelectDesign("basket".into()));
    assert!(!choice(&app).can_turn);
    assert!(app.world().resource::<StepView>().can_skip);
    act(&mut app, UiAction::NextStep);
    assert_eq!(step(&app), "decorate");
    assert!(!app.world().resource::<StepView>().can_skip, "the design is on the leather");
    play_to(&mut app, "dye");
    assert_eq!(work(&app).decorations(), ["basket"]);
    assert!(choice(&app).designs.is_empty());
}

#[test]
fn the_robot_does_not_play_to_a_step_that_does_not_come() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "punch_rim");
    assert_eq!(step(&app), "choose");
}

#[test]
fn the_player_can_finish_a_row() {
    let mut app = game();
    start(&mut app, "card_holder", "veg_tan");
    play_to(&mut app, "stitch_rim");
    for _ in 0..5 {
        send(&mut app, Gesture::Pull { tension: 1.0 });
    }
    settle(&mut app);
    assert!(app.world().resource::<StepView>().can_finish_row);
    act(&mut app, UiAction::FinishRow);
    assert_eq!(work(&app).progress(), 1.0);
}

#[test]
fn a_finished_item_can_be_seen_and_made_again() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "end");
    act(&mut app, UiAction::SavePhoto);
    assert_eq!((place(&app), step(&app)), (Place::Photo, "done"), "the work stays on the bench");
    go(&mut app, Place::Result);
    assert_eq!((place(&app), step(&app)), (Place::Result, "done"));
    go(&mut app, Place::Shelf);
    act(&mut app, UiAction::ShowItem("1".into()));
    assert_eq!((place(&app), step(&app)), (Place::Result, "done"));
    go(&mut app, Place::Bench);
    act(&mut app, UiAction::MakeAgain);
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"));
    assert_eq!(app.world().resource::<Shelf>().items.len(), 1);
}

#[test]
fn a_damaged_part_shows_a_line_and_stays_in_the_save() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    let world = app.world_mut();
    let mut save_now = world.resource_mut::<Save>();
    let damaged = [
        ("bench/key_fob/veg_tan", "{\"version\":1,"),
        ("settings", "not JSON"),
        ("character", "7"),
        ("shelf", "{}"),
    ];
    for (name, text) in damaged {
        save_now.0.set_part(name, text.into());
    }
    let mut app = restart(app);
    assert_eq!(place(&app), Place::Choose);
    assert!(notice(&app).contains("cannot read"), "{}", notice(&app));
    for (name, text) in damaged {
        assert_eq!(save(&app).part(&format!("damaged/{name}/1")), Some(text));
    }
    // The game works after this.
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "end");
    let app = restart(app);
    assert_eq!(app.world().resource::<Shelf>().items.len(), 1);
    assert_eq!(save(&app).part("damaged/shelf/1"), Some("{}"));
}

#[test]
fn a_save_that_the_browser_cannot_read_does_not_stop_the_game() {
    let mut app = game();
    *app.world_mut().resource_mut::<SaveState>() = SaveState::CannotLoad("damaged".into());
    settle(&mut app);
    assert!(notice(&app).contains("damaged"));
    app.world_mut().resource_mut::<Notice>().0 = None;
    *app.world_mut().resource_mut::<SaveState>() = SaveState::CannotLoad("damaged".into());
    settle(&mut app);
    assert_eq!(notice(&app), "", "the player closed the line");
    start(&mut app, "key_fob", "veg_tan");
    assert_eq!(place(&app), Place::Bench);
}

#[test]
fn a_new_game_removes_the_line_about_a_wrong_file() {
    let mut app = game();
    app.world_mut().write_message(SaveOutput::ImportFailed("not a save".into()));
    settle(&mut app);
    assert_eq!(notice(&app), "not a save");
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    assert_eq!(notice(&app), "");
}

#[test]
fn settings_and_character_are_saved() {
    let mut app = game();
    let new = Settings { sound: 0.2, music: 0.1, text_size: 150, ..default() };
    app.world_mut().resource_mut::<Settings>().set_if_neq(new.clone());
    act(&mut app, UiAction::ChangeSettings(new.clone()));
    app.world_mut().resource_mut::<PlayerLook>().0.values.set("height", 0.5);
    settle(&mut app);
    let look = app.world().resource::<PlayerLook>().clone();
    let mut app = restart(app);
    assert_eq!(*app.world().resource::<Settings>(), new);
    assert_eq!(*app.world().resource::<PlayerLook>(), look);
    let volumes = app.world().resource::<game_audio::Volumes>();
    assert_eq!((volumes.sound, volumes.music), (0.2, 0.1));

    app.world_mut().write_message(SaveInput::NewGame);
    settle(&mut app);
    assert_eq!(*app.world().resource::<Settings>(), new, "a new game keeps the settings");
    assert_eq!(*app.world().resource::<PlayerLook>(), PlayerLook::default());
}

#[test]
fn the_screens_get_the_data_of_stage_1() {
    let mut app = game();
    let stages = app.world().resource::<Stages>();
    assert!(stages.character && !stages.shop);
    let catalog = app.world().resource::<Catalog>();
    assert_eq!((catalog.items.len(), catalog.leathers.len()), (40, 24));
    let veg_tan = catalog.item("key_fob").unwrap().steps;
    let choice = Choice { item: Some("key_fob".into()), leather: Some("carpincho".into()) };
    assert!(choice.check(catalog).is_ok());
    *app.world_mut().resource_mut::<Choice>() = choice;
    settle(&mut app);
    let catalog = app.world().resource::<Catalog>();
    assert_ne!(catalog.item("key_fob").unwrap().steps, veg_tan, "carpincho has other steps");
    let book = app.world().resource::<game_ui::view::ToolBook>();
    assert_eq!((book.tools.len(), book.leathers.len()), (leather_data::catalog().tools.len(), 24));
    let groups: Vec<_> = book.tools.iter().map(|t| &t.group).collect();
    let starts = 1 + groups.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(starts, 8, "each group is one time in the list");
}
