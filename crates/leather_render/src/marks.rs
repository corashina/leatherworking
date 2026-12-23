//! The data for `leather.wesl`: all marks of the work on one piece.
//!
//! A grid of small cells covers the piece. Each cell has a list of the marks that reach it, thus
//! each pixel reads only near marks. Dye, glue and water are amounts for each cell.
//!
//! Item 0: columns, rows, cell size. Item 1: the lower left corner.
//! Then two items for each cell: first mark, count, skived; then dye, glue, water.
//! Then two items for each mark: its numbers; then its kind and more numbers.

use bevy::prelude::*;
use craft::{EdgeState, PieceView};
use leather_core::{Hole, Point, distance_to_path, path_length};
use leather_data::{Edge, StepKind, design, shape::bounds};

use crate::form::Form;
use crate::letters::strokes;
use crate::piece_mesh::Turned;
use crate::thread::slit_end;
use crate::tint::Tint;

const BUBBLE_MM: f32 = 5.0;
const CELL_MM: f32 = 2.0;
/// The thread uses this distance from the centre of a slit.
const SLIT_END_MM: f32 = 0.45;

// The kinds. `leather.wesl` has the same numbers.
const SLIT: f32 = 0.0;
const STITCH: f32 = 1.0;
const ROUND_HOLE: f32 = 2.0;
const LINE: f32 = 3.0;
const LETTER: f32 = 4.0;
const CREASE: f32 = 5.0;
const CUT: f32 = 6.0;
const BEVEL: f32 = 7.0;
const GROUND: f32 = 8.0;
const STAMP: f32 = 9.0;
/// An edge. The finish is added to this: 0 is none, 1 is burnished, 2 is painted, 3 is folded.
const EDGE: f32 = 10.0;

/// The states that `PieceView` does not have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    /// Wet places: centre and radius.
    pub wet: Vec<(Point, f32)>,
    /// Scars and bites of the animal: centre and radius.
    pub flaws: Vec<(Point, f32)>,
    pub skive_width_mm: f32,
    /// The size of one dab of dye and of glue. 0.0: the size for a small piece.
    pub dye_mm: f32,
    pub glue_mm: f32,
    /// Edges of the pieces that are glued to this piece. Work on one edge changes all layers.
    pub joined_edges: Vec<EdgeState>,
    /// Windows, slots and round holes: the table is visible through them.
    pub openings: Vec<Vec<Point>>,
    /// The edges are turned over.
    pub turned: Option<Turned>,
    /// The form of the piece, when it is not flat.
    pub form: Form,
    pub tint: Tint,
}

struct Mark {
    numbers: [f32; 4],
    kind: [f32; 4],
    low: Vec2,
    high: Vec2,
}

fn v(p: Point) -> Vec2 {
    Vec2::new(p.x, p.y)
}

impl Mark {
    fn place(at: Point, more: [f32; 2], kind: f32, reach: f32) -> Self {
        Self {
            numbers: [at.x, at.y, more[0], more[1]],
            kind: [kind, 0.0, 0.0, 0.0],
            low: v(at) - reach,
            high: v(at) + reach,
        }
    }

    fn line(a: Point, b: Point, kind: [f32; 4], reach: f32) -> Self {
        Self {
            numbers: [a.x, a.y, b.x, b.y],
            kind,
            low: v(a).min(v(b)) - reach,
            high: v(a).max(v(b)) + reach,
        }
    }
}

/// The two ends of a stitch in its holes.
pub fn stitch_ends(holes: &[Hole], from: Point, to: Point) -> [Point; 2] {
    let end = |at: Point, side: f32| {
        let hole = holes.iter().find(|h| h.at == at);
        hole.map_or(at, |h| slit_end(at, h.angle_rad, side * SLIT_END_MM * h.open))
    };
    [end(from, 1.0), end(to, -1.0)]
}

/// The edges of two layers are one edge when they are this near.
const SAME_EDGE_MM: f32 = 1.5;

