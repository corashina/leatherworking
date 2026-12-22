//! Shows the state of the game to tests as attributes of `<body>`.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::time::Real;
use leather_core::ecs::{SceneReady, Work};
use leather_core::{PieceRecord, Step, cut_score, hole_score, stitch_score};

pub struct ProbePlugin;

impl Plugin for ProbePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, show_state);
    }
}

fn show_state(
    time: Res<Time<Real>>,
    work: Res<Work>,
    ready: Res<SceneReady>,
    mut times: Local<FrameTimes>,
) {
    times.add(time.delta_secs());
    set_body_attributes(&frame_attributes(ready.0, times.fps()));
    // The scores need more time, so calculate them only after a change.
    if work.is_changed() {
        set_body_attributes(&record_attributes(&work.0));
    }
}

#[cfg(target_arch = "wasm32")]
fn set_body_attributes(attributes: &[(&str, String)]) {
    let body = web_sys::window().and_then(|w| w.document()).and_then(|d| d.body());
    if let Some(body) = body {
        for (name, value) in attributes {
            // This fails only for an incorrect attribute name.
            let _ = body.set_attribute(name, value);
        }
    }
}

/// A desktop build has no page.
#[cfg(not(target_arch = "wasm32"))]
fn set_body_attributes(_attributes: &[(&str, String)]) {}

fn frame_attributes(ready: bool, fps: f32) -> [(&'static str, String); 2] {
    [("data-ready", ready.to_string()), ("data-fps", format!("{fps:.1}"))]
}

/// `data-cut` is the number of points in the cut.
fn record_attributes(r: &PieceRecord) -> [(&'static str, String); 7] {
    [
        ("data-step", step_name(r.step).to_string()),
        ("data-cut", r.cut.len().to_string()),
        ("data-holes", r.holes.len().to_string()),
        ("data-stitches", r.stitches.len().to_string()),
        ("data-score-cut", cut_score(r).to_string()),
        ("data-score-hole", hole_score(r).to_string()),
        ("data-score-stitch", stitch_score(r).to_string()),
    ]
}

fn step_name(step: Step) -> &'static str {
    match step {
        Step::Cut => "cut",
        Step::Punch => "punch",
        Step::Stitch => "stitch",
        Step::Done => "done",
    }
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
    use leather_core::{BenchEvent, PieceRecord, PieceSpec, Step};

    #[test]
    fn frame_attributes_have_one_decimal() {
        let shown = frame_attributes(false, 59.94);
        assert_eq!(shown, [("data-ready", "false".into()), ("data-fps", "59.9".into())]);
        assert_eq!(frame_attributes(true, 60.0)[0].1, "true");
    }

    #[test]
    fn new_work_gives_all_record_attributes() {
        let shown = record_attributes(&PieceRecord::new(PieceSpec::sample()));
        let expected = [
            ("data-step", "cut"),
            ("data-cut", "0"),
            ("data-holes", "0"),
            ("data-stitches", "0"),
            ("data-score-cut", "0"),
            ("data-score-hole", "0"),
            ("data-score-stitch", "0"),
        ];
        assert_eq!(shown, expected.map(|(name, value)| (name, value.to_string())));
    }

    #[test]
    fn record_attributes_follow_the_record() {
        let mut r = PieceRecord::new(PieceSpec::sample());
        for p in r.spec.cut_line.clone() {
            r.apply(BenchEvent::CutTo(p)).unwrap();
        }
        r.apply(BenchEvent::CutDone).unwrap();
        let at = r.next_hole().unwrap();
        r.apply(BenchEvent::Punch { at, angle_rad: 0.0, force: 1.0 }).unwrap();
        let values = record_attributes(&r).map(|(_, value)| value);
        assert_eq!(values, ["punch", "81", "1", "0", "100", "100", "0"]);
    }

    #[test]
    fn each_step_has_a_name() {
        assert_eq!(
            [Step::Cut, Step::Punch, Step::Stitch, Step::Done].map(step_name),
            ["cut", "punch", "stitch", "done"]
        );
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
