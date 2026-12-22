//! Joins the crates and starts the game.

mod probe;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use bevy::winit::WinitSettings;
use leather_core::PieceRecord;
use leather_core::ecs::{BenchCamera, BenchInput, BenchSet, ContractPlugin, Work};

fn main() {
    let window = Window {
        title: "Leather sample".into(),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        // The page stops only the context menu and scrolling. Keys such as F5 continue to work.
        prevent_default_event_handling: false,
        ..default()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), ..default() })
                // All files are in the program, so there are no meta files to load.
                .set(AssetPlugin { meta_check: AssetMetaCheck::Never, ..default() }),
        )
        // Draw at full speed also without focus. Then `data-fps` stays correct.
        .insert_resource(WinitSettings::continuous())
        .add_plugins((ContractPlugin, RecordPlugin, probe::ProbePlugin))
        .add_plugins((
            bench::BenchPlugin,
            leather_render::LeatherRenderPlugin,
            game_audio::GameAudioPlugin,
        ))
        .add_systems(Startup, spawn_camera)
        .run();
}

/// The full piece is in view. `bench` moves the camera after this.
fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        BenchCamera,
        Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Puts each player action into the record.
struct RecordPlugin;

impl Plugin for RecordPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, record_input.in_set(BenchSet::Record));
    }
}

fn record_input(mut inputs: MessageReader<BenchInput>, mut work: ResMut<Work>) {
    for BenchInput(event) in inputs.read() {
        let record = &mut work.bypass_change_detection().0;
        let before = progress(record);
        if let Err(error) = record.apply(*event) {
            // This is normal, for example after a fast extra click.
            debug!("ignored {event:?}: {error}");
        }
        if progress(record) != before {
            work.set_changed();
        }
    }
}

/// Records only grow, so these numbers are different after each change.
fn progress(r: &PieceRecord) -> (usize, usize, usize, leather_core::Step) {
    (r.cut.len(), r.holes.len(), r.stitches.len(), r.step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use leather_core::{BenchEvent, Point, Step};

    #[derive(Resource, Default)]
    struct Changes(usize);

    fn bench_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ContractPlugin, RecordPlugin))
            .init_resource::<Changes>()
            .add_systems(Last, |work: Res<Work>, mut changes: ResMut<Changes>| {
                changes.0 += usize::from(work.is_changed());
            });
        app.update();
        app.world_mut().resource_mut::<Changes>().0 = 0;
        app
    }

    fn send(app: &mut App, event: BenchEvent) {
        app.world_mut().write_message(BenchInput(event));
        app.update();
    }

    fn start() -> Point {
        Point { x: -40.0, y: -20.0 }
    }

    #[test]
    fn a_cut_event_adds_one_point() {
        let mut app = bench_app();
        send(&mut app, BenchEvent::CutTo(start()));
        assert_eq!(app.world().resource::<Work>().0.cut, [start()]);
        assert_eq!(app.world().resource::<Changes>().0, 1);
        app.update();
        assert_eq!(app.world().resource::<Work>().0.cut.len(), 1, "an event counts once");
    }

    #[test]
    fn a_wrong_step_event_changes_nothing() {
        let mut app = bench_app();
        let before = app.world().resource::<Work>().0.clone();
        send(&mut app, BenchEvent::Stitch { tension: 1.0 });
        send(&mut app, BenchEvent::CutTo(Point { x: f32::NAN, y: 0.0 }));
        assert_eq!(app.world().resource::<Work>().0, before);
        assert_eq!(app.world().resource::<Changes>().0, 0);
    }

    #[test]
    fn an_event_without_effect_is_not_a_change() {
        let mut app = bench_app();
        send(&mut app, BenchEvent::CutTo(start()));
        send(&mut app, BenchEvent::CutTo(start()));
        send(&mut app, BenchEvent::CutDone);
        assert_eq!(app.world().resource::<Changes>().0, 1);
    }

    #[test]
    fn events_in_one_frame_are_used_in_order() {
        let mut app = bench_app();
        let line = app.world().resource::<Work>().0.spec.cut_line.clone();
        for p in line {
            app.world_mut().write_message(BenchInput(BenchEvent::CutTo(p)));
        }
        app.world_mut().write_message(BenchInput(BenchEvent::CutDone));
        app.update();
        assert_eq!(app.world().resource::<Work>().0.step, Step::Punch);
    }
}
