//! Uses the screens with a real mouse and keyboard path, but without a window or a graphics card.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::ui_widgets::{Slider, SliderValue};
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon, WindowEvent};
use bevy::winit::WinitPlugin;
use game_ui::scroll::ScrollKey;
use game_ui::view::*;
use game_ui::widgets::FocusKey;
use game_ui::*;

#[derive(Resource, Default)]
struct Sent(Vec<UiAction>);

fn game() -> App {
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
        .add_plugins(GameUiPlugin)
        .init_resource::<Sent>()
        .add_systems(Last, |mut new: MessageReader<UiAction>, mut sent: ResMut<Sent>| {
            sent.0.extend(new.read().cloned());
        })
        .insert_resource(Catalog {
            items: vec![
                ItemView { id: "fob".into(), name: "Key fob".into(), ..default() },
                ItemView {
                    id: "wallet".into(),
                    name: "Wallet".into(),
                    locked: Some("Make two card holders first.".into()),
                    ..default()
                },
            ],
            leathers: vec![LeatherView { id: "veg".into(), name: "Veg-tan".into(), ..default() }],
            ..default()
        });
    app.world_mut().spawn(Camera2d);
    app.finish();
    app.cleanup();
    settle(&mut app);
    app
}

/// Layout, mouse and screens each need one frame.
fn settle(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

/// Waits until all parts of a new screen are in their place.
fn rest(app: &mut App) {
    settle(app);
    let mut moving = app.world_mut().query::<&game_ui::enter::Enter>();
    for _ in 0..1000 {
        if moving.iter(app.world()).next().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.update();
    }
    settle(app);
}

fn window(app: &mut App) -> Entity {
    app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>().single(app.world()).unwrap()
}

fn control(app: &mut App, key: &str) -> Option<Entity> {
    let mut keys = app.world_mut().query::<(Entity, &FocusKey)>();
    keys.iter(app.world()).find(|(_, k)| k.0 == key).map(|(e, _)| e)
}

fn middle(app: &mut App, entity: Entity) -> Vec2 {
    let place = app.world().get::<UiGlobalTransform>(entity).unwrap().translation;
    let scale = app.world().get::<ComputedNode>(entity).unwrap().inverse_scale_factor;
    place * scale * app.world().resource::<UiScale>().0
}

fn move_mouse(app: &mut App, position: Vec2) {
    let window = window(app);
    let moved = CursorMoved { window, position, delta: None };
    app.world_mut()
        .entity_mut(window)
        .get_mut::<Window>()
        .unwrap()
        .set_cursor_position(Some(position));
    app.world_mut().write_message(WindowEvent::CursorMoved(moved));
    settle(app);
}

fn mouse_button(app: &mut App, state: ButtonState) {
    let window = window(app);
    let input = MouseButtonInput { button: MouseButton::Left, state, window };
    // The window sends both.
    app.world_mut().write_message(input);
    app.world_mut().write_message(WindowEvent::MouseButtonInput(input));
    settle(app);
}

fn click(app: &mut App, key: &str) {
    rest(app);
    click_now(app, key);
}

/// The new screen can still move.
fn click_now(app: &mut App, key: &str) {
    let entity = control(app, key).unwrap_or_else(|| panic!("no control {key}"));
    let position = middle(app, entity);
    move_mouse(app, position);
    mouse_button(app, ButtonState::Pressed);
    mouse_button(app, ButtonState::Released);
}

/// The mouse stays on the control, but does not click.
fn rest_on(app: &mut App, key: &str) {
    rest(app);
    let entity = control(app, key).unwrap_or_else(|| panic!("no control {key}"));
    let position = middle(app, entity);
    move_mouse(app, position);
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(app);
}

fn press_key(app: &mut App, key_code: KeyCode) {
    let window = window(app);
    for state in [ButtonState::Pressed, ButtonState::Released] {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state,
            text: None,
            repeat: false,
            window,
        });
        settle(app);
    }
}

fn focus_key(app: &App) -> Option<String> {
    let entity = app.world().resource::<InputFocus>().get()?;
    app.world().get::<FocusKey>(entity).map(|k| k.0.clone())
}

fn screens(app: &App) -> &Screens {
    app.world().resource::<Screens>()
}

fn on_the_bench() -> App {
    let mut app = game();
    app.world_mut().resource_mut::<Screens>().go(Place::Bench);
    settle(&mut app);
    app
}

/// Puts nine tools in the tool roll.
fn fill_roll(app: &mut App) {
    let tool = |key: u8| guide::ToolSlot {
        id: key.to_string(),
        name: format!("Tool {key}"),
        key,
        ..default()
    };
    app.world_mut().resource_mut::<Stages>().levels = true;
    app.world_mut().resource_mut::<guide::GuideView>().tools = (1..10).map(tool).collect();
    settle(app);
}

#[test]
fn the_ruler_has_its_own_pocket_beside_nine_tools() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    app.world_mut().resource_mut::<guide::GuideView>().ruler =
        Some(guide::ToolSlot { id: "steel_ruler".into(), name: "Ruler".into(), ..default() });
    settle(&mut app);
    click(&mut app, "tool steel_ruler");
    click(&mut app, "tool 9");
    let sent = &app.world().resource::<Sent>().0;
    assert_eq!(sent[..], [UiAction::UseRuler, UiAction::TakeTool("9".into())]);
}

#[test]
fn the_player_selects_and_starts_with_the_mouse() {
    let mut app = game();
    click(&mut app, "Choose the leather");
    assert_eq!(screens(&app).place(), Place::Choose, "nothing is selected yet");
    rest_on(&mut app, "Key fob");
    click(&mut app, "Choose the leather");
    assert_eq!(screens(&app).place(), Place::Leather);
    click(&mut app, "Veg-tan");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Bench);
    let start = UiAction::Start { item: "fob".into(), leather: "veg".into() };
    assert_eq!(app.world().resource::<Sent>().0, [start]);
}

#[test]
fn a_click_on_a_level_opens_its_leathers() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    let level = |id: &str, name: &str| guide::LevelView {
        id: id.into(),
        name: name.into(),
        number: 1,
        stars: vec![guide::Star { goal: "Finish the item".into(), earned: false }],
        ..default()
    };
    app.world_mut().resource_mut::<guide::Levels>().groups = vec![guide::LevelGroup {
        number: 1,
        levels: vec![level("fob", "Key fob"), level("wallet", "Wallet")],
        ..default()
    }];
    settle(&mut app);
    click(&mut app, "Key fob");
    assert_eq!(screens(&app).place(), Place::Leather);
    assert!(app.world().resource::<Sent>().0.is_empty(), "the player selects the leather first");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Bench);
    let start = UiAction::Start { item: "fob".into(), leather: "veg".into() };
    assert_eq!(app.world().resource::<Sent>().0, [start]);
}

#[test]
fn with_quick_steps_one_click_starts_a_level() {
    let mut app = game();
    let mut stages = app.world_mut().resource_mut::<Stages>();
    (stages.levels, stages.quick) = (true, true);
    let level = guide::LevelView { id: "fob".into(), name: "Key fob".into(), ..default() };
    app.world_mut().resource_mut::<guide::Levels>().groups =
        vec![guide::LevelGroup { number: 1, levels: vec![level], ..default() }];
    settle(&mut app);
    rest_on(&mut app, "Key fob");
    click(&mut app, "Change the leather");
    assert_eq!(screens(&app).place(), Place::Leather);
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    settle(&mut app);
    click(&mut app, "Key fob");
    assert_eq!(screens(&app).place(), Place::Bench);
    let start = UiAction::Start { item: "fob".into(), leather: "veg".into() };
    assert_eq!(app.world().resource::<Sent>().0, [start]);
}

