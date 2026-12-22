//! Uses the screens with a real mouse and keyboard path, but without a window or a graphics card.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::ui_widgets::{Slider, SliderValue};
use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};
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
    let plugins = DefaultPlugins
        .set(no_graphics)
        .disable::<WinitPlugin>()
        .disable::<bevy::audio::AudioPlugin>()
        .disable::<bevy::log::LogPlugin>();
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
    app.world_mut().write_message(WindowEvent::MouseButtonInput(input));
    settle(app);
}

fn click(app: &mut App, key: &str) {
    let entity = control(app, key).unwrap_or_else(|| panic!("no control {key}"));
    let position = middle(app, entity);
    move_mouse(app, position);
    mouse_button(app, ButtonState::Pressed);
    mouse_button(app, ButtonState::Released);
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

#[test]
fn the_player_selects_and_starts_with_the_mouse() {
    let mut app = game();
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Choose, "nothing is selected yet");
    click(&mut app, "Key fob");
    click(&mut app, "Veg-tan");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Bench);
    let start = UiAction::Start { item: "fob".into(), leather: "veg".into() };
    assert_eq!(app.world().resource::<Sent>().0, [start]);
}

#[test]
fn a_locked_item_does_not_start() {
    let mut app = game();
    click(&mut app, "Wallet");
    click(&mut app, "Veg-tan");
    click(&mut app, "Start work");
    assert_eq!(screens(&app).place(), Place::Choose);
    assert!(app.world().resource::<Sent>().0.is_empty());
}

#[test]
fn help_opens_only_when_the_player_asks() {
    let mut app = on_the_bench();
    assert!(!screens(&app).is_open(Panel::Help));
    click(&mut app, "Help");
    assert!(screens(&app).is_open(Panel::Help));
    click(&mut app, "Help");
    assert!(!screens(&app).is_open(Panel::Help));
    press_key(&mut app, KeyCode::F1);
    assert!(screens(&app).is_open(Panel::Help));
}

#[test]
fn a_panel_stops_clicks_to_the_screen_below() {
    let mut app = on_the_bench();
    let help = control(&mut app, "Help").unwrap();
    let position = middle(&mut app, help);
    app.world_mut().resource_mut::<Screens>().open(Panel::Menu);
    settle(&mut app);
    move_mouse(&mut app, position);
    mouse_button(&mut app, ButtonState::Pressed);
    mouse_button(&mut app, ButtonState::Released);
    assert_eq!(screens(&app).panels(), [Panel::Menu]);
}

#[test]
fn the_bench_gets_the_mouse_only_beside_the_sheets() {
    let mut app = on_the_bench();
    move_mouse(&mut app, Vec2::new(640.0, 360.0));
    assert!(!app.world().resource::<MouseOnUi>().0, "the middle of the bench is free");
    let help = control(&mut app, "Help").unwrap();
    let position = middle(&mut app, help);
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
        assert_ne!(focus_key(&app).as_deref(), Some("Help"), "the focus stays in the panel");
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
    let right = middle(&mut app, slider) + Vec2::new(200.0, 0.0);
    move_mouse(&mut app, right);
    mouse_button(&mut app, ButtonState::Pressed);
    mouse_button(&mut app, ButtonState::Released);
    let louder = app.world().get::<SliderValue>(slider).unwrap().0;
    assert!(louder > 75.0, "{louder}");

    // A different setting must keep the new volume.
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
fn a_shop_screen_can_be_filled_from_outside() {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().shop = true;
    settle(&mut app);
    click(&mut app, "Shop");
    let mut roots = app.world_mut().query::<(Entity, &ScreenRoot)>();
    let (root, _) =
        roots.iter(app.world()).find(|(_, r)| **r == ScreenRoot::Place(Place::Shop)).unwrap();
    let child = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    settle(&mut app);
    assert!(app.world().get_entity(child).is_ok(), "the screen keeps the new part");
}

/// Fills the tool book so that its list is higher than the window.
fn long_tool_book() -> App {
    let mut app = on_the_bench();
    app.world_mut().resource_mut::<ToolBook>().tools = (0..40)
        .map(|i| BookEntry { id: i.to_string(), name: format!("Tool {i}"), ..default() })
        .collect();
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
    let menu = control(&mut app, "Menu").unwrap();
    assert!(edge(&mut app, help, 1.0) < edge(&mut app, menu, -1.0));
}
