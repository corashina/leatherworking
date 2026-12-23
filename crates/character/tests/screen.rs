//! Uses the character screen without a window or a graphics card.

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::ui_widgets::{Activate, SliderValue, ValueChange};
use bevy::winit::WinitPlugin;
use character::look::*;
use character::worn::WornItems;
use character::{BodySize, Character, CharacterScreenPlugin, OnShelf, PlayerLook, Wardrobe};
use craft::ItemWork;
use craft::robot::{Player, finish};
use game_ui::widgets::{FocusKey, Selected};
use game_ui::{GameUiPlugin, Place, Screens};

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
    app.add_plugins(plugins).add_plugins((GameUiPlugin, CharacterScreenPlugin));
    app.world_mut().spawn(Camera2d);
    app.finish();
    app.cleanup();
    app.world_mut().resource_mut::<Screens>().go(Place::Character);
    settle(&mut app);
    app
}

fn settle(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

fn control(app: &mut App, key: &str) -> Entity {
    let mut keys = app.world_mut().query::<(Entity, &FocusKey)>();
    let found: Vec<_> = keys.iter(app.world()).filter(|(_, k)| k.0 == key).collect();
    assert_eq!(found.len(), 1, "controls with the key {key}");
    found[0].0
}

fn click(app: &mut App, key: &str) {
    let entity = control(app, key);
    app.world_mut().trigger(Activate { entity });
    settle(app);
    let again = control(app, key);
    assert!(app.world().get::<Selected>(again).is_some(), "{key} is selected");
}

fn slide(app: &mut App, key: &str, value: f32) {
    let source = control(app, key);
    app.world_mut().trigger(ValueChange { source, value, is_final: true });
    settle(app);
    assert_eq!(app.world().get::<SliderValue>(source).map(|v| v.0), Some(value), "{key}");
}

fn look(app: &App) -> &Look {
    &app.world().resource::<PlayerLook>().0
}

fn cameras(app: &mut App) -> usize {
    app.world_mut().query::<&Camera3d>().iter(app.world()).count()
}

fn other_camera_is_active(app: &mut App) -> bool {
    let mut cameras = app.world_mut().query_filtered::<&Camera, With<Camera2d>>();
    cameras.single(app.world()).unwrap().is_active
}

#[test]
fn a_slider_changes_the_character() {
    let mut app = game();
    let height = |app: &mut App| {
        app.world_mut().query::<&BodySize>().single(app.world()).expect("one character").height
    };
    let before = height(&mut app);
    slide(&mut app, "height", 1.0);
    assert!(height(&mut app) > before + 5.0);
    let mut characters = app.world_mut().query::<&Character>();
    assert_eq!(characters.single(app.world()).unwrap().0, *look(&app));
}

#[test]
fn each_tab_has_its_sliders_and_no_key_is_there_twice() {
    let mut app = game();
    let tabs = [
        ("tab Body", Group::Body),
        ("tab Head", Group::Head),
        ("tab Eyes", Group::Eyes),
        ("tab Nose", Group::Nose),
        ("tab Mouth", Group::Mouth),
        ("tab Ears", Group::Ears),
    ];
    for (tab, group) in tabs {
        click(&mut app, tab);
        for slider in SLIDERS.iter().filter(|s| s.group == group) {
            slide(&mut app, slider.id, slider.high);
        }
    }
    for slider in SLIDERS {
        assert_eq!(look(&app).values.get(slider), slider.high, "{}", slider.id);
    }
}

#[test]
fn the_start_values_come_back() {
    let mut app = game();
    slide(&mut app, "weight", 0.8);
    let button = control(&mut app, "Use the start values");
    app.world_mut().trigger(Activate { entity: button });
    settle(&mut app);
    assert_eq!(*look(&app), Look::default());
    let slider = control(&mut app, "weight");
    assert_eq!(app.world().get::<SliderValue>(slider).unwrap().0, 0.0);
}

#[test]
fn a_dress_takes_the_place_of_top_and_trousers() {
    let mut app = game();
    click(&mut app, "tab Clothes");
    click(&mut app, "dress Long dress");
    assert_eq!(look(&app).outfit.wear, Wear::Dress(Dress::Long));
    click(&mut app, "bottom Shorts");
    assert_eq!(look(&app).outfit.wear, Wear::Parts { top: Top::Tee, bottom: Bottom::Shorts });
    click(&mut app, "top Vest");
    assert_eq!(look(&app).outfit.wear, Wear::Parts { top: Top::Vest, bottom: Bottom::Shorts });
}

#[test]
fn each_hair_style_can_be_selected() {
    let mut app = game();
    click(&mut app, "tab Hair");
    for &hair in Hair::ALL {
        click(&mut app, &format!("hair {}", hair.label()));
        assert_eq!(look(&app).hair, hair);
    }
    click(&mut app, "facial hair Goatee");
    assert_eq!(look(&app).facial_hair, FacialHair::Goatee);
}

#[test]
fn the_character_wears_an_item_from_the_shelf() {
    let mut app = game();
    let item = |id, item: &str| OnShelf { id, item: item.into(), label: "Belt".into() };
    let items = vec![item(3, "belt"), item(5, "belt"), item(7, "card_holder")];
    app.world_mut().resource_mut::<Wardrobe>().set(items);
    click(&mut app, "tab Leather");
    click(&mut app, "wear 3 Belt");
    click(&mut app, "wear 5 Belt");
    assert_eq!(look(&app).worn, [5]);
    let wanted = |app: &App| app.world().resource::<Wardrobe>().wanted(look(app));
    assert_eq!(wanted(&app), Some(5));
    let mut work = ItemWork::start("belt", "veg_tan", "AB").unwrap();
    finish(&mut work, &Player::PERFECT);
    app.world_mut().resource_mut::<Wardrobe>().give(5, Some(&work));
    settle(&mut app);
    assert_eq!(wanted(&app), None);
    let mut worn = app.world_mut().query::<&WornItems>();
    assert_eq!(worn.single(app.world()).unwrap().0.len(), 1);
    click(&mut app, "Waist None");
    assert!(look(&app).worn.is_empty());
    assert!(worn.single(app.world()).unwrap().0.is_empty());
}

#[test]
fn a_makeup_colour_shows_at_once() {
    let mut app = game();
    click(&mut app, "tab Colours");
    click(&mut app, "Lipstick berry");
    assert!(look(&app).colors.lipstick > 0.0);
}

#[test]
fn only_one_camera_of_the_window_works() {
    let mut app = game();
    assert_eq!(cameras(&mut app), 1);
    assert!(!other_camera_is_active(&mut app));
    app.world_mut().resource_mut::<Screens>().go(Place::Choose);
    settle(&mut app);
    assert_eq!(cameras(&mut app), 0);
    assert!(other_camera_is_active(&mut app));
    app.world_mut().resource_mut::<Screens>().go(Place::Character);
    settle(&mut app);
    assert_eq!(cameras(&mut app), 1);
    assert_eq!(app.world_mut().query::<&Character>().iter(app.world()).count(), 1);
}