#[test]
fn a_sign_shows_the_movement_until_the_player_works() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<Stages>().quick = true;
    fill_roll(&mut app);
    let place = guide::ScreenPlace { at: Vec2::new(560.0, 380.0), in_view: true };
    app.world_mut().resource_mut::<guide::NextPlace>().0 = Some(place);
    let mut view = app.world_mut().resource_mut::<guide::GuideView>();
    view.sign = Some(guide::Sign::Pull);
    let shows = |app: &mut App, words: &str| {
        settle(app);
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).any(|text| text.0 == words)
    };
    assert!(!shows(&mut app, "Hold and pull"), "the tool comes first");
    app.world_mut().resource_mut::<guide::GuideView>().tools[0].state = guide::ToolState::InHand;
    assert!(shows(&mut app, "Hold and pull"));
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    assert!(!shows(&mut app, "Hold and pull"), "it does not hide the work");
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
    let mut view = app.world_mut().resource_mut::<guide::GuideView>();
    (view.sign, view.can_finish) = (Some(guide::Sign::Finish), true);
    assert!(!shows(&mut app, "Finish it"), "the button on the paper tells it");
    click(&mut app, "Finish");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::QuickFinish]);
}

#[test]
fn with_the_shop_a_level_opens_with_a_leather_that_the_player_has() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    let level = guide::LevelView { id: "fob".into(), name: "Key fob".into(), ..default() };
    app.world_mut().resource_mut::<guide::Levels>().groups =
        vec![guide::LevelGroup { number: 1, levels: vec![level], ..default() }];
    let mut catalog = app.world_mut().resource_mut::<Catalog>();
    // These locks are for the selected item and leather, not for the level below the mouse.
    catalog.leathers.iter_mut().for_each(|leather| leather.locked = Some("No sheet.".into()));
    let last = catalog.leathers.last().unwrap().id.clone();
    let fob = catalog.items.iter_mut().find(|item| item.id == "fob").unwrap();
    fob.locked = Some("Buy these tools first.".into());
    fob.ready = vec![last.clone()];
    settle(&mut app);
    click(&mut app, "Key fob");
    assert_eq!(app.world().resource::<Choice>().leather, Some(last));
}

#[test]
fn a_slow_click_on_a_level_is_not_lost() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    let fob = control(&mut app, "Key fob").unwrap();
    let place = middle(&mut app, fob);
    move_mouse(&mut app, place);
    mouse_button(&mut app, ButtonState::Pressed);
    // The tag changes after a short rest, but not below the finger.
    std::thread::sleep(std::time::Duration::from_millis(200));
    settle(&mut app);
    mouse_button(&mut app, ButtonState::Released);
    assert_eq!(screens(&app).place(), Place::Leather);
}

/// The levels come from below when the screen opens.
#[test]
fn a_moving_button_waits_during_a_click() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    let fob = control(&mut app, "Key fob").unwrap();
    let place = middle(&mut app, fob);
    move_mouse(&mut app, place);
    mouse_button(&mut app, ButtonState::Pressed);
    let at_click = middle(&mut app, fob);
    std::thread::sleep(std::time::Duration::from_millis(100));
    settle(&mut app);
    assert_eq!(middle(&mut app, fob), at_click);
    mouse_button(&mut app, ButtonState::Released);
    rest(&mut app);
    assert_eq!(screens(&app).place(), Place::Leather);
}

/// The tag can change in any frame around the click.
#[test]
fn a_click_during_a_change_of_the_tag_is_not_lost() {
    let mut lost = Vec::new();
    for (before, during) in (0..5).flat_map(|before| (0..4).map(move |during| (before, during))) {
        let mut app = game();
        app.world_mut().resource_mut::<Stages>().levels = true;
        rest(&mut app);
        let fob = control(&mut app, "Key fob").unwrap();
        let position = middle(&mut app, fob);
        let window = window(&mut app);
        let moved = CursorMoved { window, position, delta: None };
        app.world_mut().get_mut::<Window>(window).unwrap().set_cursor_position(Some(position));
        app.world_mut().write_message(WindowEvent::CursorMoved(moved));
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(200));
        for (state, frames) in [(ButtonState::Pressed, before), (ButtonState::Released, during)] {
            (0..frames).for_each(|_| app.update());
            let input = MouseButtonInput { button: MouseButton::Left, state, window };
            app.world_mut().write_message(WindowEvent::MouseButtonInput(input));
        }
        settle(&mut app);
        if screens(&app).place() != Place::Leather {
            lost.push((before, during));
        }
    }
    assert_eq!(lost, [], "frames before the click and during it");
}

#[test]
fn the_levels_do_not_hide_the_workshop() {
    let mut app = game();
    let above = Vec2::new(400.0, 200.0);
    move_mouse(&mut app, above);
    assert!(app.world().resource::<MouseOnUi>().0, "without a room, the leather is high");
    app.world_mut().resource_mut::<Stages>().room_scene = true;
    settle(&mut app);
    move_mouse(&mut app, above);
    assert!(!app.world().resource::<MouseOnUi>().0);
    rest_on(&mut app, "Key fob");
    click(&mut app, "Choose the leather");
    assert_eq!(screens(&app).place(), Place::Leather, "the buttons still work");
}

/// The game with the leathers of the key fob open. `veg` is suitable, `suede` is not.
fn with_the_leathers() -> App {
    let mut app = game();
    let mut catalog = app.world_mut().resource_mut::<Catalog>();
    let suede = LeatherView { id: "suede".into(), name: "Suede".into(), ..default() };
    catalog.leathers.push(suede);
    let fob = catalog.items.iter_mut().find(|item| item.id == "fob").unwrap();
    fob.not_suitable = vec![("suede".into(), "Suede is too soft.".into())];
    settle(&mut app);
    click(&mut app, "Key fob");
    assert_eq!(screens(&app).place(), Place::Leather);
    app
}

#[test]
fn the_middle_of_the_leather_screen_is_free_for_the_item() {
    let mut app = with_the_leathers();
    let space = screens::model_space(app.world().resource::<Canvas>().0, 100);
    for at in [space.center(), space.min + 4.0, space.max - 4.0] {
        move_mouse(&mut app, at);
        assert!(!app.world().resource::<MouseOnUi>().0, "{at}");
    }
    rest(&mut app);
    let button = control(&mut app, "Start work").unwrap();
    let place = middle(&mut app, button);
    move_mouse(&mut app, place);
    assert!(app.world().resource::<MouseOnUi>().0);
    press_key(&mut app, KeyCode::Escape);
    assert_eq!(screens(&app).place(), Place::Choose);
}

#[test]
fn an_unsuitable_leather_shows_only_in_the_full_list_and_does_not_start() {
    let mut app = with_the_leathers();
    assert!(control(&mut app, "Suede").is_none());
    click(&mut app, "More");
    click(&mut app, "All leathers: 2");
    click(&mut app, "Suede");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Leather);
    click(&mut app, "Veg-tan");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Bench);
}

#[test]
fn the_same_button_turns_the_item_again() {
    let mut app = with_the_leathers();
    let clicks = |app: &App| app.world().resource::<nav::ModelView>().clicks;
    let before = clicks(&app);
    assert!(control(&mut app, "Back side").is_none(), "first only the important parts show");
    click(&mut app, "More");
    click(&mut app, "Back side");
    click(&mut app, "Back side");
    assert_eq!(clicks(&app), before + 2);
    assert_eq!(app.world().resource::<nav::ModelView>().side, nav::ModelSide::Back);
}

