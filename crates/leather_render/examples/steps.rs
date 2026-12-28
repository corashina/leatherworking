//! Draws any step of any item without a window, and saves pictures.
//! `cargo run -p leather_render --example steps -- [folder] [width] item:leather:step:part[:view]...`
//! `step` can be `end`. With `step+1`, the first part of the step is complete. `part` is the part
//! of this work that is done, 0 to 1.
//! `leather+dye=black+thread=red` also selects colours. See `craft::robot::Style`.
//! `view`: `all` (default), `near`, `low`, `corner`, `toe`, `side`, `back`, `bench` or `work`. `shelf` shows only the finished item.
//! With `EXAMPLE=1`, the see-through tool of "show me" is at the next place.
//! With `COAT=gold`, `blue` or `red`, the leather has the colour of a special piece of rush mode.
//! With `RULER=1`, the ruler lies along the straight line that is nearest to the next place.

use std::path::Path;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use craft::ecs::{Bench, Coat, CraftPlugin, HeldTool};
use craft::robot::{Player, Style, gestures, play_step};
use craft::{Gesture, ItemWork};
use leather_core::Point;
use leather_core::ecs::{
    BenchCamera, ContractPlugin, Example, Ruler, RulerPlace, SceneReady, ToolPose, to_world,
};
use leather_render::{Drawings, LeatherRenderPlugin, PieceDrawing, finished};

#[derive(Resource, Default)]
struct Saved(usize);

/// The ruler is behind the line for a camera at the front of the bench.
fn lay_ruler(work: &ItemWork) -> Option<RulerPlace> {
    let next = work.next_place()?.at;
    let lines = work.target().straights(work.step()?.action.kind(), work.active_piece()?);
    let away = |line: &craft::Straight| line.nearest(next).distance(next);
    let line = lines.into_iter().min_by(|a, b| away(a).total_cmp(&away(b)))?;
    let front = Point { x: 0.0, y: -300.0 };
    let turn = if line.place_of(front).1 < 0.0 { 0.0 } else { std::f32::consts::PI };
    let at = line.at(line.length_mm() / 2.0);
    Some(RulerPlace { at, angle_rad: line.angle_rad() + turn })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, width, shots @ ..] = &args[..] else {
        panic!("give a folder, a width and one or more item:leather:step:part");
    };
    let width: u32 = width.parse().expect("the width is a number");
    std::fs::create_dir_all(folder).expect("the folder for the pictures");

    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, LeatherRenderPlugin))
        .init_resource::<Saved>()
        .add_observer(|_: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| saved.0 += 1);
    app.insert_resource(match std::env::var("COAT").as_deref() {
        Ok("gold") => Coat::Gold,
        Ok("blue") => Coat::Blue,
        Ok("red") => Coat::Red,
        _ => Coat::None,
    });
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

    for shot in shots {
        let words: Vec<&str> = shot.split(':').collect();
        let [item, leather, step, part, view @ ..] = &words[..] else {
            panic!("{shot}: give item:leather:step:part");
        };
        let part = part.parse().expect("the part is a number");
        let work = play(item, leather, step, part);
        let item_pieces: Vec<String> = match work.step() {
            None => finished(&work).item.pieces.into_iter().map(|p| p.id).collect(),
            Some(_) => Vec::new(),
        };
        if std::env::var("RULER").is_ok() {
            let lies = lay_ruler(&work);
            app.world_mut().insert_resource(Ruler { on: true, lies, guides: false });
        }
        if std::env::var("EXAMPLE").is_ok() {
            let tool = work.tool().map(Into::into);
            let next = work.next_place();
            // The player holds the same tool.
            app.world_mut().insert_resource(HeldTool(tool.clone()));
            app.update();
            app.update();
            let pose = next.map_or_else(ToolPose::default, |next| ToolPose {
                visible: true,
                at: next.at,
                angle_rad: next.angle_rad,
                lift_mm: 3.0,
                effort: 0.0,
            });
            app.world_mut().insert_resource(Example { tool, pose });
        }
        if view.first() == Some(&"shelf") {
            app.world_mut().remove_resource::<Bench>();
            app.world_mut().insert_resource(finished(&work).item);
        } else {
            app.world_mut().insert_resource(Bench(work));
        }
        // The drawings of a new item come in the next frame.
        app.update();
        app.update();
        let view = view.first().copied().unwrap_or("all");
        let (from, to) = look(app.world().resource::<Drawings>(), &item_pieces, view);
        *app.world_mut().get_mut::<Transform>(camera).unwrap() =
            Transform::from_translation(from).looking_at(to, Vec3::Y);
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
        let leather = leather.replace(['+', '='], "-");
        let path = Path::new(folder).join(format!("{item}-{leather}-{step}-{part}-{view}.png"));
        let before = app.world().resource::<Saved>().0;
        app.world_mut().spawn(Screenshot::image(target.clone())).observe(save_to_disk(path));
        while app.world().resource::<Saved>().0 == before {
            app.update();
        }
    }
}