fn work_marks(view: &PieceView, extra: &Extra) -> Vec<Mark> {
    let mut marks: Vec<Mark> = Vec::new();
    marks.extend(view.holes.iter().map(|h| Mark::place(h.at, [h.angle_rad, h.open], SLIT, 3.0)));
    marks.extend(view.stitches.iter().map(|(from, to, _)| {
        let [a, b] = stitch_ends(&view.holes, *from, *to);
        Mark::line(a, b, [STITCH, 0.0, 0.0, 0.0], 1.5)
    }));
    let round = view.round_holes.iter();
    marks.extend(
        round.map(|(at, mm)| Mark::place(*at, [mm / 2.0, 0.0], ROUND_HOLE, mm / 2.0 + 1.5)),
    );
    let carving = &view.carving;
    // The mark is smaller than the place that counts as covered.
    let ground = carving.ground.iter().map(|(at, reach)| (*at, reach - 0.4));
    marks.extend(ground.map(|(at, r)| Mark::place(at, [r, 0.0], GROUND, r)));
    let tool = match carving.stamp {
        Some(design::BASKETWEAVE) => 0.0,
        Some(design::VEINER) => 1.0,
        _ => 2.0,
    };
    marks.extend(carving.stamps.iter().map(|(at, angle, depth)| {
        let mark = Mark::place(*at, [*angle, 0.4 + 0.6 * depth], STAMP, 7.5);
        Mark { kind: [STAMP, tool, 0.0, 0.0], ..mark }
    }));
    let mut lines = |points: &[Point], kind: [f32; 4], reach: f32| {
        marks.extend(points.windows(2).map(|p| Mark::line(p[0], p[1], kind, reach)));
    };
    // The zip has its own drawing.
    for (_, line) in view.lines.iter().filter(|l| l.0 != StepKind::SetZip) {
        lines(line, [LINE, 0.0, 0.0, 0.0], 0.8);
    }
    if let Some((letters, at, angle, depth)) = &view.stamp {
        let count = letters.chars().count() as f32;
        let foil = f32::from(u8::from(view.is_foil));
        for (i, letter) in letters.chars().enumerate() {
            // The stamps of `craft` stand 22 / 3 mm apart.
            let along = Vec2::new((i as f32 - (count - 1.0) / 2.0) * 22.0 / 3.0, 0.0);
            for stroke in strokes(letter) {
                let place = |p: &Vec2| {
                    let p = Vec2::from_angle(*angle).rotate(*p + along) + v(*at);
                    Point { x: p.x, y: p.y }
                };
                let stroke: Vec<Point> = stroke.iter().map(place).collect();
                lines(&stroke, [LETTER, *depth, foil, 0.0], 1.2);
            }
        }
    }
    for line in &carving.cuts {
        lines(line, [CUT, 0.0, 0.0, 0.0], 0.8);
    }
    for line in &carving.pressed {
        lines(line, [BEVEL, 0.0, 0.0, 0.0], 3.0);
    }
    let press = view.dabs.iter().filter(|d| d.0 == StepKind::Fold).map(|d| d.1);
    for pair in press.collect::<Vec<_>>().windows(2).filter(|p| p[0].distance(p[1]) < 8.0) {
        lines(pair, [CREASE, 0.0, 0.0, 0.0], 3.0);
    }
    // The leather is loose in a ring around the air.
    for bubble in &view.bubbles {
        let ring = |i: i32| {
            let (sin, cos) = (i as f32 / 10.0 * std::f32::consts::TAU).sin_cos();
            Point { x: bubble.x + BUBBLE_MM * cos, y: bubble.y + BUBBLE_MM * sin }
        };
        lines(&(0..=10).map(ring).collect::<Vec<_>>(), [CREASE, 0.0, 0.0, 0.0], 3.0);
    }
    for edge in &view.edge_finish {
        edge_marks(edge, &mut lines);
    }
    let mut outline = view.outline.clone();
    outline.extend(outline.first().copied());
    let on_edge = |p: &Point| distance_to_path(*p, &outline) < SAME_EDGE_MM;
    for edge in &extra.joined_edges {
        edge_marks(edge, &mut |points: &[Point], kind, reach| {
            if points.iter().all(on_edge) {
                lines(points, kind, reach);
            }
        });
    }
    marks
}

/// The parts of the edge with the same state. The bevel starts at the start of the path. Other work
/// is where the player did it.
fn edge_marks(edge: &EdgeState, lines: &mut impl FnMut(&[Point], [f32; 4], f32)) {
    let parts = [edge.sanded, edge.beveled, if edge.finished > 0.0 { 1.0 } else { 0.0 }];
    if parts == [0.0; 3] {
        return;
    }
    let method = match edge.method {
        Edge::Burnish => 1.0,
        Edge::Paint => 2.0,
        Edge::Fold => 3.0,
        Edge::Raw | Edge::Bind => 0.0,
    };
    let total = path_length(&edge.path);
    let mut along = 0.0;
    for pair in edge.path.windows(2) {
        let length = pair[0].distance(pair[1]);
        // Short parts, so that the end of the work is at the correct place.
        let count = (length / 2.0).ceil().max(1.0) as usize;
        for i in 0..count {
            let part = |i: usize| i as f32 / count as f32;
            let middle = (along + length * (part(i) + 0.5 / count as f32)) / total.max(0.01);
            let done = |state: f32| if middle < state { 1.0 } else { 0.0 };
            let points = [pair[0].lerp(pair[1], part(i)), pair[0].lerp(pair[1], part(i + 1))];
            let at = |parts: &[f32], state: f32| match parts.len() {
                0 => done(state),
                n => parts[((middle * (n - 1) as f32).round() as usize).min(n - 1)],
            };
            let sanded = at(&edge.sanded_parts, edge.sanded);
            let finish = at(&edge.finished_parts, edge.finished);
            let kind = [EDGE + method, sanded, done(edge.beveled), finish];
            if kind[1..] != [0.0; 3] {
                lines(&points, kind, 3.5);
            }
        }
        along += length;
    }
}

