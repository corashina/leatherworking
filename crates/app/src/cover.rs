//! Gives the loading screen to the page. `web/index.html` draws it above the canvas. The browser
//! moves it also while the game prepares a scene, and a screen of the game cannot do this.

use bevy::prelude::*;
use game_ui::{Cover, GameUiSet, Settings};
use leather_core::ecs::{Preparing, SceneReady};

use crate::probe::set_body_attributes;

pub struct CoverPlugin;

impl Plugin for CoverPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, add_font)
            .add_systems(Update, count.before(GameUiSet))
            .add_systems(Last, show);
    }
}

fn count(preparing: Res<Preparing>, mut cover: ResMut<Cover>) {
    if cover.left != preparing.0 {
        cover.left = preparing.0;
    }
}

/// What the page shows now. An empty title is no loading screen.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shown {
    title: String,
    text: &'static str,
    percent: u32,
    still: bool,
}

fn show(
    cover: Res<Cover>,
    preparing: Res<Preparing>,
    ready: Res<SceneReady>,
    settings: Res<Settings>,
    mut most: Local<usize>,
    mut last: Local<Option<Shown>>,
) {
    let mut now = Shown { still: settings.less_motion, ..default() };
    if !ready.0 {
        *most = preparing.0.max(*most);
        now.text = "Preparing the leather, the threads and the tools";
        now.percent = (100 * most.saturating_sub(preparing.0) / (*most).max(1)) as u32;
    } else if cover.is_on() {
        now.title.clone_from(&cover.title);
        (now.text, now.percent) = (cover.text, cover.percent());
    }
    if last.as_ref() != Some(&now) {
        set_body_attributes(&[
            ("data-cover", now.title.clone()),
            ("data-cover-text", now.text.into()),
            ("data-percent", now.percent.to_string()),
            ("data-still", now.still.to_string()),
        ]);
        *last = Some(now);
    }
}

/// The loading screen has the title font of the game.
#[cfg(target_arch = "wasm32")]
fn add_font() {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        type FontFace;
        #[wasm_bindgen(constructor)]
        fn new(family: &str, source: &[u8]) -> FontFace;

        type FontFaceSet;
        #[wasm_bindgen(thread_local_v2, js_namespace = document, js_name = fonts)]
        static FONTS: FontFaceSet;
        #[wasm_bindgen(method)]
        fn add(this: &FontFaceSet, face: &FontFace);
    }

    FONTS.with(|fonts| fonts.add(&FontFace::new("Bree Serif", game_ui::theme::TITLE_FONT)));
}

#[cfg(not(target_arch = "wasm32"))]
fn add_font() {}
