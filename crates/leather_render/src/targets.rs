//! Quiet marks for the target of the current step.

use craft::{ItemWork, Target};
use leather_core::Point;
use leather_data::Piece;

use bevy::prelude::*;

use crate::arrange::Drawings;
use crate::piece_mesh::{Builder, add_band};

/// The marks lie this far above the leather, but below the band of a cut.
const LIFT_MM: f32 = 0.008;

/// A thin line on the leather, in the space of the active piece.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetMark {
    pub line: Vec<Point>,
    /// The top of the leather here.
    pub height_mm: f32,
    pub strong: bool,
}

/// The marks of the current step on the active piece. `on` gives the height of the leather.
pub fn target_marks(work: &ItemWork, active: &Piece, on: &Drawings) -> Vec<TargetMark> {
    if work.step().is_none() {
        return Vec::new();
    }
    let mark = |line: Vec<Point>, strong: bool| {
        let height_mm = line.iter().map(|p| on.top_mm(*p)).fold(0.0, f32::max);
        TargetMark { line, height_mm, strong }
    };
    match work.target() {
        Target::Paths(paths) | Target::Edge(paths) => paths
            .into_iter()
            .filter(|p| p.piece == active.id)
            .map(|p| mark(p.path, false))
            .collect(),
        Target::Hits(hits) => {
            let next = work.next_hit();
            let done = hits.iter().position(|h| Some(h) == next.as_ref()).unwrap_or(hits.len());
            let rest = hits.iter().enumerate().skip(done).filter(|(_, h)| h.piece == active.id);
            rest.map(|(i, h)| {
                let (x, y) = (h.angle_rad.cos() * 1.1, h.angle_rad.sin() * 1.1);
                let ends = [-1.0, 1.0].map(|s| Point { x: h.at.x + x * s, y: h.at.y + y * s });
                mark(ends.to_vec(), i == done)
            })
            .collect()
        }
        Target::Press { piece, line } if piece == active.id => vec![mark(line.to_vec(), false)],
        _ => Vec::new(),
    }
}

/// One mesh for all marks with this strength.
pub fn target_mesh(marks: &[TargetMark], strong: bool) -> Mesh {
    let mut mesh = Builder::default();
    for mark in marks.iter().filter(|m| m.strong == strong) {
        add_band(&mut mesh, &mark.line, if strong { 0.2 } else { 0.15 }, mark.height_mm + LIFT_MM);
    }
    mesh.build()
}
