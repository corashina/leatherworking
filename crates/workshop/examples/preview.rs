//! Takes pictures of the workshop, the photo mode and the shelf without a window.
//! `cargo run -p workshop --example preview -- <folder> [names] [width]`
//! `names` is a list with commas, or `all`. See `SHOTS`. Other names:
//! `page_1` is a page of the shelf with all items of the game, in different leathers and colours.
//! `result:tote:bridle:thread=red+edge=black` and `photo:tote:bridle:` show any item.
//! `leather:tote:bridle:` shows any item on the leather screen. `SIDE=near` or `SIDE=back` turns
//! it. `TEXT=150` is the size of the text.
//! `THINGS=mug,flowers` puts things in the room. `SIMPLE=1` shows the simple room. `TIME=1` also measures the time of one frame. `PLAIN=1` leaves out the workshop, to compare.

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use craft::ecs::{Bench, CraftPlugin};
use craft::robot::{Player, Style, finish, gestures, play_step};
use craft::{Gesture, ItemWork};
use game_ui::nav::{ModelSide, ModelView};
use game_ui::view::{
    Catalog, ChangeView, Choice, ExerciseResult, ItemView, LeatherAbout, LeatherView, Notice,
    ResultView, Shelf, ShelfItem, SoldItem, Stages,
};
use game_ui::{Canvas, GameUiPlugin, Panel, Place, Screens, Settings};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, ContractPlugin, RoomThings, SceneReady};
use leather_data::{ColorUse, catalog};
use leather_render::{LeatherRenderPlugin, finished};
use workshop::{
    ItemPhoto, NewSmallPhoto, PhotoLook, SHELF_LAYER, ShelfModels, StandModel, WorkshopPlugin,
};

#[derive(Resource, Default)]
struct Saved(usize);