#[test]
fn a_locked_item_does_not_start() {
    let mut app = game();
    click(&mut app, "Wallet");
    click(&mut app, "Veg-tan");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Leather);
    assert!(app.world().resource::<Sent>().0.is_empty());
}

#[test]
fn help_opens_only_when_the_player_asks() {
    let mut app = on_the_bench();
    assert!(!screens(&app).is_open(Panel::Help));
    assert!(control(&mut app, "Help").is_none(), "the menu has it");
    click(&mut app, "Menu");
    click(&mut app, "Help");
    assert_eq!(screens(&app).panels(), [Panel::Help], "the menu closes");
    click(&mut app, "Help");
    assert!(!screens(&app).is_open(Panel::Help));
    press_key(&mut app, KeyCode::F1);
    assert!(screens(&app).is_open(Panel::Help));
}

#[test]
fn a_panel_stops_clicks_to_the_screen_below() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    let show = control(&mut app, "Show me").unwrap();
    let position = middle(&mut app, show);
    app.world_mut().resource_mut::<Screens>().open(Panel::Menu);
    settle(&mut app);
    move_mouse(&mut app, position);
    mouse_button(&mut app, ButtonState::Pressed);
    mouse_button(&mut app, ButtonState::Released);
    assert_eq!(screens(&app).panels(), [Panel::Menu]);
    assert!(app.world().resource::<Sent>().0.is_empty());
}

#[test]
fn the_bench_gets_the_mouse_only_beside_the_sheets() {
    let mut app = on_the_bench();
    move_mouse(&mut app, Vec2::new(640.0, 360.0));
    assert!(!app.world().resource::<MouseOnUi>().0, "the middle of the bench is free");
    let menu = control(&mut app, "Menu").unwrap();
    let position = middle(&mut app, menu);
    move_mouse(&mut app, position);
    assert!(app.world().resource::<MouseOnUi>().0);
}

#[test]
fn the_keyboard_can_do_everything() {
    let mut app = on_the_bench();
    for _ in 0..20 {
        press_key(&mut app, KeyCode::Tab);
        if focus_key(&app).as_deref() == Some("Menu") {
            break;
        }
    }
    assert_eq!(focus_key(&app).as_deref(), Some("Menu"));
    assert!(app.world().resource::<InputFocusVisible>().0);

    press_key(&mut app, KeyCode::Enter);
    assert!(screens(&app).is_open(Panel::Menu));
    assert_eq!(focus_key(&app).as_deref(), Some("Close"), "the panel gets the focus");
    for _ in 0..10 {
        press_key(&mut app, KeyCode::Tab);
        assert_ne!(focus_key(&app).as_deref(), Some("Menu"), "the focus stays in the panel");
    }
    press_key(&mut app, KeyCode::Escape);
    assert!(screens(&app).bench_is_active());
    assert_eq!(focus_key(&app).as_deref(), Some("Menu"), "the focus goes back");
}

#[test]
fn the_focus_stays_when_the_screen_changes() {
    let mut app = on_the_bench();
    press_key(&mut app, KeyCode::Tab);
    let before = focus_key(&app).unwrap();
    app.world_mut().resource_mut::<StepView>().number = 3;
    settle(&mut app);
    assert_eq!(focus_key(&app), Some(before));
}

#[test]
fn a_volume_change_is_sent_and_the_slider_is_not_built_again() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<Screens>().open(Panel::Settings);
    settle(&mut app);
    let slider = control(&mut app, "Music").unwrap();
    assert!(app.world().get::<Slider>(slider).is_some());
    click(&mut app, "Music");
    let value = app.world().get::<SliderValue>(slider).expect("it is the same slider").0;
    assert!((45.0..=55.0).contains(&value), "{value}");
    let right = middle(&mut app, slider) + Vec2::new(100.0, 0.0);
    move_mouse(&mut app, right);
    mouse_button(&mut app, ButtonState::Pressed);
    mouse_button(&mut app, ButtonState::Released);
    let louder = app.world().get::<SliderValue>(slider).unwrap().0;
    assert!(louder > 75.0, "{louder}");

    // A different setting must keep the new volume.
    click(&mut app, "More settings");
    // The panel scrolls to the control with the focus.
    let easy = control(&mut app, "Easy mouse On").unwrap();
    app.insert_resource(InputFocus::from_entity(easy));
    app.insert_resource(InputFocusVisible(true));
    settle(&mut app);
    click(&mut app, "Easy mouse On");
    let settings = app.world().resource::<Settings>().clone();
    assert!(settings.easy_mouse && (settings.music - louder / 100.0).abs() < 0.01);
    assert_eq!(app.world().resource::<Sent>().0.last(), Some(&UiAction::ChangeSettings(settings)));
}

#[test]
fn only_one_copy_of_each_screen_exists() {
    let mut app = on_the_bench();
    for number in 1..6 {
        app.world_mut().resource_mut::<StepView>().number = number;
        app.world_mut().resource_mut::<Screens>().toggle(Panel::Help);
        settle(&mut app);
    }
    let mut roots = app.world_mut().query::<&ScreenRoot>();
    let found: Vec<_> = roots.iter(app.world()).copied().collect();
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn a_character_screen_can_be_filled_from_outside() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().character = true;
    settle(&mut app);
    click(&mut app, "Menu");
    click(&mut app, "Character");
    let mut roots = app.world_mut().query::<(Entity, &ScreenRoot)>();
    let (root, _) =
        roots.iter(app.world()).find(|(_, r)| **r == ScreenRoot::Place(Place::Character)).unwrap();
    let child = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    settle(&mut app);
    assert!(app.world().get_entity(child).is_ok(), "the screen keeps the new part");
}

/// Fills the tool book so that its list is higher than the window.
fn long_tool_book() -> App {
    let mut app = game();
    app.world_mut().resource_mut::<ToolBook>().tools = (0..40)
        .map(|i| BookEntry { id: i.to_string(), name: format!("Tool {i}"), ..default() })
        .collect();
    click(&mut app, "Menu");
    click(&mut app, "Tool book");
    app
}

fn scroll_of(app: &mut App, key: &str) -> f32 {
    let mut areas = app.world_mut().query::<(&ScrollKey, &ScrollPosition)>();
    areas.iter(app.world()).find(|(k, _)| k.0 == key).unwrap().1.y
}

#[test]
fn a_list_keeps_its_place_when_the_player_selects() {
    let mut app = long_tool_book();
    let mut areas = app.world_mut().query::<(&ScrollKey, &mut ScrollPosition)>();
    areas.iter_mut(app.world_mut()).find(|(k, _)| k.0 == "tool list").unwrap().1.y = 300.0;
    settle(&mut app);
    click(&mut app, "Tool 10");
    assert_eq!(app.world().resource::<nav::OpenPage>().index, 10);
    assert_eq!(scroll_of(&mut app, "tool list"), 300.0);
}

#[test]
fn the_list_follows_the_keyboard() {
    let mut app = long_tool_book();
    for _ in 0..30 {
        press_key(&mut app, KeyCode::Tab);
    }
    assert!(scroll_of(&mut app, "tool list") > 0.0);
}

