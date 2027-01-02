//! Shows the state of the game to tests as attributes of `<body>`.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::time::Real;
use craft::ItemWork;
use craft::ecs::{Bench, LiveScore};
use game_ui::view::ShopView;
use game_ui::{Place, Screens};
use leather_core::ecs::SceneReady;

use crate::shop_views::Known;
use crate::test_hook::Robot;
use crate::views::Scores;

pub struct ProbePlugin;

impl Plugin for ProbePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, (show_frame, show_work, show_order, show_points));
    }
}

fn show_frame(
    time: Res<Time<Real>>,
    ready: Res<SceneReady>,
    screens: Res<Screens>,
    robot: Res<Robot>,
    shop: Res<ShopView>,
    mut times: Local<FrameTimes>,
) {
    times.add(time.delta_secs());
    set_body_attributes(&frame_attributes(ready.0, times.fps()));
    set_body_attributes(&[
        ("data-place", place_name(screens.place()).to_string()),
        ("data-busy", robot.is_busy().to_string()),
        // 0 without the shop.
        ("data-coins", shop.coins.to_string()),
    ]);
}

/// The progress needs more time, so calculate it only after a change.
fn show_work(bench: Option<Res<Bench>>, scores: Res<Scores>, mut was_open: Local<Option<bool>>) {
    let open = bench.is_some();
    let changed = bench.as_ref().is_some_and(|b| b.is_changed());
    if changed || scores.is_changed() || *was_open != Some(open) {
        set_body_attributes(&work_attributes(bench.as_ref().map(|b| &b.0), &scores));
    }
    *was_open = Some(open);
}

/// `data-points` and `data-combo` are the live score. `data-grades` has the number of beats of each
/// grade, from off to perfect.
fn show_points(live: Res<LiveScore>) {
    if live.is_changed() {
        let run = &live.run;
        set_body_attributes(&[
            ("data-points", run.points.to_string()),
            ("data-combo", run.combo.to_string()),
            ("data-grades", run.grades.map(|count| count.to_string()).join(",")),
        ]);
    }
}

/// `data-order` is the order on the bench as JSON. It is empty without an order. `data-orders` has all
/// orders.
fn show_order(known: Res<Known>) {
    if known.is_changed() {
        let shop = known.0.as_ref();
        let order = shop.and_then(|shop| shop.order_on_bench());
        let text = order.and_then(|order| serde_json::to_string(order).ok());
        let all = shop.and_then(|shop| serde_json::to_string(shop.orders()).ok());
        set_body_attributes(&[
            ("data-order", text.unwrap_or_default()),
            ("data-orders", all.unwrap_or_default()),
        ]);
    }
}

#[cfg(target_arch = "wasm32")]
fn body() -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.body()
}

#[cfg(target_arch = "wasm32")]
pub fn set_body_attributes(attributes: &[(&str, String)]) {
    if let Some(body) = body() {
        for (name, value) in attributes {
            // This fails only for an incorrect attribute name.
            let _ = body.set_attribute(name, value);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn read_body_attribute(name: &str) -> Option<String> {
    body()?.get_attribute(name)
}

#[cfg(target_arch = "wasm32")]
pub fn remove_body_attribute(name: &str) {
    if let Some(body) = body() {
        let _ = body.remove_attribute(name);
    }
}

// A desktop build has no page.
#[cfg(not(target_arch = "wasm32"))]
pub fn set_body_attributes(_attributes: &[(&str, String)]) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_body_attribute(_name: &str) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn remove_body_attribute(_name: &str) {}

fn frame_attributes(ready: bool, fps: f32) -> [(&'static str, String); 2] {
    [("data-ready", ready.to_string()), ("data-fps", format!("{fps:.1}"))]
}

fn place_name(place: Place) -> &'static str {
    match place {
        Place::Choose => "choose",
        Place::Bench => "bench",
        Place::Result => "result",
        Place::Shelf => "shelf",
        Place::Photo => "photo",
        Place::Shop => "shop",
        Place::Plan => "plan",
        Place::Character => "character",
        Place::Exercises => "exercises",
        Place::Items => "items",
        Place::Leather => "leather",
        Place::Rush => "rush",
    }
}

/// Without a bench, all values are empty. `data-step` is `done` when the item is finished.
/// `data-scores` is JSON with the six parts and `quality`. A part without a score is `null`.
fn work_attributes(work: Option<&ItemWork>, scores: &Scores) -> [(&'static str, String); 6] {
    let text = |read: fn(&ItemWork) -> String| work.map_or_else(String::new, read);
    let json = |_: &ItemWork| {
        let mut json = serde_json::to_value(scores.parts).expect("the scores are numbers");
        json["quality"] = scores.quality.into();
        json.to_string()
    };
    [
        ("data-item", text(|w| w.item().into())),
        ("data-leather", text(|w| w.leather().into())),
        ("data-step", text(|w| w.step().map_or("done", |s| s.id.as_str()).into())),
        ("data-progress", text(|w| format!("{:.3}", w.progress()))),
        ("data-scores", work.map_or_else(String::new, json)),
        ("data-tool", text(|w| w.tool().unwrap_or_default().into())),
    ]
}

/// The last 60 frame times, in seconds.
#[derive(Default)]
struct FrameTimes(VecDeque<f32>);

impl FrameTimes {
    const COUNT: usize = 60;

    fn add(&mut self, seconds: f32) {
        if self.0.len() == Self::COUNT {
            self.0.pop_front();
        }
        self.0.push_back(seconds);
    }

    /// Average frames per second. 0 before time passes.
    fn fps(&self) -> f32 {
        let total: f32 = self.0.iter().sum();
        if total > 0.0 { self.0.len() as f32 / total } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_attributes_have_one_decimal() {
        let shown = frame_attributes(false, 59.94);
        assert_eq!(shown, [("data-ready", "false".into()), ("data-fps", "59.9".into())]);
        assert_eq!(frame_attributes(true, 60.0)[0].1, "true");
    }

    #[test]
    fn work_attributes_follow_the_work() {
        let shown = |work: Option<&ItemWork>, scores: &Scores| {
            work_attributes(work, scores).map(|(_, value)| value)
        };
        assert_eq!(shown(None, &Scores::default()), [""; 6]);
        let mut work = ItemWork::start("key_fob", "veg_tan", "AB").unwrap();
        let values = shown(Some(&work), &Scores::default());
        assert_eq!(values[..4], ["key_fob", "veg_tan", "choose", "0.000"]);
        craft::robot::finish(&mut work, &craft::robot::Player::PERFECT);
        let scores = Scores { parts: work.part_scores(), quality: 98 };
        let values = shown(Some(&work), &scores);
        assert_eq!(values[2..4], ["done", "1.000"]);
        let json: serde_json::Value = serde_json::from_str(&values[4]).unwrap();
        assert_eq!(json["quality"], 98);
        assert_eq!(json["stitches"], serde_json::Value::Null, "a key fob has no stitches");
        assert!(json["cuts"].as_u64().unwrap() > 90);
    }

    #[test]
    fn fps_is_the_average_of_the_last_60_frames() {
        let mut times = FrameTimes::default();
        assert_eq!(times.fps(), 0.0);
        times.add(0.0);
        assert_eq!(times.fps(), 0.0);
        for _ in 0..100 {
            times.add(1.0);
        }
        for _ in 0..30 {
            times.add(0.01);
        }
        for _ in 0..30 {
            times.add(0.03);
        }
        assert!((times.fps() - 50.0).abs() < 0.01, "{}", times.fps());
    }
}
