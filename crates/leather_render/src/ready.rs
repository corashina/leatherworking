//! Tells the tests when the scene is on the screen.
//! The browser makes the shader programs in the first frames. Until then, objects are missing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use leather_core::ecs::{BenchSet, SceneReady};

/// The shader programs must be ready for this many frames in sequence.
const STEADY_FRAMES: u32 = 5;

pub struct ReadyPlugin;

/// The render world writes this, the main world reads it.
#[derive(Resource, Clone, Default)]
struct Steady(Arc<AtomicBool>);

impl Plugin for ReadyPlugin {
    fn build(&self, app: &mut App) {
        let steady = Steady::default();
        app.insert_resource(steady.clone()).add_systems(
            Update,
            set_ready.in_set(BenchSet::Draw).run_if(|r: Res<SceneReady>| !r.0),
        );
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(steady)
                .add_systems(Render, find_steady.in_set(RenderSystems::Cleanup));
        }
    }
}

fn find_steady(cache: Res<PipelineCache>, steady: Res<Steady>, mut frames: Local<u32>) {
    let drawn = cache.pipelines().next().is_some() && cache.waiting_pipelines().next().is_none();
    *frames = if drawn { *frames + 1 } else { 0 };
    if *frames >= STEADY_FRAMES {
        steady.0.store(true, Ordering::Relaxed);
    }
}

fn set_ready(steady: Res<Steady>, mut ready: ResMut<SceneReady>) {
    if steady.0.load(Ordering::Relaxed) {
        ready.0 = true;
    }
}
