//! Measures the time to make the leather of each finished item, and its number of points.
//! `cargo run --release -p leather_render --example mesh_time -- [item]...`

use std::time::Instant;

use craft::ItemWork;
use craft::robot::{Player, play_step};
use leather_data::catalog;
use leather_render::{Shape, arrange, piece_mesh};

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    println!("item: all pieces ms, points; slowest piece ms, rows, points");
    for item in &catalog().items {
        if !only.is_empty() && !only.contains(&item.id) {
            continue;
        }
        let mut work = ItemWork::start(&item.id, &item.leathers[0].leather, "AB").expect("an item");
        while work.step().is_some() {
            play_step(&mut work, &Player::PERFECT);
            work.apply(craft::Gesture::NextStep).expect("the step is complete");
        }
        let (mut all, mut points, mut slowest) = (0.0, 0, (0.0, 0, 0, String::new()));
        for piece in arrange(&work).pieces {
            let form = &piece.extra.form;
            let start = Instant::now();
            let mesh = piece_mesh(&Shape {
                outline: &piece.view.outline,
                openings: &piece.extra.openings,
                thickness_mm: piece.view.thickness_mm,
                turned: piece.extra.turned.as_ref(),
                form: Some(form).filter(|f| !f.is_flat()),
            });
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            all += ms;
            points += mesh.count_vertices();
            if ms > slowest.0 {
                slowest = (ms, form.rows().len(), mesh.count_vertices(), piece.id.clone());
            }
        }
        let (ms, rows, count, id) = slowest;
        println!("{:18} {all:8.1} {points:8}   {ms:8.1} {rows:5} {count:8} {id}", item.id);
    }
}
