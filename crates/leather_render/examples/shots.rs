//! Draws the sample and items in different steps without a window, and saves pictures.
//! `cargo run -p leather_render --example shots -- [folder] [states] [width] [views]`
//! The view `cutout` is the view `card` without the bench. Its background is transparent.
//! `states` and `views` are lists with commas, or `all`: `/tmp/shots whole,stitched 1600 near,low`.

use std::path::Path;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use craft::ecs::{Bench, CraftPlugin, HeldTool};
use craft::robot::{Player, gestures, play_step};
use craft::{Gesture, ItemWork, PieceView};
use leather_core::ecs::{BenchCamera, ContractPlugin, SceneReady, ToolPose};
use leather_core::{BenchEvent, PieceRecord, PieceSpec, Point, angle_along};
use leather_render::{
    Drawings, Extra, LampLight, LampPlace, LeatherLook, LeatherRenderPlugin, PieceDrawing, Table,
};

#[derive(Resource, Default)]
struct Saved(usize);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folder = args.get(1).map_or("/tmp/shots", |s| s).to_owned();
    let wanted = |place: usize, name: &str| {
        args.get(place).is_none_or(|list| list == "all" || list.split(',').any(|item| item == name))
    };
    let width: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(960);
    std::fs::create_dir_all(&folder).expect("the folder for the pictures");

    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, LeatherRenderPlugin))
        .init_resource::<Saved>()
        .add_observer(|_: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| saved.0 += 1);
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(
        width,
        width * 9 / 16,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let camera = app
        .world_mut()
        .spawn((Camera3d::default(), BenchCamera, RenderTarget::Image(target.clone().into())))
        .id();
    app.finish();
    app.cleanup();

    let mut shots = Vec::new();
    for state in ["whole", "cutting", "cut", "punched", "stitched"] {
        if wanted(2, state) {
            shots.push((state, None));
        }
    }
    for item in ITEMS {
        if wanted(2, item.0) {
            shots.push((item.0, Some(item)));
        }
    }
    // `card:satchel:veg_tan` is a finished item. `card:satchel:veg_tan:cut:0.5` is during a step.
    let cards: Vec<Shot> = args
        .get(2)
        .into_iter()
        .flat_map(|list| list.split(','))
        .filter_map(|text| {
            let mut words = text.strip_prefix("card:")?.split(':').map(|w| &*w.to_owned().leak());
            let (item, leather) = (words.next()?, words.next()?);
            let step = words.next().unwrap_or("end");
            let part = words.next().map_or(0.0, |part| part.parse().expect("a number"));
            let name = if step == "end" { item } else { &*format!("{item}_{step}").leak() };
            Some((name, item, leather, step, part, [0.0; 3]))
        })
        .collect();
    shots.extend(cards.iter().map(|card| (card.0, Some(card))));
    let mut lamp = None;
    for (state, item) in shots {
        let world = app.world_mut();
        *world.resource_mut::<ToolPose>() = ToolPose::default();
        if let Some((_, id, leather, step, part, _)) = item {
            world.insert_resource(Bench(play(id, leather, step, *part)));
        } else {
            let (record, pose, tool) = prepare(state);
            world.resource_mut::<Drawings>().pieces = vec![drawing(&record)];
            *world.resource_mut::<ToolPose>() = pose;
            world.resource_mut::<HeldTool>().0 = Some(tool.into());
        }
        let near =
            if state == "whole" { Vec3::new(1.0, 0.2, 0.6) } else { Vec3::new(0.0, 0.2, 1.7) };
        let mut views = [
            ("full", Vec3::new(0.0, 9.0, 6.0), Vec3::ZERO),
            ("near", near + Vec3::new(0.0, 3.0, 2.0), near),
            ("low", Vec3::new(-2.6, 1.0, 4.6), Vec3::new(-0.4, 0.15, 1.4)),
        ];
        if let Some((_, _, _, _, _, near)) = item {
            let near = Vec3::from_array(*near);
            views = [
                ("full", Vec3::new(0.0, 24.0, 14.0), Vec3::new(0.0, 0.0, 0.6)),
                ("near", near + Vec3::new(0.0, 3.6, 2.6), near),
                ("low", near + Vec3::new(-1.2, 0.9, 2.2), near),
            ];
        }
        let mut views = views.to_vec();
        if args.get(4).is_some_and(|list| list.contains("card") || list == "cutout") {
            // The drawings of a new item come in the next frame.
            app.update();
            app.update();
            let (name, from, to) = card_view(app.world().resource::<Drawings>());
            views.extend([(name, from, to), ("cutout", from, to)]);
            lift_lamp(app.world_mut(), &mut lamp);
        }
        for (view, from, to) in views {
            if !wanted(4, view) {
                continue;
            }
            *app.world_mut().get_mut::<Transform>(camera).unwrap() =
                Transform::from_translation(from).looking_at(to, Vec3::Y);
            let cutout = view == "cutout";
            hide_bench(app.world_mut(), cutout);
            for _ in 0..600 {
                app.update();
                if app.world().resource::<SceneReady>().0 {
                    break;
                }
            }
            // The new shapes and the shader of a new leather need some frames.
            for _ in 0..25 {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let path = Path::new(&folder).join(format!("{state}-{view}.png"));
            let before = app.world().resource::<Saved>().0;
            let mut screenshot = app.world_mut().spawn(Screenshot::image(target.clone()));
            if cutout {
                screenshot.observe(move |captured: On<ScreenshotCaptured>| {
                    let image = captured.image.clone().try_into_dynamic().expect("a picture");
                    image.to_rgba8().save(&path).expect("the file of the picture");
                });
            } else {
                screenshot.observe(save_to_disk(path));
            }
            while app.world().resource::<Saved>().0 == before {
                app.update();
            }
        }
    }
}

fn hide_bench(world: &mut World, hide: bool) {
    let mut tables = world.query_filtered::<&mut Visibility, With<Table>>();
    for mut table in tables.iter_mut(world) {
        *table = if hide { Visibility::Hidden } else { Visibility::Inherited };
    }
    if hide {
        world.insert_resource(ClearColor(Color::NONE));
    }
}

/// The lamp must not be too near to a tall item. The game does the same.
fn lift_lamp(world: &mut World, usual: &mut Option<LampPlace>) {
    let top = world.resource::<Drawings>().bounds().expect("an item").1.y;
    let mut lamps = world.query_filtered::<(&mut SpotLight, &mut Transform), With<LampLight>>();
    let (mut light, mut place) = lamps.single_mut(world).expect("one lamp");
    let usual = usual.get_or_insert_with(|| LampPlace::of(&light, &place));
    usual.move_away(top, &mut light, &mut place);
}

/// A view of the full item, for the pictures on the first screen. The middle square has the item.
fn card_view(drawings: &Drawings) -> (&'static str, Vec3, Vec3) {
    let (low, high) = drawings.bounds().expect("an item");
    let middle = low.midpoint(high);
    let size = (high - low).length();
    ("card", middle + Vec3::new(-0.35, 1.0, 0.85) * size * 1.02, middle)
}

/// Name, item, leather, step, the part of the step that is done (less than 0: from the middle of the
/// path), and the place for a near view.
type Shot = (&'static str, &'static str, &'static str, &'static str, f32, [f32; 3]);

const ITEMS: &[Shot] = &[
    ("layout", "card_holder", "veg_tan", "choose", 0.6, [0.0, 0.1, 0.0]),
    ("wet", "key_fob", "veg_tan", "stamp", 0.7, [3.5, 0.2, 0.0]),
    ("letters", "key_fob", "veg_tan", "dye", 0.0, [3.5, 0.2, 0.0]),
    ("dye", "key_fob", "veg_tan", "dye", 0.3, [0.0, 0.2, 0.0]),
    ("bevel", "key_fob", "veg_tan", "bevel", 0.5, [0.0, 0.2, 1.2]),
    ("burnish", "key_fob", "veg_tan", "burnish", 0.5, [0.0, 0.2, 1.2]),
    ("burnish_end", "key_fob", "veg_tan", "burnish", -0.2, [6.0, 0.2, 0.0]),
    ("holes", "key_fob", "veg_tan", "fold", 0.0, [-1.4, 0.2, 0.0]),
    ("folded", "key_fob", "veg_tan", "rivets", 0.5, [-1.0, 0.0, 0.0]),
    ("fob", "key_fob", "veg_tan", "end", 0.0, [1.0, 0.0, 0.0]),
    ("fob_soft", "key_fob", "carpincho", "end", 0.0, [2.5, 0.2, 0.3]),
    ("tag_cut", "luggage_tag", "veg_tan", "cut", 1.0, [-10.0, 0.0, 0.0]),
    ("tag", "luggage_tag", "veg_tan", "end", 0.0, [3.5, 0.1, 0.0]),
    ("wallet_closed", "folding_wallet", "veg_tan", "end", 0.0, [1.0, 0.0, 3.6]),
    ("pull_up", "card_holder", "pull_up", "end", 0.0, [-3.0, 0.3, 2.0]),
    ("carpincho", "card_holder", "carpincho", "end", 0.0, [-3.0, 0.3, 2.0]),
    ("swatch_veg_tan", "card_holder", "veg_tan", "dye", 0.0, [-1.5, 0.1, 1.0]),
    ("swatch_pull_up", "card_holder", "pull_up", "bevel_tops", 0.0, [-1.5, 0.1, 1.0]),
    ("swatch_carpincho", "card_holder", "carpincho", "fold_tops", 0.0, [-1.5, 0.1, 1.0]),
    ("rivets", "key_fob", "pull_up", "end", 0.0, [1.0, 0.0, 0.0]),
    ("skive", "card_holder", "carpincho", "skive_turns", 0.6, [-3.6, 0.1, 3.0]),
    ("cutting_holder", "card_holder", "veg_tan", "cut", 0.1, [-4.0, 0.1, 3.4]),
    ("glue", "card_holder", "veg_tan", "glue_pockets", 0.4, [-3.6, 0.1, 2.0]),
    ("punch", "card_holder", "veg_tan", "punch_rim", 0.5, [-3.6, 0.3, 3.2]),
    ("stitch", "card_holder", "veg_tan", "stitch_rim", 0.6, [-3.6, 0.3, 3.2]),
    ("holder", "card_holder", "pull_up", "end", 0.0, [-3.6, 0.3, 3.2]),
    ("paint", "card_holder", "goatskin", "end", 0.0, [-3.6, 0.3, 3.2]),
    ("wallet", "folding_wallet", "veg_tan", "stitch_rim", 0.5, [-9.0, 0.1, 3.6]),
    ("wallet_end", "folding_wallet", "carpincho", "fold", 0.0, [-1.0, 0.3, 3.6]),
];

fn play(item: &str, leather: &str, step: &str, part: f32) -> ItemWork {
    let mut work = ItemWork::start(item, leather, "AÑB").unwrap();
    while work.step().is_some_and(|s| s.id != step) {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    if part < 0.0 {
        let all = gestures(&work, &Player::PERFECT);
        let middle = all.len() * 2 / 5;
        for gesture in all.into_iter().skip(middle) {
            if work.progress() < -part {
                work.apply(gesture).unwrap();
            }
        }
    }
    while work.step().is_some() && work.progress() < part {
        for gesture in gestures(&work, &Player::PERFECT) {
            if work.progress() < part {
                work.apply(gesture).unwrap();
            }
        }
    }
    work
}

/// The sample of stage 0. Its look must stay the same.
fn drawing(r: &PieceRecord) -> PieceDrawing {
    let at = |i: usize| r.holes[i].at;
    let cutting = r.step == leather_core::Step::Cut;
    let view = PieceView {
        outline: r.outline_after_cut(),
        thickness_mm: r.spec.thickness_mm,
        cut_so_far: if cutting { vec![r.cut.clone()] } else { Vec::new() },
        cut_free: !cutting,
        holes: r.holes.clone(),
        stitches: r.stitches.iter().map(|s| (at(s.from), at(s.to), s.tension)).collect(),
        ..default()
    };
    PieceDrawing {
        id: "sample".into(),
        view,
        extra: Extra::default(),
        look: LeatherLook::VEG_TAN,
        place: Isometry3d::IDENTITY,
    }
}

fn prepare(state: &str) -> (PieceRecord, ToolPose, &'static str) {
    let mut r = PieceRecord::new(PieceSpec::sample());
    let mut pose = ToolPose::default();
    if state == "whole" {
        return (r, pose, "craft_knife");
    }
    let line = r.spec.cut_line.clone();
    let wave = |p: &Point| Point { x: p.x, y: p.y + 0.25 * (p.x * 0.21).sin() };
    let count = if state == "cutting" { 48 } else { line.len() };
    for p in &line[..count] {
        r.apply(BenchEvent::CutTo(wave(p))).unwrap();
    }
    if state == "cutting" {
        let angle_rad = angle_along(&line, 47.0);
        let at = *r.cut.last().unwrap();
        pose = ToolPose { visible: true, at, angle_rad, lift_mm: -1.8, effort: 1.0 };
        return (r, pose, "craft_knife");
    }
    r.apply(BenchEvent::CutDone).unwrap();
    let holes = match state {
        "cut" => 0,
        "punched" => 11,
        _ => r.spec.hole_count(),
    };
    for i in 0..holes {
        let force = if i == 7 { 0.35 } else { 1.0 };
        let (at, angle_rad) = (r.spec.hole_target(i), r.spec.hole_target_angle(i));
        r.apply(BenchEvent::Punch { at, angle_rad, force }).unwrap();
    }
    if state == "punched" {
        let at = r.next_hole().unwrap();
        let angle_rad = r.next_hole_angle();
        pose = ToolPose { visible: true, at, angle_rad, lift_mm: 1.5, effort: 0.0 };
    }
    if state == "stitched" {
        for i in 0..12 {
            r.apply(BenchEvent::Stitch { tension: if i == 7 { 0.35 } else { 1.0 } }).unwrap();
        }
    }
    (r, pose, if state == "punched" { "stitching_chisel_4mm" } else { "harness_needles" })
}