#[test]
fn the_help_stays_above_the_bar_with_large_text() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    app.world_mut().resource_mut::<HelpView>().what = "Hold the left button. ".repeat(40);
    app.world_mut().resource_mut::<Settings>().text_size = 200;
    press_key(&mut app, KeyCode::F1);
    let edge = |app: &mut App, entity: Entity, side: f32| {
        let size = app.world().get::<ComputedNode>(entity).unwrap();
        let half = size.size().y * size.inverse_scale_factor * 0.5;
        middle(app, entity).y + side * half * app.world().resource::<UiScale>().0
    };
    let mut areas = app.world_mut().query::<(Entity, &ScrollKey)>();
    let help = areas.iter(app.world()).find(|(_, k)| k.0.starts_with("help")).unwrap().0;
    let tool = control(&mut app, "tool 2").unwrap();
    assert!(edge(&mut app, help, 1.0) < edge(&mut app, tool, -1.0));
}

fn in_the_shop(tab: nav::ShopTab) -> App {
    let mut app = game();
    app.insert_resource(Stages { shop: true, ..default() });
    let offer = |id: &str, price, owned| Offer { id: id.into(), price, owned };
    let awl = Goods {
        id: "awl".into(),
        name: "Awl".into(),
        columns: vec!["Basic".into(), "Good".into(), "Master".into()],
        rows: vec![GoodsRow {
            offers: vec![
                offer("awl basic", 10, true),
                offer("awl good", 25, false),
                offer("awl master", 60, false),
            ],
            ..default()
        }],
        ..default()
    };
    let locked = Goods {
        id: "saw".into(),
        name: "Saw".into(),
        locked: Some("Group 2 is not open yet.".into()),
        columns: vec!["Basic".into()],
        rows: vec![GoodsRow { offers: vec![offer("saw basic", 1, false)], ..default() }],
        ..default()
    };
    app.insert_resource(ShopView { coins: 30, tools: vec![awl, locked], ..default() });
    let item = |id: &str, offer| ShelfItem { id: id.into(), offer, ..default() };
    app.insert_resource(Shelf { items: vec![item("1", None), item("2", Some(34))], ..default() });
    app.insert_resource(nav::ShopPage { tab, index: 0 });
    app.world_mut().resource_mut::<Screens>().go(Place::Shop);
    settle(&mut app);
    app
}

#[test]
fn the_player_buys_only_what_the_coins_allow() {
    let mut app = in_the_shop(nav::ShopTab::Tools);
    for key in ["buy awl basic", "buy awl master", "buy awl good", "goods saw", "buy saw basic"] {
        click(&mut app, key);
    }
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::Buy("awl good".into())]);
}

#[test]
fn the_player_sells_an_item_from_the_shelf() {
    let mut app = in_the_shop(nav::ShopTab::Sell);
    assert!(control(&mut app, "sell 1").is_none());
    click(&mut app, "Sell");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::SellItem("2".into())]);
}

#[test]
fn a_button_on_the_shelf_opens_the_list_of_sold_items() {
    let mut app = game();
    app.world_mut().resource_mut::<Screens>().go(Place::Shelf);
    settle(&mut app);
    assert!(control(&mut app, "Sold items").is_none(), "nothing is sold");
    let fob = SoldItem { name: "Sold key fob".into(), price: 34, ..default() };
    app.insert_resource(Shelf { sold: vec![fob], ..default() });
    settle(&mut app);
    let shows = |app: &mut App| {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).any(|text| text.0 == "Sold key fob")
    };
    assert!(!shows(&mut app), "a sold item is not on the shelf");
    click(&mut app, "Sold items");
    assert!(screens(&app).is_open(Panel::Sold) && shows(&mut app));
    click(&mut app, "Close");
    assert!(screens(&app).panels().is_empty() && !shows(&mut app));
}

#[test]
fn an_order_can_be_made_refused_or_given() {
    let mut app = in_the_shop(nav::ShopTab::Tools);
    let offer = OrderOffer { order: "2".into(), made: "7".into(), price: 62, ..default() };
    let orders = vec![
        OrderView { id: "1".into(), ..default() },
        OrderView { id: "2".into(), offer: Some(offer.clone()), ..default() },
        OrderView { id: "3".into(), chosen: true, ..default() },
    ];
    app.insert_resource(OrdersView { orders, ..default() });
    app.world_mut().resource_mut::<Stages>().orders = true;
    settle(&mut app);
    click(&mut app, "Back");
    click(&mut app, "Orders");
    assert_eq!(screens(&app).place(), Place::Orders);
    assert!(control(&mut app, "refuse 3").is_none(), "the player makes this one");
    for (key, action) in [
        ("refuse 1", UiAction::RefuseOrder("1".into())),
        ("give 2", UiAction::GiveOrder { order: "2".into(), made: "7".into() }),
        ("put back 3", UiAction::PutBackOrder),
        ("make 1", UiAction::MakeOrder("1".into())),
    ] {
        click(&mut app, key);
        assert_eq!(app.world().resource::<Sent>().0.last(), Some(&action), "{key}");
    }
    assert_eq!(screens(&app).place(), Place::Leather);
    // The result screen gives the item directly.
    app.insert_resource(ResultView { order: Some(offer), ..default() });
    app.world_mut().resource_mut::<Screens>().go(Place::Result);
    settle(&mut app);
    click(&mut app, "Give to ");
    assert_eq!(screens(&app).place(), Place::Result, "the coins and the thanks show here");
}

/// The result of a level with a surprise. `number`: a new number starts the reveal.
fn show_reveal(app: &mut App, number: u32) {
    let star = guide::Star { goal: "Finish the item".into(), earned: true };
    app.insert_resource(guide::LevelResult {
        id: Some("fob".into()),
        stars: vec![star; 3],
        next: Some("fob".into()),
        finds: vec![guide::FindView { title: "You found 8 coins".into(), ..default() }],
        number,
        ..default()
    });
    app.insert_resource(ResultView { price: Some(34), quality: 82, ..default() });
    let mut stages = app.world_mut().resource_mut::<Stages>();
    (stages.levels, stages.shop) = (true, true);
    app.world_mut().resource_mut::<Screens>().go(Place::Result);
    settle(app);
}

fn has_text(app: &mut App, line: &str) -> bool {
    app.world_mut().query::<&Text>().iter(app.world()).any(|text| text.0 == line)
}

#[test]
fn one_click_shows_the_full_result() {
    let mut app = game();
    show_reveal(&mut app, 1);
    assert!(app.world().resource::<Reveal>().is_running());
    assert!(control(&mut app, "Sell for 34 coins").is_none(), "the buttons come at the end");
    assert!(!has_text(&mut app, "82"), "the number counts up");
    // A click in the first moment belongs to the last step.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.world().resource::<Reveal>().age() < 0.3 {
        assert!(std::time::Instant::now() < end, "the reveal does not go on");
        app.update();
    }
    move_mouse(&mut app, Vec2::new(300.0, 300.0));
    mouse_button(&mut app, ButtonState::Pressed);
    mouse_button(&mut app, ButtonState::Released);
    assert!(!app.world().resource::<Reveal>().is_running());
    assert!(has_text(&mut app, "82") && has_text(&mut app, "You found 8 coins"));
    assert_eq!(app.world().resource::<Sent>().0, [], "the click does nothing else");
    click(&mut app, "Sell for 34 coins");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::Sell]);
    assert_eq!(screens(&app).place(), Place::Result);
}