enum Show {
    /// From where to where the camera looks at the bench.
    Bench([f32; 3], [f32; 3]),
    /// The result screen with this item.
    Result(&'static str),
    /// This item at the result or in the photo mode.
    Item(Place, Box<ItemWork>),
    /// The result screen of this exercise after a player with small errors.
    Exercise(&'static str),
    Photo(PhotoLook),
    /// The number of items.
    Shelf(usize),
    /// A page of the shelf with all items. The first page is 0.
    Page(usize),
    /// The shelf with large items. Two items are sold.
    LargeShelf,
    /// The list of the sold items above that shelf.
    Sold,
}

const USUAL: PhotoLook = PhotoLook { focus: 0.0, blur: 0.3, window: 1.0, lamp: 1.0, turn: 0.0 };

const SHOTS: &[(&str, Show)] = &[
    ("work", Show::Bench([0.0, 16.0, 11.0], [0.0, 0.0, 0.0])),
    ("back", Show::Bench([2.0, 7.0, 26.0], [0.0, 3.0, 0.0])),
    ("left", Show::Bench([24.0, 9.0, 6.0], [0.0, 3.0, 0.0])),
    ("right", Show::Bench([-24.0, 9.0, 8.0], [0.0, 4.0, 0.0])),
    ("front", Show::Bench([-4.0, 9.0, -24.0], [0.0, 3.0, 0.0])),
    // The full room.
    ("room", Show::Bench([25.0, 58.0, 150.0], [-10.0, 32.0, -230.0])),
    ("room_left", Show::Bench([140.0, 55.0, 90.0], [-240.0, 25.0, -90.0])),
    ("room_right", Show::Bench([-130.0, 50.0, 100.0], [220.0, 5.0, -160.0])),
    ("room_front", Show::Bench([30.0, 60.0, -110.0], [20.0, 20.0, 300.0])),
    ("counter", Show::Bench([-30.0, 38.0, -60.0], [-40.0, 4.0, -230.0])),
    // The usual view behind the levels. See `tour_view`.
    ("tour", Show::Bench([15.0, 88.0, 112.0], [30.0, -20.0, -205.0])),
    ("room_sun", Show::Bench([95.0, 40.0, 40.0], [-120.0, 70.0, -230.0])),
    ("result_fob", Show::Result("key_fob")),
    ("result_holder", Show::Result("card_holder")),
    ("result_belt", Show::Result("belt")),
    ("result_satchel", Show::Result("satchel")),
    ("result_backpack", Show::Result("backpack")),
    ("result_wallet", Show::Result("folding_wallet")),
    ("straight_cut", Show::Exercise("practice_straight_cut")),
    ("round_cut", Show::Exercise("practice_round_cut")),
    ("stitch_line", Show::Exercise("practice_stitch_line")),
    ("holes", Show::Exercise("practice_holes")),
    ("stitch", Show::Exercise("practice_stitch")),
    ("round_holes", Show::Exercise("practice_round_holes")),
    ("skive", Show::Exercise("practice_skive")),
    ("edge", Show::Exercise("practice_edge")),
    ("dye", Show::Exercise("practice_dye")),
    ("letters", Show::Exercise("practice_letters")),
    ("photo", Show::Photo(USUAL)),
    ("photo_sharp", Show::Photo(PhotoLook { blur: 0.0, ..USUAL })),
    ("photo_near", Show::Photo(PhotoLook { focus: -0.8, blur: 0.8, ..USUAL })),
    ("photo_evening", Show::Photo(PhotoLook { window: 0.12, lamp: 1.7, ..USUAL })),
    ("photo_turned", Show::Photo(PhotoLook { turn: 110.0, ..USUAL })),
    ("shelf", Show::Shelf(6)),
    ("shelf_pages", Show::Shelf(11)),
    ("shelf_empty", Show::Shelf(0)),
    ("shelf_large", Show::LargeShelf),
    ("sold", Show::Sold),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folder = args.get(1).map_or("/tmp/workshop", |s| s).to_owned();
    let names = args.get(2).map_or("all", |s| s).to_owned();
    let width: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1280);
    std::fs::create_dir_all(&folder).expect("the folder for the pictures");
    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, LeatherRenderPlugin))
        .add_plugins(GameUiPlugin)
        .insert_resource(UiScale(width as f32 / 1280.0))
        .init_resource::<Saved>()
        .add_observer(|_: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| saved.0 += 1);
    if std::env::var_os("PLAIN").is_none() {
        app.add_plugins(WorkshopPlugin);
    }
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(
        width,
        width * 9 / 16,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let camera = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            BenchCamera,
            IsDefaultUiCamera,
            RenderLayers::default(),
            RenderTarget::Image(target.clone().into()),
        ))
        .id();
    let simple_room = std::env::var_os("SIMPLE").is_some();
    let text_size = std::env::var("TEXT").ok().and_then(|s| s.parse().ok()).unwrap_or(100);
    app.insert_resource(Settings { simple_room, text_size, less_motion: true, ..default() });
    app.insert_resource(Canvas(Vec2::new(1280.0, 720.0)));
    if let Ok(things) = std::env::var("THINGS") {
        app.insert_resource(RoomThings(things.split(',').map(Into::into).collect()));
    }
    app.finish();
    app.cleanup();

    let work = made("card_holder", "veg_tan", &Player::PERFECT);
    app.world_mut().insert_resource(ResultView {
        item: "Card holder".into(),
        quality: 91,
        ..default()
    });
    let usual =
        SHOTS.iter().filter(|(name, _)| names == "all" || names.split(',').any(|n| n == *name));
    let others: Vec<(String, Show)> = names
        .split(',')
        .filter_map(|name| Some((name.replace([':', '=', '+'], "_"), other(name)?)))
        .collect();
    let others = others.iter().map(|(name, show)| (name.as_str(), show));
    for (name, show) in usual.map(|(name, show)| (*name, show)).chain(others) {
        let world = app.world_mut();
        let mut layers = RenderLayers::default();
        match show {
            Show::Bench(from, to) => {
                world.insert_resource(Bench(work.clone()));
                // This place has a sheet over the full window, so take the picture without it.
                world.resource_mut::<Screens>().go(Place::Character);
                *world.get_mut::<Transform>(camera).unwrap() =
                    Transform::from_translation(Vec3::from_array(*from))
                        .looking_at(Vec3::from_array(*to), Vec3::Y);
            }
            Show::Result(item) => {
                world.insert_resource(Bench(made(item, "veg_tan", &Player::PERFECT)));
                world.resource_mut::<Screens>().go(Place::Result);
            }
            Show::Exercise(item) => {
                let work = uneven(item);
                let feedback = work.feedback();
                let change = |f: &craft::Finding| ChangeView {
                    text: f.text.clone(),
                    change: f.change.to_string(),
                };
                world.insert_resource(ResultView {
                    item: work.job().item.name.clone(),
                    quality: mean_score(&work),
                    exercise: Some(ExerciseResult {
                        good: feedback.best().map(|f| f.text.clone()),
                        good_is_marked: feedback.best().is_some_and(|f| !f.marks.is_empty()),
                        changes: feedback.first_changes().iter().map(change).collect(),
                        best_before: Some(68),
                    }),
                    ..default()
                });
                world.insert_resource(Bench(work));
                // The camera starts again from above.
                world.resource_mut::<Screens>().go(Place::Choose);
                app.update();
                app.world_mut().resource_mut::<Screens>().go(Place::Result);
            }
            Show::Item(Place::Leather, work) => {
                world.remove_resource::<Bench>();
                fill_leathers(world, work);
                world.resource_mut::<StandModel>().0 = Some(finished(work).item);
                world.resource_mut::<Screens>().go(Place::Leather);
            }
            Show::Item(place, work) => {
                world.insert_resource(Bench((**work).clone()));
                world.insert_resource(USUAL);
                world.resource_mut::<Screens>().go(*place);
            }
            Show::Page(page) => {
                fill_page(world, *page);
                world.resource_mut::<Screens>().go(Place::Shelf);
                layers = RenderLayers::layer(SHELF_LAYER);
            }
            Show::Photo(look) => {
                world.insert_resource(Bench(work.clone()));
                world.insert_resource(*look);
                world.resource_mut::<Screens>().go(Place::Photo);
            }
            Show::LargeShelf | Show::Sold => {
                fill_shelf(world, &LARGE, LARGE.len());
                sell_two(&mut app, &folder);
                let world = app.world_mut();
                let mut screens = world.resource_mut::<Screens>();
                screens.go(Place::Shelf);
                if matches!(show, Show::Sold) {
                    screens.open(Panel::Sold);
                }
                layers = RenderLayers::layer(SHELF_LAYER);
            }
            Show::Shelf(count) => {
                fill_shelf(world, &KINDS, *count);
                if *count > 8 {
                    // All tabs and all buttons.
                    let mut stages = world.resource_mut::<Stages>();
                    (stages.shop, stages.orders, stages.character) = (true, true, true);
                    let mut shelf = world.resource_mut::<Shelf>();
                    shelf.sold = vec![SoldItem::default(); 12];
                }
                world.resource_mut::<Screens>().go(Place::Shelf);
                layers = RenderLayers::layer(SHELF_LAYER);
            }
        }
        let world = app.world_mut();
        world.resource_mut::<Notice>().0 = None;
        world.insert_resource(ItemPhoto { item: Some(1), is_missing: false });
        world.entity_mut(camera).insert(layers);
        for _ in 0..600 {
            app.update();
            if app.world().resource::<SceneReady>().0 {
                break;
            }
        }
        // New shapes, new shader programs and the movement of the camera need time.
        let start = std::time::Instant::now();
        for i in 0..400 {
            app.update();
            if i > 7 && start.elapsed().as_secs_f32() > 2.5 {
                break;
            }
        }
        let path = format!("{folder}/{name}.png");
        let picture = app.world_mut().spawn(Screenshot::image(target.clone())).id();
        app.world_mut().entity_mut(picture).observe(save_to_disk(path));
        wait(&mut app);
        if std::env::var_os("TIME").is_some() {
            const FRAMES: usize = 10;
            let start = std::time::Instant::now();
            for _ in 0..FRAMES {
                app.update();
            }
            app.world_mut().spawn(Screenshot::image(target.clone()));
            wait(&mut app);
            let ms = start.elapsed().as_secs_f64() * 1000.0 / (FRAMES as f64 + 2.0);
            println!("{name}: about {ms:.0} ms");
        }
    }
}

