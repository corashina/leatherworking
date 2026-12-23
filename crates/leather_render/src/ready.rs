//! Tells the game when the scene is on the screen, and prepares things before the player needs them.
//! The browser makes a shader program when a material is first on the screen, and all other work
//! stops until then. So the first frames draw one small `WarmUp` object of each kind.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use craft::ItemWork;
use craft::ecs::Bench;
use leather_core::ecs::{BenchSet, Preparing, SceneReady, WarmUp};
use tool_models::ToolLibrary;

use crate::tools::models_for;
use crate::warm::spawn_samples;

/// The shader programs must be ready for this many frames in sequence.
const STEADY_FRAMES: u32 = 5;

pub struct ReadyPlugin;

/// The number of frames in sequence with all shader programs. The render world counts, and the
/// main world reads it.
#[derive(Resource, Clone, Default)]
struct Steady(Arc<AtomicU32>);

impl Plugin for ReadyPlugin {
    fn build(&self, app: &mut App) {
        let steady = Steady::default();
        app.insert_resource(steady.clone()).add_systems(Startup, spawn_samples).add_systems(
            Update,
            (
                (warm_up, set_ready).chain().run_if(|r: Res<SceneReady>| !r.0),
                (want_tools, count).chain(),
            )
                .chain()
                .in_set(BenchSet::Draw),
        );
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(steady)
                .add_systems(Render, find_steady.in_set(RenderSystems::Cleanup));
        }
    }
}

fn find_steady(cache: Res<PipelineCache>, steady: Res<Steady>) {
    let drawn = cache.pipelines().next().is_some() && cache.waiting_pipelines().next().is_none();
    if drawn {
        steady.0.fetch_add(1, Ordering::Relaxed);
    } else {
        steady.0.store(0, Ordering::Relaxed);
    }
}

/// Draws one more object in each frame. Then the loading screen can move between two of them.
fn warm_up(mut samples: Query<&mut Visibility, With<WarmUp>>, steady: Res<Steady>) {
    if let Some(mut next) = samples.iter_mut().find(|sample| **sample == Visibility::Hidden) {
        *next = Visibility::Visible;
        steady.0.store(0, Ordering::Relaxed);
    }
}

fn set_ready(
    mut commands: Commands,
    steady: Res<Steady>,
    samples: Query<Entity, With<WarmUp>>,
    mut ready: ResMut<SceneReady>,
) {
    if steady.0.load(Ordering::Relaxed) >= STEADY_FRAMES {
        ready.0 = true;
        samples.iter().for_each(|sample| commands.entity(sample).despawn());
    }
}

/// Makes the models of all tools of a new item, one in each frame.
fn want_tools(
    bench: Option<Res<Bench>>,
    mut library: ResMut<ToolLibrary>,
    mut last: Local<Option<(String, String)>>,
) {
    let Some(bench) = bench.filter(|bench| bench.is_changed()) else { return };
    let work: &ItemWork = &bench.0;
    // The initials can change on the bench, and each letter is a stamp.
    let now = (work.item().to_owned(), work.initials().to_owned());
    if last.as_ref() != Some(&now) {
        library.prepare(models_for(work));
        *last = Some(now);
    }
}

fn count(
    library: Res<ToolLibrary>,
    ready: Res<SceneReady>,
    samples: Query<&Visibility, With<WarmUp>>,
    mut preparing: ResMut<Preparing>,
) {
    let samples = samples.iter().filter(|sample| **sample == Visibility::Hidden).count();
    // The first frames after the last object are work too.
    let first = if ready.0 { 0 } else { samples + 1 };
    preparing.set_if_neq(Preparing(first + library.waiting()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tool_models::Model;

    #[test]
    fn a_new_item_asks_for_all_its_tools() {
        let work = ItemWork::start("key_fob", "veg_tan", "AB").unwrap();
        let tools = work.all_tools().len();
        let mut app = App::new();
        app.init_resource::<ToolLibrary>()
            .init_resource::<Preparing>()
            .insert_resource(SceneReady(true))
            .insert_resource(Bench(work))
            .add_systems(Update, (want_tools, count).chain());
        app.update();
        // The set of letter stamps is two models here, one for each letter. The ruler is one more.
        assert_eq!(app.world().resource::<Preparing>(), &Preparing(tools + 2));
        let models = models_for(&app.world().resource::<Bench>().0);
        assert!(models.contains(&Model::Stamp('A')) && models.contains(&Model::Stamp('B')));
    }

    #[test]
    fn each_sample_is_drawn_before_the_scene_is_ready() {
        let mut app = App::new();
        let steady = Steady::default();
        app.insert_resource(steady.clone())
            .init_resource::<SceneReady>()
            .add_systems(Update, (warm_up, set_ready).chain().run_if(|r: Res<SceneReady>| !r.0));
        for _ in 0..3 {
            app.world_mut().spawn((WarmUp, Visibility::Hidden));
        }
        let mut frames = 0;
        while !app.world().resource::<SceneReady>().0 {
            app.update();
            steady.0.fetch_add(1, Ordering::Relaxed);
            frames += 1;
            assert!(frames < 50);
        }
        assert_eq!(frames, 3 + STEADY_FRAMES);
        app.update();
        assert_eq!(app.world_mut().query::<&WarmUp>().iter(app.world()).count(), 0);
    }
}