#[test]
fn a_sold_item_has_no_shelf_and_no_second_sale() {
    let mut app = game();
    show_reveal(&mut app, 0);
    let sale = Sale { price: 34, thanks: Some("Rosa is happy.".into()), ..default() };
    app.insert_resource(ResultView { sale: Some(sale), ..default() });
    settle(&mut app);
    assert!(has_text(&mut app, "Rosa is happy.") && has_text(&mut app, "34 coins"));
    for gone in ["Sell for 34 coins", "See your shelf", "Photo"] {
        assert!(control(&mut app, gone).is_none(), "{gone}");
    }
    assert!(control(&mut app, "Next: Key fob").is_some());
}

#[test]
fn less_movement_shows_the_result_at_once() {
    let mut app = game();
    app.world_mut().resource_mut::<Settings>().less_motion = true;
    show_reveal(&mut app, 1);
    assert!(!app.world().resource::<Reveal>().is_running());
    assert!(has_text(&mut app, "82") && control(&mut app, "Next: Key fob").is_some());
}

#[test]
fn the_player_selects_a_look_for_the_tools() {
    let mut app = game();
    let look = |id: &str, owned, chosen| guide::FinishView {
        id: id.into(),
        name: id.into(),
        owned,
        chosen,
        ..default()
    };
    let finishes =
        vec![look("gold", true, false), look("blue", true, true), look("red", false, false)];
    app.insert_resource(guide::CollectionView { finishes, ..default() });
    app.world_mut().resource_mut::<Stages>().levels = true;
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    settle(&mut app);
    click(&mut app, "Menu");
    click(&mut app, "Collection");
    assert!(screens(&app).is_open(Panel::Collection));
    assert!(control(&mut app, "red").is_none(), "the player does not have it");
    click(&mut app, "gold");
    click(&mut app, "blue");
    let sent = [UiAction::UseFinish(Some("gold".into())), UiAction::UseFinish(None)];
    assert_eq!(app.world().resource::<Sent>().0, sent);
}

#[test]
fn practice_opens_a_locked_item() {
    let mut app = in_the_shop(nav::ShopTab::Tools);
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    settle(&mut app);
    for key in ["Wallet", "Veg-tan", "Start work", "More", "Practice"] {
        click(&mut app, key);
    }
    let started = UiAction::StartPractice { item: "wallet".into(), leather: "veg".into() };
    assert_eq!(app.world().resource::<Sent>().0, [started]);
    assert!(screens(&app).bench_is_active());
}

#[test]
fn a_new_game_needs_a_yes() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<Screens>().open(Panel::MoreSettings);
    settle(&mut app);
    // The button is at the end of the column.
    let mut areas = app.world_mut().query::<(&ScrollKey, &mut ScrollPosition)>();
    areas.iter_mut(app.world_mut()).find(|(k, _)| k.0 == "more settings").unwrap().1.y = 1000.0;
    settle(&mut app);
    click(&mut app, "New game");
    click(&mut app, "Cancel");
    assert_eq!(app.world().resource::<Sent>().0, []);
    assert_eq!(screens(&app).panels(), [Panel::MoreSettings]);
    click(&mut app, "New game");
    click(&mut app, "Start a new game");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::NewGame]);
}

#[test]
fn a_notice_closes_by_a_click_or_with_its_screen() {
    let mut app = on_the_bench();
    let show = |app: &mut App| {
        app.world_mut().resource_mut::<Notice>().0 = Some("The last change is not saved.".into());
        settle(app);
        settle(app);
        assert!(control(app, "Close notice").is_some());
    };
    show(&mut app);
    click(&mut app, "Close notice");
    assert_eq!(app.world().resource::<Notice>().0, None);
    assert!(control(&mut app, "Close notice").is_none());
    show(&mut app);
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    settle(&mut app);
    assert!(control(&mut app, "Close notice").is_none());
}

#[test]
fn a_pocket_gives_its_tool() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    click(&mut app, "tool 2");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::TakeTool("2".into())]);
}

/// The middle of the picture of "Tool 2", above its label.
fn picture_of_tool_2(app: &mut App) -> Vec2 {
    let cutout = guide::Cutout { size: Vec2::new(40.0, 200.0), ..default() };
    app.world_mut().resource_mut::<guide::Cutouts>().tools.insert("2".into(), cutout);
    fill_roll(app);
    let label = control(app, "tool 2").unwrap();
    middle(app, label) - Vec2::new(0.0, 90.0)
}

#[test]
fn a_click_on_the_picture_takes_the_tool() {
    let mut app = on_the_bench();
    let picture = picture_of_tool_2(&mut app);
    move_mouse(&mut app, picture);
    assert!(app.world().resource::<MouseOnUi>().0);
    let window = window(&mut app);
    let hand = CursorIcon::from(SystemCursorIcon::Pointer);
    assert_eq!(app.world().get::<CursorIcon>(window), Some(&hand));
    mouse_button(&mut app, ButtonState::Pressed);
    mouse_button(&mut app, ButtonState::Released);
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::TakeTool("2".into())]);
}

#[test]
fn the_pictures_of_the_tools_do_not_stop_the_work() {
    let mut app = on_the_bench();
    let picture = picture_of_tool_2(&mut app);
    app.world_mut().resource_mut::<guide::GuideView>().tools[0].state = guide::ToolState::InHand;
    settle(&mut app);
    move_mouse(&mut app, picture);
    assert!(!app.world().resource::<MouseOnUi>().0);
}

/// The middle of the text with these words.
fn middle_of(app: &mut App, words: &str) -> Vec2 {
    let mut texts = app.world_mut().query::<(Entity, &Text)>();
    let found = texts.iter(app.world()).find(|(_, text)| text.0 == words);
    let entity = found.unwrap_or_else(|| panic!("no text {words}")).0;
    middle(app, entity)
}

#[test]
fn the_help_for_a_tool_does_not_stop_the_mouse() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    let help = |tool: Option<&str>| guide::Bubble {
        text: "First help.".into(),
        tool: tool.map(Into::into),
        ..default()
    };
    app.world_mut().resource_mut::<guide::GuideView>().bubble = Some(help(Some("2")));
    settle(&mut app);
    let place = middle_of(&mut app, "First help.");
    let free = |app: &App| app.world().resource::<FreeSpace>().0;
    assert!(free(&app).contains(place), "the help is in view: {place}");
    move_mouse(&mut app, place);
    assert!(!app.world().resource::<MouseOnUi>().0);

    // Help for the work is on the paper at the top, so it does not cover the leather.
    app.world_mut().resource_mut::<guide::GuideView>().bubble = Some(help(None));
    settle(&mut app);
    let place = middle_of(&mut app, "First help.");
    assert!(place.y < free(&app).min.y, "{place}");
}

/// How far the picture of a tool is above its place now.
fn highest_jump(app: &mut App) -> f32 {
    let window = window(app);
    let press = |state| MouseButtonInput { button: MouseButton::Left, state, window };
    app.world_mut().write_message(press(ButtonState::Pressed));
    let mut highest = 0.0_f32;
    for _ in 0..8 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let mut places = app.world_mut().query::<&UiTransform>();
        for place in places.iter(app.world()) {
            if let Val::Px(y) = place.translation.y {
                highest = highest.max(-y);
            }
        }
    }
    app.world_mut().write_message(press(ButtonState::Released));
    highest
}

#[test]
fn the_tools_move_when_the_player_works_without_a_tool() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    std::thread::sleep(std::time::Duration::from_millis(50));
    for _ in 0..12 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert!(highest_jump(&mut app) > 5.0);
    app.world_mut().resource_mut::<guide::GuideView>().tools[0].state = guide::ToolState::InHand;
    for _ in 0..20 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(highest_jump(&mut app) < 1.0);
}

