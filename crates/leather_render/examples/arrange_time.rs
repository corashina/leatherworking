//! Measures the time to calculate the picture in the middle of each step of all items.
//! `cargo run -p leather_render --example arrange_time -- [item]...`

use std::time::Instant;

use craft::robot::{Player, gestures, play_step};
use craft::{Gesture, ItemWork};
use leather_data::catalog;
use leather_render::arrange;

/// The shortest of three times, in ms.
fn ms<T>(mut run: impl FnMut() -> T) -> f64 {
    let one = |_| {
        let start = Instant::now();
        std::hint::black_box(run());
        start.elapsed().as_secs_f64() * 1000.0
    };
    (0..3).map(one).fold(f64::INFINITY, f64::min)
}

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let player = Player::PERFECT;
    println!("item: slowest step, all pieces new ms, of that the views ms");
    for item in &catalog().items {
        if !only.is_empty() && !only.contains(&item.id) {
            continue;
        }
        let mut work = ItemWork::start(&item.id, &item.leathers[0].leather, "AB").expect("an item");
        let mut slowest = (0.0, 0.0, String::new());
        while let Some(step) = work.step() {
            let mut half = work.clone();
            let all = gestures(&half, &player);
            for gesture in &all[..all.len() / 2] {
                half.apply(gesture.clone()).expect("the target accepts its gesture");
            }
            let new = ms(|| arrange(&half));
            let ids: Vec<&str> = half.job().pieces().map(|p| p.id.as_str()).collect();
            let views = ms(|| ids.iter().map(|id| half.piece_view(id)).collect::<Vec<_>>());
            if new > slowest.0 {
                slowest = (new, views, step.id.clone());
            }
            play_step(&mut work, &player);
            work.apply(Gesture::NextStep).expect("the step is complete");
        }
        println!("{:22} {:26} {:7.1} {:7.1}", item.id, slowest.2, slowest.0, slowest.1);
    }
}