/// The camera and the point that it looks at. The active piece is the first piece.
/// `complete`: the pieces of the complete item. Empty while there is work.
fn look(drawings: &Drawings, complete: &[String], view: &str) -> (Vec3, Vec3) {
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    let count = if view == "bench" { drawings.pieces.len() } else { 1 };
    for piece in drawings.pieces.iter().take(count) {
        for p in &piece.view.outline {
            let at = piece.place.transform_point(to_world(*p, 0.0)).into();
            (low, high) = (low.min(at), high.max(at));
        }
    }
    if !complete.is_empty() {
        let is_in = |p: &&PieceDrawing| complete.contains(&p.id);
        let pieces = drawings.pieces.iter().filter(is_in).cloned().collect();
        (low, high) = Drawings { pieces, ..default() }.bounds().unwrap_or((low, high));
    }
    let middle = low.midpoint(high);
    let far = if complete.is_empty() { 1.0 } else { 1.5 };
    let size = (high - low).max_element().max(1.0) * far;
    let front = Vec3::new(low.x + (high.x - low.x) * 0.3, middle.y, high.z - 0.6);
    match view {
        "near" => (front + Vec3::new(0.0, 3.6, 2.6), front),
        "corner" => {
            let corner = Vec3::new(high.x * 0.45, high.y, low.z + 6.0);
            (corner + Vec3::new(3.0, 14.0, 9.0), corner)
        }
        "toe" => {
            let toe = Vec3::new(high.x * 0.5, low.y + 0.25, high.z);
            (toe + Vec3::new(-4.0, 6.0, 12.0), toe)
        }
        "low" => (front + Vec3::new(-1.2, 1.0, 2.4), front),
        "work" => {
            // The same view as the first view of the player.
            let (half, lens) = ((high - low) / 2.0 + 1.0, Vec2::new(0.736, 0.414));
            let (sin, cos) = 0.98f32.sin_cos();
            let far = (half.x / lens.x).max(half.z * sin / lens.y) + half.z * cos;
            (middle + Vec3::new(0.0, sin, cos) * far, middle)
        }
        "back" => (middle + Vec3::new(-0.35, 0.45, -0.95) * size, middle),
        "side" | "shelf" => (middle + Vec3::new(-0.55, 0.45, 0.85) * size, middle),
        _ => (middle + Vec3::new(-0.2, 1.1, 0.75) * size, middle),
    }
}

fn play(item: &str, leather: &str, step: &str, part: f32) -> ItemWork {
    let (step, parts) = step.split_once('+').unwrap_or((step, "0"));
    let (leather, style) = leather.split_once('+').unwrap_or((leather, ""));
    let style = Style::parse(style).expect("the style is `use=color`");
    let mut work = ItemWork::start(item, leather, "AB").unwrap();
    while work.step().is_some_and(|s| s.id != step) {
        style.select(&mut work);
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    for _ in 0..parts.parse().expect("the number of complete parts") {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    style.select(&mut work);
    while work.step().is_some() && work.progress() < part {
        for gesture in gestures(&work, &Player::PERFECT) {
            if work.progress() < part {
                work.apply(gesture).unwrap();
            }
        }
    }
    work
}