/// Waits until the picture is ready, so all frames before it are drawn.
fn wait(app: &mut App) {
    let before = app.world().resource::<Saved>().0;
    while app.world().resource::<Saved>().0 == before {
        app.update();
    }
}

fn made(item: &str, leather: &str, player: &Player) -> ItemWork {
    let mut work = ItemWork::start(item, leather, "AB").expect("the item is in the data");
    finish(&mut work, player);
    work
}

/// The names that are not in `SHOTS`.
fn other(name: &str) -> Option<Show> {
    if let Some(page) = name.strip_prefix("page_") {
        return Some(Show::Page(page.parse::<usize>().ok()?.checked_sub(1)?));
    }
    let words: Vec<&str> = name.split(':').collect();
    let &[place, item, leather, style] = words.as_slice() else { return None };
    let place = match place {
        "result" => Place::Result,
        "photo" => Place::Photo,
        "leather" => Place::Leather,
        _ => return None,
    };
    Some(Show::Item(place, Box::new(styled(item, leather, &Style::parse(style)?))))
}

fn styled(item: &str, leather: &str, style: &Style) -> ItemWork {
    let mut work = ItemWork::start(item, leather, "AB").expect("the item is in the data");
    while work.step().is_some() {
        style.select(&mut work);
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).expect("the step is complete");
    }
    work
}