/// Makes each value the mean of the near values in one direction. `next` is 1 for a row, or the
/// number of columns.
/// `far`: how many values on each side.
fn spread(values: &mut [f32], columns: usize, next: usize, far: usize) {
    let old = values.to_vec();
    for (i, value) in values.iter_mut().enumerate() {
        let (at, count) =
            if next == 1 { (i % columns, columns) } else { (i / columns, old.len() / columns) };
        let (first, last) = (at.saturating_sub(far), (at + far).min(count - 1));
        let sum: f32 = (first..=last).map(|n| old[i + n * next - at * next]).sum();
        *value = sum / (last - first + 1) as f32;
    }
}

/// The grid, its lists and the marks.
pub fn marks(view: &PieceView, extra: &Extra) -> Vec<[f32; 4]> {
    let (low, high) = bounds(&view.outline);
    let (low, high) =
        if low.x <= high.x { (v(low) - 1.0, v(high) + 1.0) } else { (Vec2::ZERO, Vec2::ONE) };
    let size = ((high - low) / CELL_MM).ceil().max(Vec2::splat(2.0)).as_uvec2();
    let (columns, rows) = (size.x as usize, size.y as usize);
    let list = work_marks(view, extra);
    let cells_of = |low_mm: Vec2, high_mm: Vec2| {
        let first = ((low_mm - low) / CELL_MM).floor().max(Vec2::ZERO).as_uvec2();
        let last = ((high_mm - low) / CELL_MM).floor();
        let none = last.min_element() < 0.0;
        let last = last.max(Vec2::ZERO).as_uvec2().min(size - 1);
        let end = if none { first.x } else { last.x + 1 };
        (first.x..end).flat_map(move |x| (first.y..=last.y).map(move |y| (y * size.x + x) as usize))
    };
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); columns * rows];
    for (i, mark) in list.iter().enumerate() {
        cells_of(mark.low, mark.high).for_each(|cell| near[cell].push(i));
    }

    // Dye, glue, water and the skived part, at the centre of each cell.
    let mut amounts = vec![[0.0f32; 4]; columns * rows];
    let centre = |cell: usize| {
        let place = Vec2::new((cell % columns) as f32 + 0.5, (cell / columns) as f32 + 0.5);
        low + place * CELL_MM
    };
    let cover =
        |amounts: &mut [[f32; 4]], at: Point, radius: f32, soft: f32, kind: usize, most: f32| {
            for cell in cells_of(v(at) - radius, v(at) + radius) {
                let inside = ((radius - centre(cell).distance(v(at))) / soft).clamp(0.0, 1.0);
                let amount = &mut amounts[cell][kind];
                *amount = match kind {
                    // More dye makes it darker.
                    0 => 1.0 - (1.0 - *amount) * (1.0 - most * inside),
                    _ => amount.max(most * inside),
                };
            }
        };
    let or = |mm: f32, small: f32| if mm > 0.0 { mm } else { small };
    let (dye_mm, glue_mm) = (or(extra.dye_mm, 10.0), or(extra.glue_mm, 5.0));
    for (kind, at, pressure) in &view.dabs {
        match kind {
            StepKind::Dye => {
                cover(&mut amounts, *at, dye_mm, dye_mm * 0.6, 0, 0.42 * (0.4 + 0.6 * pressure))
            }
            StepKind::Glue => cover(&mut amounts, *at, glue_mm, 1.5, 1, 1.0),
            _ => {}
        }
    }
    // Dye goes a small distance into the leather around it. Thus strokes do not make a grid.
    let mut dye: Vec<f32> = amounts.iter().map(|amount| amount[0]).collect();
    let far = ((dye_mm / CELL_MM - 1.0) / 2.0).round().max(2.0) as usize;
    spread(&mut dye, columns, 1, far);
    spread(&mut dye, columns, columns, far);
    amounts.iter_mut().zip(dye).for_each(|(amount, dye)| amount[0] = dye);
    // A healed skin is darker than the leather around it.
    for (at, radius) in &extra.flaws {
        cover(&mut amounts, *at, radius.max(CELL_MM), radius.max(CELL_MM), 0, 0.8);
    }
    for (at, radius) in &extra.wet {
        cover(&mut amounts, *at, *radius, 3.5, 2, 1.0);
    }
    let width = extra.skive_width_mm.max(1.0);
    for (line, _) in &view.skived {
        let (from, to) = bounds(line);
        for cell in cells_of(v(from) - width, v(to) + width) {
            let c = centre(cell);
            let away = distance_to_path(Point { x: c.x, y: c.y }, line);
            amounts[cell][3] = amounts[cell][3].max((1.0 - away / width).clamp(0.0, 1.0));
        }
    }

    let mut data = Vec::new();
    data.push([columns as f32, rows as f32, CELL_MM, 0.0]);
    data.push([low.x, low.y, 0.0, 0.0]);
    let mut first = data.len() + 2 * near.len();
    for (list, [dye, glue, wet, skived]) in near.iter().zip(&amounts) {
        data.push([first as f32, list.len() as f32, *skived, 0.0]);
        data.push([*dye, *glue, *wet, 0.0]);
        first += 2 * list.len();
    }
    for i in near.iter().flatten() {
        data.extend([list[*i].numbers, list[*i].kind]);
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(holes: usize) -> PieceView {
        let p = |x, y| Point { x, y };
        let hole = |i: usize| Hole { at: p(i as f32 * 0.5 - 40.0, 0.0), angle_rad: 0.7, open: 1.0 };
        PieceView {
            outline: vec![p(-50.0, -20.0), p(50.0, -20.0), p(50.0, 20.0), p(-50.0, 20.0)],
            holes: (0..holes).map(hole).collect(),
            ..default()
        }
    }

    /// The numbers of all marks in the cell at `p`.
    fn read(data: &[[f32; 4]], p: Vec2) -> Vec<[f32; 4]> {
        let c = ((p - Vec2::new(data[1][0], data[1][1])) / data[0][2]).floor();
        let cell = data[2 + 2 * (c.y * data[0][0] + c.x) as usize];
        (0..cell[1] as usize).map(|i| data[cell[0] as usize + 2 * i]).collect()
    }

    #[test]
    fn dye_becomes_even_and_an_even_area_does_not_change() {
        let mut dye: Vec<f32> = (0..70).map(|i| if i % 5 == 2 { 1.0 } else { 0.0 }).collect();
        spread(&mut dye, 10, 1, 2);
        assert!(
            dye.iter()
                .enumerate()
                .all(|(i, d)| !(2..8).contains(&(i % 10)) || (d - 0.2).abs() < 1e-5)
        );
        let mut even = vec![0.4; 70];
        spread(&mut even, 10, 1, 2);
        spread(&mut even, 10, 10, 2);
        assert!(even.iter().all(|d| (d - 0.4).abs() < 1e-5));
    }

    #[test]
    fn a_cell_has_each_mark_that_reaches_it() {
        let view = view(150);
        let data = marks(&view, &Extra::default());
        for i in 0..1000 {
            let p = Vec2::new((i % 97) as f32 - 48.0, (i % 37) as f32 - 18.0);
            let found = read(&data, p);
            for hole in view.holes.iter().filter(|h| v(h.at).distance(p) <= 3.0) {
                assert!(found.iter().any(|m| m[0] == hole.at.x && m[1] == hole.at.y));
            }
        }
        assert!(read(&data, Vec2::new(0.0, 15.0)).is_empty());
    }

    #[test]
    fn dye_and_glue_stay_near_their_dabs() {
        let mut view = view(0);
        view.dabs.push((StepKind::Glue, Point { x: 40.0, y: 10.0 }, 1.0));
        let data = marks(&view, &Extra::default());
        let cells = (data[0][0] * data[0][1]) as usize;
        let glue = (0..cells).filter(|i| data[3 + 2 * i][1] > 0.0).count();
        assert!((10..40).contains(&glue), "{glue}");
        assert_eq!(data.len(), 2 + 2 * cells);
    }

    #[test]
    fn work_on_a_joined_edge_changes_only_the_same_edge() {
        let edge = |y: f32| EdgeState {
            path: vec![Point { x: -50.0, y }, Point { x: 50.0, y }],
            sanded: 1.0,
            beveled: 0.0,
            finished: 0.0,
            method: Edge::Raw,
            sanded_parts: Vec::new(),
            finished_parts: Vec::new(),
        };
        let count = |y: f32| {
            work_marks(&view(0), &Extra { joined_edges: vec![edge(y)], ..default() }).len()
        };
        assert_eq!(count(5.0), 0);
        assert_eq!(count(-20.5), 50);
    }

    #[test]
    fn an_empty_view_is_safe() {
        assert!(marks(&PieceView::default(), &Extra::default()).len() >= 10);
    }
}