#[test]
fn the_score_does_not_cover_the_job() {
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(640.0, 360.0)] {
        let mut app = on_the_bench();
        let window = window(&mut app);
        app.world_mut().get_mut::<Window>(window).unwrap().resolution.set(size.x, size.y);
        app.world_mut().resource_mut::<StepView>().name = "Mark the leather".into();
        let result = guide::StepResult { count: 1, line: "Cut it".into(), score: 90, ..default() };
        app.insert_resource(result);
        settle(&mut app);
        let score = middle_of(&mut app, "Cut it");
        let job = middle_of(&mut app, "Mark the leather");
        let is_beside = score.x < 0.25 * size.x && job.x > 0.3 * size.x;
        assert!(is_beside || score.y > job.y + 30.0, "{size}: {score} {job}");
    }
}

#[test]
fn the_free_space_is_between_the_parts_of_the_bench() {
    let mut app = game();
    let full = app.world().resource::<FreeSpace>().0;
    app.world_mut().resource_mut::<Screens>().go(Place::Bench);
    fill_roll(&mut app);
    let free = app.world().resource::<FreeSpace>().0;
    let tool = control(&mut app, "tool 2").unwrap();
    let menu = control(&mut app, "Menu").unwrap();
    assert!(free.max.y < middle(&mut app, tool).y && free.max.x < middle(&mut app, menu).x);
    assert!(free.min.y > 0.0 && free.width() > 0.6 * full.width(), "{free:?} of {full:?}");
    // A click on the picture of a tool takes it, so the work must not lie there.
    let top =
        middle(&mut app, tool).y - app.world().get::<ComputedNode>(tool).unwrap().size().y / 2.0;
    assert!(free.max.y <= top + 1.0, "{free:?}, a click takes a tool from {top}");
}

#[test]
fn the_result_opens_the_next_level() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    app.insert_resource(guide::LevelResult {
        id: Some("wallet".into()),
        next: Some("fob".into()),
        ..default()
    });
    app.world_mut().resource_mut::<Screens>().go(Place::Result);
    settle(&mut app);
    click(&mut app, "Next: Key fob");
    assert_eq!(screens(&app).place(), Place::Leather);
    assert_eq!(app.world().resource::<Choice>().item.as_deref(), Some("fob"));
}

#[test]
fn large_text_keeps_the_buttons_in_their_row() {
    let mut app = in_the_shop(nav::ShopTab::Tools);
    *app.world_mut().resource_mut::<StepView>() = StepView {
        item: "Card holder".into(),
        leather: "smooth veg-tan".into(),
        can_go_back: true,
        ..default()
    };
    app.world_mut().resource_mut::<Settings>().text_size = 200;
    let right = |app: &App, entity: Entity| {
        let node = app.world().get::<ComputedNode>(entity).unwrap();
        app.world().get::<UiGlobalTransform>(entity).unwrap().translation.x + node.size().x * 0.5
    };
    let places = [
        Place::Choose,
        Place::Bench,
        Place::Result,
        Place::Shelf,
        Place::Shop,
        Place::Exercises,
        Place::Orders,
    ];
    for place in places {
        app.world_mut().resource_mut::<Screens>().go(place);
        settle(&mut app);
        let mut buttons = app.world_mut().query::<(Entity, &FocusKey, &ChildOf)>();
        for (entity, key, row) in buttons.iter(app.world()) {
            let (button, row) = (right(&app, entity), right(&app, row.parent()));
            assert!(button <= row + 1.0, "{place:?}: {} ends at {button}, its row at {row}", key.0);
        }
    }
}

#[test]
fn the_player_can_continue_the_item_on_the_bench() {
    let mut app = game();
    app.world_mut().resource_mut::<Catalog>().on_bench = Some(("fob".into(), "veg".into()));
    settle(&mut app);
    assert!(control(&mut app, "Continue work").is_none(), "nothing is selected");
    rest_on(&mut app, "Key fob");
    click(&mut app, "Continue work");
    let started = UiAction::Start { item: "fob".into(), leather: "veg".into() };
    assert_eq!(app.world().resource::<Sent>().0, [started]);
}

#[test]
fn an_exercise_starts_and_can_be_done_again() {
    let mut app = game();
    let view = ExerciseView { id: "holes".into(), name: "Even holes".into(), ..default() };
    app.world_mut().resource_mut::<Exercises>().0 = vec![view];
    for key in ["Menu", "Exercises", "exercise holes"] {
        click(&mut app, key);
    }
    assert!(screens(&app).bench_is_active());
    *app.world_mut().resource_mut::<ResultView>() =
        ResultView { exercise: Some(ExerciseResult::default()), ..default() };
    app.world_mut().resource_mut::<Screens>().go(Place::Result);
    settle(&mut app);
    assert!(control(&mut app, "Put on shelf").is_none(), "an exercise does not go on the shelf");
    click(&mut app, "Again");
    let sent = [UiAction::StartExercise("holes".into()), UiAction::MakeAgain];
    assert_eq!(app.world().resource::<Sent>().0, sent);
    app.world_mut().resource_mut::<Screens>().go(Place::Result);
    settle(&mut app);
    click(&mut app, "Other exercises");
    assert_eq!(screens(&app).place(), Place::Exercises);
}

#[test]
fn a_tool_can_show_its_name_only_under_the_mouse() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    let is_visible = |app: &mut App, name: &str| {
        let mut texts = app.world_mut().query::<(&Text, &ComputedNode)>();
        texts.iter(app.world()).any(|(text, node)| text.0 == name && !node.is_empty())
    };
    assert!(is_visible(&mut app, "Tool 2"));
    app.world_mut().resource_mut::<guide::GuideView>().names_on_mouse = true;
    settle(&mut app);
    assert!(!is_visible(&mut app, "Tool 2"));
    rest_on(&mut app, "tool 2");
    assert!(is_visible(&mut app, "Tool 2") && !is_visible(&mut app, "Tool 3"));
    app.world_mut().resource_mut::<guide::GuideView>().tools[2].state = guide::ToolState::Shown;
    settle(&mut app);
    assert!(is_visible(&mut app, "Tool 3"), "the player must take this tool");
}

#[test]
fn stars_bring_things_into_the_workshop() {
    let stars = |earned: usize| {
        let star = |i| guide::Star { goal: String::new(), earned: i < earned };
        (0..3).map(star).collect()
    };
    let level = guide::LevelView { id: "fob".into(), stars: stars(2), ..default() };
    let thing = |stars, name: &str| guide::Thing { name: name.into(), stars };
    let levels = guide::Levels {
        groups: vec![guide::LevelGroup { number: 1, levels: vec![level], ..default() }],
        things: vec![thing(2, "a plant"), thing(3, "a mug")],
        ..default()
    };
    let mut app = game();
    app.insert_resource(levels);
    app.world_mut().resource_mut::<Stages>().levels = true;
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    settle(&mut app);
    let has = |app: &mut App, line: &str| {
        app.world_mut().query::<&Text>().iter(app.world()).any(|text| text.0 == line)
    };
    assert!(has(&mut app, "1 more star brings a mug to your workshop."));
    app.insert_resource(guide::LevelResult {
        id: Some("fob".into()),
        new_things: vec!["a plant".into()],
        ..default()
    });
    app.world_mut().resource_mut::<Screens>().go(Place::Result);
    settle(&mut app);
    let mut texts = app.world_mut().query::<(&Text, &ComputedNode)>();
    let new = texts.iter(app.world()).find(|(text, _)| text.0 == "New in your workshop: a plant");
    // A wider line leaves the window while it grows.
    assert!(new.is_some_and(|(_, node)| node.size().x < 500.0), "{new:?}");
}