fn mean_score(work: &ItemWork) -> u8 {
    let s = work.part_scores();
    let all = [s.stitches, s.cuts, s.edges, s.holes, s.assembly, s.surface];
    let known: Vec<u32> = all.into_iter().flatten().map(u32::from).collect();
    (known.iter().sum::<u32>() / known.len().max(1) as u32) as u8
}

/// A player whose errors change along the work, as with a real hand.
fn uneven(exercise: &str) -> ItemWork {
    let mut work = ItemWork::start(exercise, "veg_tan", "AB").expect("the exercise is in the data");
    let wave = |i: usize, step: f32| (i as f32 * step).sin();
    while work.step().is_some() {
        for pass in 0..20 {
            for (i, gesture) in gestures(&work, &Player::PERFECT).into_iter().enumerate() {
                let push = 0.9 * wave(i, 0.055).max(0.0).powi(2);
                let gesture = match gesture {
                    Gesture::Follow { at } => {
                        Gesture::Follow { at: Point { x: at.x + push, y: at.y - push } }
                    }
                    Gesture::Hit { at, angle_rad, force } => Gesture::Hit {
                        at: Point { x: at.x + 0.5 * wave(i, 1.3), y: at.y + 0.4 * wave(i, 2.1) },
                        angle_rad: angle_rad + 0.25 * wave(i, 0.7).max(0.0),
                        force: force - 0.5 * wave(i, 0.9).max(0.0),
                    },
                    Gesture::Pull { .. } => Gesture::Pull { tension: 1.0 + 0.35 * wave(i, 1.1) },
                    Gesture::Cover { .. } if pass < 3 && wave(i, 0.05) > 0.96 => continue,
                    other => other,
                };
                let _ = work.apply(gesture);
            }
            if work.can_go_next() {
                break;
            }
        }
        work.apply(Gesture::NextStep).expect("the step is complete");
    }
    work
}

/// The names of the real data. `app` adds all facts.
fn fill_leathers(world: &mut World, work: &ItemWork) {
    let item = &work.job().item;
    let leathers = catalog().leathers.iter().map(|leather| LeatherView {
        id: leather.id.clone(),
        name: leather.name.clone(),
        about: LeatherAbout {
            kind: leather.name.clone(),
            look: Some(leather.look.clone()),
            used_for: leather.used_for.clone(),
            tip: leather.tip.clone(),
            firmness: leather.firmness,
            thickness_mm: Some(leather.thickness_mm),
            ..default()
        },
        ..default()
    });
    let item = ItemView { id: item.id.clone(), name: item.name.clone(), ..default() };
    let choice = Choice { item: Some(item.id.clone()), leather: Some(work.leather().into()) };
    world.insert_resource(Catalog { items: vec![item], leathers: leathers.collect(), ..default() });
    world.insert_resource(choice);
    world.resource_mut::<ModelView>().side = match std::env::var("SIDE").as_deref() {
        Ok("near") => ModelSide::Near,
        Ok("back") => ModelSide::Back,
        _ => ModelSide::Full,
    };
}

type Kind = (&'static str, &'static str, &'static str, &'static str);

const KINDS: [Kind; 6] = [
    ("card_holder", "Card holder", "veg_tan", "smooth veg-tan cowhide"),
    ("key_fob", "Key fob", "pull_up", "waxy pull-up cowhide"),
    ("folding_wallet", "Folding wallet", "veg_tan", "smooth veg-tan cowhide"),
    ("key_fob", "Key fob", "veg_tan", "smooth veg-tan cowhide"),
    ("folding_wallet", "Folding wallet", "carpincho", "carpincho"),
    ("card_holder", "Card holder", "pull_up", "waxy pull-up cowhide"),
];

