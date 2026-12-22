//! Shows the character screen with the shared look.
//!
//! `cargo run -p character --example screen` opens a window.
//! `cargo run -p character --example screen -- <folder> [width height text_size]` saves a picture
//! of each tab, without a window.

use std::path::PathBuf;

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::ui_widgets::Activate;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use character::CharacterScreenPlugin;
use game_ui::widgets::FocusKey;
use game_ui::{GameUiPlugin, Place, Screens, Settings, theme};

const TABS: [&str; 9] =
    ["Body", "Head", "Eyes", "Nose", "Mouth", "Ears", "Hair", "Colours", "Clothes"];
/// The time for each tab. The shaders need more time before the first picture.
const FIRST_SECONDS: f32 = 8.0;
const SECONDS: f32 = 1.5;

#[derive(Resource)]
struct Capture {
    folder: PathBuf,
    target: Handle<Image>,
    size: UVec2,
    next: usize,
    time: f32,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number =
        |i: usize, standard: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(standard);
    let mut app = App::new();
    if let Some(folder) = args.first() {
        std::fs::create_dir_all(folder).expect("the folder must be writable");
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::default());
        let size = UVec2::new(number(1, 1280), number(2, 720));
        let target = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
        let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
        app.insert_resource(Capture { folder: folder.into(), target, size, next: 0, time: 0.0 })
            .add_systems(PostUpdate, use_target)
            .add_systems(Update, capture);
    } else {
        // In a browser, this uses the page of the game.
        let window =
            Window { canvas: Some("#game".into()), fit_canvas_to_parent: true, ..default() };
        app.add_plugins(
            DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }),
        );
    }
    app.add_plugins((GameUiPlugin, CharacterScreenPlugin)).add_systems(
        Startup,
        |mut screens: ResMut<Screens>, mut commands: Commands| {
            screens.go(Place::Character);
            // The other screens use this camera.
            commands.spawn(Camera2d);
        },
    );
    if !args.is_empty() {
        app.world_mut().resource_mut::<Settings>().text_size = number(3, 100) as u16;
    }
    app.run();
}

/// There is no window, so the camera of the screen gets a picture as its target.
fn use_target(
    mut commands: Commands,
    capture: Res<Capture>,
    cameras: Query<Entity, Added<Camera3d>>,
    mut scale: ResMut<UiScale>,
) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert((RenderTarget::Image(capture.target.clone().into()), IsDefaultUiCamera));
        scale.0 = theme::scale_for(capture.size.as_vec2());
    }
}

fn capture(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut capture: ResMut<Capture>,
    mut exit: MessageWriter<AppExit>,
) {
    capture.time += time.delta_secs().min(0.5);
    if capture.time < if capture.next == 0 { FIRST_SECONDS } else { SECONDS } {
        return;
    }
    capture.time = 0.0;
    let Some(tab) = TABS.get(capture.next) else {
        exit.write(AppExit::Success);
        return;
    };
    let file = capture.folder.join(format!("{}.png", tab.to_lowercase()));
    commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(file)).observe(
        |_: On<bevy::render::view::screenshot::ScreenshotCaptured>,
         mut commands: Commands,
         keys: Query<(Entity, &FocusKey)>,
         capture: Res<Capture>| {
            let next = TABS.get(capture.next).map(|tab| format!("tab {tab}"));
            if let Some((entity, _)) = keys.iter().find(|(_, k)| Some(&k.0) == next.as_ref()) {
                commands.trigger(Activate { entity });
            }
        },
    );
    capture.next += 1;
}