#[test]
fn a_loading_screen_covers_the_change_to_the_bench() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().covers = true;
    click(&mut app, "Key fob");
    click(&mut app, "Start work");
    let cover = |app: &App| app.world().resource::<Cover>().clone();
    assert_eq!(cover(&app).title, "Key fob");
    assert_eq!(screens(&app).place(), Place::Leather, "the player sees the cover first");
    assert_eq!(app.world().resource::<Sent>().0, []);
    let wait = |app: &mut App, is_done: &dyn Fn(&App) -> bool| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !is_done(app) {
            assert!(std::time::Instant::now() < end, "the cover does not go on");
            app.update();
        }
    };
    wait(&mut app, &|app| screens(app).place() == Place::Bench);
    assert_eq!(app.world().resource::<Sent>().0.len(), 1);
    assert!(cover(&app).is_on(), "the scene is not ready");
    wait(&mut app, &|app| !cover(app).is_on());
    assert_eq!(app.world().resource::<Sent>().0.len(), 1, "the action comes only one time");
}

#[test]
fn with_quick_steps_one_button_buys_the_leather_and_starts() {
    let mut app = game();
    let mut stages = app.world_mut().resource_mut::<Stages>();
    (stages.levels, stages.shop, stages.quick) = (true, true, true);
    let offers = vec!["sheet".to_string()];
    let buy = |can_pay| ToBuy {
        price: 8,
        offers: offers.clone(),
        can_pay,
        needs_leather: true,
        ..default()
    };
    let mut catalog = app.world_mut().resource_mut::<Catalog>();
    catalog.items[0].ready.clear();
    catalog.items[0].locked = None;
    catalog.leathers[0].locked = Some("The shop sells it.".into());
    catalog.to_buy = Some(buy(false));
    *app.world_mut().resource_mut::<Choice>() =
        Choice { item: Some("fob".into()), leather: Some("veg".into()) };
    app.world_mut().resource_mut::<Screens>().go(Place::Leather);
    settle(&mut app);
    assert!(control(&mut app, "Plan leather").is_some(), "the player needs a cheaper sheet");
    assert!(control(&mut app, "Buy for 8 and make it").is_none());
    app.world_mut().resource_mut::<Catalog>().to_buy = Some(buy(true));
    settle(&mut app);
    assert!(control(&mut app, "Plan leather").is_none(), "one button is sufficient");
    click(&mut app, "More");
    assert!(control(&mut app, "Plan leather").is_some());
    click(&mut app, "Buy for 8 and make it");
    let start = UiAction::BuyAndStart { item: "fob".into(), leather: "veg".into(), offers };
    assert_eq!(app.world().resource::<Sent>().0, [start]);
    assert_eq!(screens(&app).place(), Place::Bench);
}

fn at_rush() -> App {
    let mut app = game();
    app.world_mut().resource_mut::<Screens>().go(Place::Rush);
    settle(&mut app);
    app
}

/// The first clicks after a round are for the bench.
fn wait_after_round(app: &mut App) {
    // One frame counts 0.1 s at most.
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(101));
        app.update();
    }
}

fn rounds(app: &App) -> usize {
    let sent = &app.world().resource::<Sent>().0;
    sent.iter().filter(|action| **action == UiAction::StartRush).count()
}

#[test]
fn a_round_starts_with_one_click_but_not_by_mistake() {
    let mut app = at_rush();
    click_now(&mut app, "rush start");
    assert_eq!((rounds(&app), screens(&app).place()), (0, Place::Rush), "too early");
    wait_after_round(&mut app);
    click(&mut app, "rush start");
    assert_eq!((rounds(&app), screens(&app).place()), (1, Place::Bench));
}

#[test]
fn a_key_starts_a_round() {
    for key in [KeyCode::Space, KeyCode::Enter, KeyCode::KeyR] {
        let mut app = at_rush();
        press_key(&mut app, key);
        assert_eq!(rounds(&app), 0, "too early");
        wait_after_round(&mut app);
        press_key(&mut app, key);
        assert_eq!((rounds(&app), screens(&app).place()), (1, Place::Bench), "{key:?}");
    }
}

#[test]
fn only_the_first_round_has_a_loading_screen() {
    for is_loaded in [false, true] {
        let mut app = at_rush();
        app.world_mut().resource_mut::<Stages>().covers = true;
        app.world_mut().resource_mut::<rush::RushView>().is_loaded = is_loaded;
        wait_after_round(&mut app);
        press_key(&mut app, KeyCode::KeyR);
        assert_eq!(app.world().resource::<Cover>().is_on(), !is_loaded);
    }
}

#[test]
fn a_round_leaves_the_leather_free_for_the_mouse() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    let normal = app.world().resource::<FreeSpace>().0;
    let mut view = app.world_mut().resource_mut::<rush::RushView>();
    (view.on, view.verb, view.hint) = (true, "Cut!".into(), "Cut around the line.".into());
    settle(&mut app);
    let free = app.world().resource::<FreeSpace>().0;
    assert!(free.height() > normal.height() && free.width() >= normal.width(), "{free:?}");
    let size = app.world().resource::<Canvas>().0 * app.world().resource::<UiScale>().0;
    for place in [vec2(0.5, 0.05), vec2(0.5, 0.2), vec2(0.5, 0.6), vec2(0.5, 0.95)] {
        move_mouse(&mut app, size * place);
        assert!(!app.world().resource::<MouseOnUi>().0, "{place}");
    }
}

#[test]
fn the_pause_of_a_round_has_its_own_buttons() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<rush::RushView>().on = true;
    settle(&mut app);
    press_key(&mut app, KeyCode::Escape);
    assert!(screens(&app).is_open(Panel::Menu));
    press_key(&mut app, KeyCode::Escape);
    assert!(screens(&app).bench_is_active());
}

/// "Level 2" comes at the same place as the small words of the work.
#[test]
fn a_large_word_of_a_round_takes_the_place_of_the_small_words() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<rush::RushView>().on = true;
    settle(&mut app);
    let hit = |app: &mut App| {
        let praise = game_ui::guide::Praise::Perfect;
        let at = vec2(600.0, 300.0);
        let pop = game_ui::guide::ScorePop {
            at,
            praise,
            points: 300,
            new_multiplier: None,
            ended: 0,
            flows: false,
        };
        app.world_mut().write_message(pop);
        app.update();
        app.update();
    };
    hit(&mut app);
    assert!(has_text(&mut app, "+300"));
    app.world_mut().resource_mut::<rush::RushView>().word = (1, "Level 2".into());
    hit(&mut app);
    app.update();
    assert!(has_text(&mut app, "Level 2"));
    assert!(!has_text(&mut app, "+300"), "two words at one place");
    for _ in 0..300 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        app.update();
        if !has_text(&mut app, "Level 2") {
            break;
        }
    }
    hit(&mut app);
    assert!(has_text(&mut app, "+300"), "the small words come back");
}

/// A card with the challenge of today beside the usual round.
fn add_challenge(app: &mut App, daily: Option<rush::DailyGain>) {
    let mut view = app.world_mut().resource_mut::<rush::RushView>();
    let rule = rush::RushTwist { name: "Gold rush".into(), rule: "Many gold pieces.".into() };
    view.daily = rush::DailyView { rules: vec![rule], stamps_all: 5, ..default() };
    view.result = daily.map(|daily| rush::RushResult { daily: Some(daily), ..default() });
    settle(app);
}

