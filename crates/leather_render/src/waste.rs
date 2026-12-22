//! The leather that the player cut off. It lies next to its piece until the cut step is complete.

use bevy::prelude::*;
use craft::PieceView;
use leather_core::Point;
use leather_core::ecs::to_world;
use leather_data::shape::bounds;

use crate::arrange::{BLANK_MM, PieceDrawing};
use crate::marks::Extra;

/// The space between the piece and its waste.
const APART_MM: f32 = 5.0;

/// Turns a point by 90 degrees, and back.
fn over(p: Point) -> Point {
    Point { x: -p.y, y: p.x }
}

fn back(p: Point) -> Point {
    Point { x: p.y, y: -p.x }
}

/// The two halves of the frame around `piece`, and the inside of each window and slot.
pub fn waste(piece: &PieceDrawing, windows: &[Vec<Point>]) -> Vec<PieceDrawing> {
    let outline = &piece.view.outline;
    // The halves move away from the long sides.
    let (low, high) = bounds(outline);
    let wide = high.x - low.x > high.y - low.y;
    let edge = Point { x: high.x + BLANK_MM, y: high.y + BLANK_MM };
    let turned: Vec<Point>;
    let outline = if wide {
        turned = outline.iter().copied().map(over).collect();
        &turned
    } else {
        outline
    };
    if outline.len() < 3 {
        return Vec::new();
    }
    let part = |name: String, outline: Vec<Point>, move_mm: Point| PieceDrawing {
        id: format!("{} {name}", piece.id),
        view: PieceView {
            outline,
            thickness_mm: piece.view.thickness_mm,
            cut_free: true,
            ..default()
        },
        extra: Extra::default(),
        look: piece.look,
        place: piece.place * Isometry3d::from_translation(to_world(move_mm, 0.0)),
    };
    let (low, high) = bounds(outline);
    let (left, right) = (low.x - BLANK_MM, high.x + BLANK_MM);
    let (below, above) = (low.y - BLANK_MM, high.y + BLANK_MM);
    // The frame breaks near the middle of its two short sides.
    let n = outline.len();
    let middle = (low.x + high.x) / 2.0;
    let near = |y: f32| {
        let away = |i: &usize| 20.0 * (outline[*i].y - y).abs() + (outline[*i].x - middle).abs();
        (0..n).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(0)
    };
    let (first, last) = (near(low.y), near(high.y));
    let from_to = |a: usize, b: usize| -> Vec<Point> {
        (0..=(b + n - a) % n).map(|i| outline[(a + i) % n]).collect()
    };
    let p = |x, y| Point { x, y };
    let (x0, x1) = (outline[first].x, outline[last].x);
    let mut right_half = vec![p(x0, below), p(right, below), p(right, above), p(x1, above)];
    right_half.extend(from_to(first, last).into_iter().rev());
    let mut left_half = vec![p(x1, above), p(left, above), p(left, below), p(x0, below)];
    left_half.extend(from_to(last, first).into_iter().rev());
    let half = |name: &str, outline: Vec<Point>, x: f32| {
        if wide {
            part(name.into(), outline.into_iter().map(back).collect(), back(p(x, 0.0)))
        } else {
            part(name.into(), outline, p(x, 0.0))
        }
    };
    let mut parts =
        vec![half("waste a", right_half, APART_MM), half("waste b", left_half, -APART_MM)];
    // The insides of the windows lie in a column at the right.
    let mut top = edge.y;
    for (i, window) in windows.iter().enumerate() {
        let (low, high) = bounds(window);
        let to = p(edge.x + 2.0 * APART_MM - low.x, top - high.y);
        top -= high.y - low.y + APART_MM;
        parts.push(part(format!("waste {i}"), window.clone(), to));
    }
    parts
}