const LARGE: [Kind; 6] = [
    ("satchel", "Satchel", "veg_tan", "smooth veg-tan cowhide"),
    ("belt", "Belt", "veg_tan", "smooth veg-tan cowhide"),
    ("backpack", "Backpack", "veg_tan", "smooth veg-tan cowhide"),
    ("tote", "Tote bag", "veg_tan", "smooth veg-tan cowhide"),
    ("satchel", "Satchel", "veg_tan", "smooth veg-tan cowhide"),
    ("belt", "Belt", "veg_tan", "smooth veg-tan cowhide"),
];

fn fill_shelf(world: &mut World, kinds: &[Kind], count: usize) {
    world.resource_mut::<ShelfModels>().0.clear();
    let mut items = Vec::new();
    for i in 0..count {
        let (item, name, leather, leather_name) = kinds[i % kinds.len()];
        let id = i.to_string();
        if !world.resource::<ShelfModels>().0.contains_key(&id) {
            let drawings = finished(&made(item, leather, &Player::PERFECT)).item;
            world.resource_mut::<ShelfModels>().0.insert(id.clone(), drawings);
        }
        items.push(ShelfItem {
            id,
            name: name.into(),
            leather: leather_name.into(),
            quality: 96 - 7 * (i % 6) as u8,
            ..default()
        });
    }
    world.insert_resource(Shelf { items, ..default() });
}

/// Eight items of the game on one page, each in one of its leathers and in its own colours.
fn fill_page(world: &mut World, page: usize) {
    const EACH: usize = 8;
    let mut all: Vec<_> = catalog().items.iter().collect();
    all.sort_by_key(|item| (item.tier, item.id.as_str()));
    world.resource_mut::<ShelfModels>().0.clear();
    let mut items = Vec::new();
    for (i, item) in all.into_iter().enumerate().skip(page * EACH).take(EACH) {
        let leather = &item.leathers[i * 5 % item.leathers.len()].leather;
        let color = |what: ColorUse, step: usize| {
            let known = catalog().colors_for(what);
            (what, known[i * step % known.len()].id.clone())
        };
        let colors = vec![
            color(ColorUse::Dye, 1),
            color(ColorUse::Thread, 4),
            color(ColorUse::Edge, 3),
            color(ColorUse::Metal, 1),
        ];
        let work = styled(&item.id, leather, &Style { colors, ..default() });
        world.resource_mut::<ShelfModels>().0.insert(item.id.clone(), finished(&work).item);
        items.push(ShelfItem {
            id: item.id.clone(),
            name: item.name.clone(),
            leather: catalog().leather(leather).map(|l| l.name.clone()).unwrap_or_default(),
            quality: 90,
            ..default()
        });
    }
    world.insert_resource(Shelf { items, ..default() });
}

/// The last two items are sold. Their small photos are also files.
fn sell_two(app: &mut App, folder: &str) {
    for i in [5, 4] {
        let world = app.world_mut();
        world.insert_resource(Bench(made(LARGE[i].0, LARGE[i].2, &Player::PERFECT)));
        world.resource_mut::<Screens>().go(Place::Result);
        world.insert_resource(ItemPhoto { item: Some(i as u32), is_missing: true });
        let photo = loop {
            app.update();
            let mut new = app.world_mut().resource_mut::<Messages<NewSmallPhoto>>();
            if let Some(photo) = new.drain().next() {
                break photo;
            }
        };
        println!("the small photo of the {} has {} bytes", LARGE[i].0, photo.png.len());
        std::fs::write(format!("{folder}/small_{}.png", LARGE[i].0), &photo.png).expect("the file");
        let image = Image::from_buffer(
            &photo.png,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            RenderAssetUsages::RENDER_WORLD,
        );
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(image.expect("a PNG"));
        let mut shelf = app.world_mut().resource_mut::<Shelf>();
        let item = shelf.items.pop().expect("the shelf has all items");
        shelf.sold.push(SoldItem {
            name: item.name,
            leather: item.leather,
            quality: item.quality,
            picture: Some(picture),
            price: 90 + 14 * i as u32,
            buyer: if i == 4 { "Rosa".into() } else { "the shop".into() },
        });
        app.world_mut().insert_resource(ItemPhoto::default());
    }
}