#[test]
fn the_challenge_of_today_has_its_own_button() {
    let mut app = at_rush();
    add_challenge(&mut app, None);
    wait_after_round(&mut app);
    click(&mut app, "rush daily");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::StartDaily]);
    assert_eq!(screens(&app).place(), Place::Bench);
}

#[test]
fn after_the_challenge_a_key_starts_it_again_and_a_button_starts_a_usual_round() {
    let mut app = at_rush();
    add_challenge(&mut app, Some(default()));
    click_now(&mut app, "rush daily");
    assert!(app.world().resource::<Sent>().0.is_empty(), "too early");
    wait_after_round(&mut app);
    press_key(&mut app, KeyCode::Space);
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::StartDaily]);
    app.world_mut().resource_mut::<Screens>().go(Place::Rush);
    settle(&mut app);
    wait_after_round(&mut app);
    click(&mut app, "rush daily");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::StartDaily, UiAction::StartRush]);
}

fn add_goals(app: &mut App) {
    let goal = goals::GoalView { text: "Earn 6 stars".into(), goal: 6, badges: 1, ..default() };
    let group = goals::GoalGroup { name: "Levels".into(), goals: vec![goal] };
    *app.world_mut().resource_mut() = goals::GoalsView { groups: vec![group], ..default() };
    settle(app);
}

#[test]
fn the_goals_open_from_the_levels() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    add_goals(&mut app);
    click(&mut app, "Menu");
    click(&mut app, "Goals");
    assert!(screens(&app).is_open(Panel::Goals));
    let texts = texts(&mut app);
    assert!(texts.iter().any(|text| text == "Earn 6 stars"), "{texts:?}");
    press_key(&mut app, KeyCode::Escape);
    assert!(!screens(&app).is_open(Panel::Goals));
}

#[test]
fn a_reached_goal_shows_after_the_round_and_goes_away() {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<rush::RushView>().on = true;
    let text = "Make a combo of 30".to_string();
    let reached = goals::GoalReached { text: text.clone(), badge: 1, coins: 10, look: None };
    app.world_mut().write_message(reached);
    settle(&mut app);
    let shows = |app: &mut App| texts(app).contains(&text);
    let mut cursor = app.world().resource::<Messages<goals::GoalShown>>().get_cursor();
    let mut sounds =
        |app: &App| cursor.read(app.world().resource::<Messages<goals::GoalShown>>()).count();
    assert!(!shows(&mut app), "a round has no time for it");
    app.world_mut().resource_mut::<rush::RushView>().on = false;
    app.update();
    app.update();
    assert_eq!(sounds(&app), 1, "the sound comes with the note");
    settle(&mut app);
    assert!(shows(&mut app));
    let world = app.world_mut();
    let found = world.query::<(Entity, &Text)>().iter(world).find(|(_, t)| t.0 == text).unwrap().0;
    let mut part = Some(found);
    while let Some(entity) = part {
        let pick = world.get::<Pickable>(entity).expect("each part says what the mouse does");
        assert!(!pick.should_block_lower, "the player can work below it");
        part = world.get::<ChildOf>(entity).map(|parent| parent.parent());
    }
    for _ in 0..32 {
        std::thread::sleep(std::time::Duration::from_millis(101));
        app.update();
    }
    assert!(!shows(&mut app));
}

fn texts(app: &mut App) -> Vec<String> {
    app.world_mut().query::<&Text>().iter(app.world()).map(|text| text.0.clone()).collect()
}

#[test]
fn the_bench_shows_two_buttons_and_one_line() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    *app.world_mut().resource_mut::<StepView>() = StepView {
        name: "Cut it".into(),
        number: 3,
        count: 9,
        task: "Follow the line.".into(),
        note: Some("Glue comes later.".into()),
        can_go_back: true,
        ..default()
    };
    settle(&mut app);
    let mut keys = app.world_mut().query::<&FocusKey>();
    let keys: Vec<String> = keys.iter(app.world()).map(|key| key.0.clone()).collect();
    let keys: Vec<&String> = keys.iter().filter(|key| !key.starts_with("tool ")).collect();
    assert_eq!(keys.len(), 3, "the menu, the help and the switch: {keys:?}");
    assert!(has_text(&mut app, "Follow the line.") && has_text(&mut app, "3 of 9"));
    assert!(!has_text(&mut app, "Glue comes later."));
    app.world_mut().resource_mut::<guide::GuideView>().wrong = Some("Not this tool.".into());
    settle(&mut app);
    assert!(has_text(&mut app, "Not this tool.") && !has_text(&mut app, "Follow the line."));
    click(&mut app, "Menu");
    click(&mut app, "Go back one step");
    assert_eq!(app.world().resource::<Sent>().0, [UiAction::StepBack]);
    assert!(screens(&app).bench_is_active(), "the player sees the work again");
}

#[test]
fn automatic_tools_give_the_space_of_the_tool_roll_to_the_work() {
    let mut app = on_the_bench();
    fill_roll(&mut app);
    let low = |app: &App| app.world().resource::<FreeSpace>().0.max.y;
    let before = low(&app);
    click(&mut app, "Auto tools");
    assert!(app.world().resource::<Settings>().auto_tools);
    app.world_mut().resource_mut::<guide::GuideView>().auto_tools = true;
    settle(&mut app);
    assert!(control(&mut app, "tool 2").is_none() && low(&app) > before + 100.0);
    click(&mut app, "Auto tools");
    assert!(!app.world().resource::<Settings>().auto_tools);
}

#[test]
fn each_screen_has_one_way_back_to_the_first_screen() {
    let mut app = game();
    app.insert_resource(Stages { shop: true, character: true, levels: true, ..default() });
    let others =
        [Place::Shop, Place::Shelf, Place::Exercises, Place::Rush, Place::Leather, Place::Orders];
    for place in others {
        app.world_mut().resource_mut::<Screens>().go(place);
        settle(&mut app);
        assert!(control(&mut app, "Menu").is_none(), "{place:?}");
        click(&mut app, "Back");
        assert_eq!(screens(&app).place(), Place::Choose, "{place:?}");
    }
    app.world_mut().resource_mut::<Screens>().go(Place::Plan);
    settle(&mut app);
    click(&mut app, "Back");
    assert_eq!(screens(&app).place(), Place::Leather);
}

#[test]
fn the_result_shows_the_numbers_of_the_parts_when_the_player_asks() {
    let mut app = game();
    show_reveal(&mut app, 0);
    let edges = PartView { name: "Edges".into(), value: 71, ..default() };
    app.world_mut().resource_mut::<ResultView>().parts = vec![edges];
    settle(&mut app);
    assert!(has_text(&mut app, "82") && !has_text(&mut app, "Edges"));
    assert!(control(&mut app, "Photo").is_none());
    click(&mut app, "More");
    assert!(has_text(&mut app, "Edges") && control(&mut app, "Photo").is_some());
    click(&mut app, "More");
    assert!(!has_text(&mut app, "Edges"));
}

#[test]
fn the_note_of_a_goal_waits_for_the_stars_of_a_round() {
    let mut app = at_rush();
    let text = "Complete 20 pieces".to_string();
    let reached = goals::GoalReached { text: text.clone(), badge: 1, coins: 10, look: None };
    app.world_mut().write_message(reached);
    settle(&mut app);
    assert!(!texts(&mut app).contains(&text), "the stars come now");
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(101));
        app.update();
    }
    assert!(texts(&mut app).contains(&text));
}
