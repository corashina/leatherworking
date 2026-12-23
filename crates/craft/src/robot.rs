//! A test player. It uses only the public targets, so it can also play through the real plugins.
//! It stops the program with a message when the work does not continue. The game uses it only for the
//! steps that an exercise prepares. The tests play all exercises.

use leather_core::{
    Point, angle_along, distance_to_path, path_length, point_along, polygon_contains,
};
use leather_data::{ColorUse, DESIGNS, find_design, shape::bounds};

use crate::{Change, GROUND_REACH_MM, Gesture, HitTarget, ItemWork, Target, surface_reach_mm};

/// How exact the player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    /// The distance from each line, hole and edge.
    pub error_mm: f32,
    /// 1.0 is correct.
    pub tension: f32,
}

impl Player {
    pub const PERFECT: Self = Self { error_mm: 0.0, tension: 1.0 };
}

/// The colours that the player selects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub colors: Vec<(ColorUse, String)>,
    /// The id of a design. `None`: the first design that is not too large.
    pub design: Option<String>,
}

impl Style {
    /// Reads `dye=black+thread=red+design=star`. The uses are `dye`, `thread`, `edge` and `metal`.
    pub fn parse(text: &str) -> Option<Self> {
        let is_design = |word: &&str| word.starts_with("design=");
        let design = text.split('+').find(is_design).map(|word| word["design=".len()..].into());
        let read = |word: &str| {
            let (what, id) = word.split_once('=')?;
            let what = match what {
                "dye" => ColorUse::Dye,
                "thread" => ColorUse::Thread,
                "edge" => ColorUse::Edge,
                "metal" => ColorUse::Metal,
                _ => return None,
            };
            Some((what, id.to_string()))
        };
        let words = text.split('+').filter(|word| !word.is_empty() && !is_design(word));
        Some(Self { colors: words.map(read).collect::<Option<_>>()?, design })
    }

    /// Selects what is possible in the current step. Call it at the start of each step.
    pub fn select(&self, work: &mut ItemWork) {
        if let (Target::Design { space, .. }, Some(id)) = (work.target(), &self.design) {
            let laid = find_design(id).expect("the design exists").first_place(&space);
            let design = Gesture::Design { id: id.clone(), laid };
            work.apply(design).expect("the design is not too large");
        }
        for (what, id) in &self.colors {
            if work.open_color() == Some(*what) {
                let color = Gesture::Color { what: *what, id: id.clone() };
                work.apply(color).expect("the data has this colour");
            }
        }
    }
}

/// One pass over the work that is open now. A step with more pieces or coats needs more passes.
pub fn gestures(work: &ItemWork, player: &Player) -> Vec<Gesture> {
    let active = work.active_piece().unwrap_or_default();
    let mut out = Vec::new();
    match work.target() {
        Target::Layout { pieces } => {
            let sheet = work.sheet();
            for (i, piece) in pieces.into_iter().enumerate() {
                let placed = sheet.pieces.iter().find(|p| p.piece == piece);
                // A piece of another leather is not on the sheet.
                let aside = Point { x: -500.0, y: 500.0 * i as f32 };
                let (at, turned) = placed.map_or((aside, false), |p| (p.at, p.turned));
                out.push(Gesture::Place { piece, at, turn_deg: if turned { 90.0 } else { 0.0 } });
            }
        }
        Target::Design { space, laid, .. } => {
            let design = DESIGNS.iter().find(|design| design.fits(&space));
            let first = design.map(|d| (d.id.to_string(), d.first_place(&space)));
            let laid = laid.or(first).into_iter();
            out.extend(laid.map(|(id, laid)| Gesture::Design { id, laid }));
        }
        Target::Paths(paths) => {
            for path in paths.iter().filter(|p| p.piece == active) {
                along(&path.path, 1.0, player.error_mm, |at| out.push(Gesture::Follow { at }));
                out.push(Gesture::Lift);
            }
        }
        Target::Hits(_) => {
            let hit = |h: &HitTarget| Gesture::Hit {
                at: Point { x: h.at.x + player.error_mm, y: h.at.y },
                angle_rad: h.angle_rad,
                force: 0.9,
            };
            let open = work.open_places();
            // The work goes on by itself, but not after somebody worked in a different order.
            let first = open.first().map(|open| open.place);
            let last = work.current().targets().next_back();
            let is_usual = first == work.next_index() && last != first.map(|n| n + 1);
            for open in open {
                if !is_usual {
                    out.push(Gesture::GoTo { place: open.place });
                }
                out.push(hit(&open.target));
            }
        }
        Target::Edge(paths) => {
            for path in paths.iter().filter(|p| p.piece == active) {
                let cover = |at| out.push(Gesture::Cover { at, pressure: 0.8 });
                along(&path.path, 2.5, player.error_mm, cover);
            }
            out.push(Gesture::Lift);
        }
        Target::Area { outline, .. } => {
            out.extend(strokes(&outline).map(|at| Gesture::Cover { at, pressure: 0.8 }));
            out.push(Gesture::Lift);
        }
        Target::Ground { ground, .. } => {
            // Close rows, because the ground is narrow in some places.
            let (low, high) = bounds(&ground.outline);
            let (across, down) = (0.8 * GROUND_REACH_MM, 0.5 * GROUND_REACH_MM);
            let count = |from: f32, to: f32, step: f32| ((to - from) / step).ceil() as usize;
            for j in 0..=count(low.y, high.y, down) {
                for i in 0..=count(low.x, high.x, across) {
                    let at = Point { x: low.x + i as f32 * across, y: low.y + j as f32 * down };
                    if ground.contains(at) {
                        out.push(Gesture::Cover { at, pressure: 0.8 });
                    }
                }
            }
            out.push(Gesture::Lift);
        }
        Target::PressArea { outline, .. } => {
            let (low, high) = bounds(&outline);
            let centre = low.lerp(high, 0.5);
            let mut places: Vec<Point> = strokes(&outline).collect();
            places.sort_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre)));
            out.extend(places.into_iter().map(|at| Gesture::Press { at, pressure: 0.8 }));
            out.push(Gesture::Lift);
        }
        Target::Stitches { .. } | Target::Pulls { .. } => {
            let count = work.pulls_left();
            out.extend((0..count).map(|_| Gesture::Pull { tension: player.tension }));
        }
        Target::Press { line, .. } => {
            let press = |at| out.push(Gesture::Press { at, pressure: 0.8 });
            along(&line, 2.5, player.error_mm, press);
            out.push(Gesture::Lift);
        }
    }
    out
}

/// Places in strokes side by side that cover the full outline. The tool stays near to the piece.
fn strokes(outline: &[Point]) -> impl Iterator<Item = Point> {
    let edge: Vec<Point> = outline.iter().chain(outline.first()).copied().collect();
    let (low, high) = bounds(outline);
    let step = surface_reach_mm(outline) / 2.0;
    let count = |from: f32, to: f32| ((to - from) / step / 2.0).ceil() as usize;
    let (columns, rows) = (count(low.x, high.x), count(low.y, high.y));
    (0..rows)
        .flat_map(move |j| {
            let y = low.y + (2 * j + 1) as f32 * step;
            (0..columns).map(move |i| Point { x: low.x + (2 * i + 1) as f32 * step, y })
        })
        .filter(move |p| polygon_contains(&edge, *p) || distance_to_path(*p, &edge) <= step)
}

/// Visits the path at equal steps, `error` mm to its left.
fn along(path: &[Point], step: f32, error: f32, mut visit: impl FnMut(Point)) {
    let length = path_length(path);
    let count = (length / step).ceil().max(1.0) as usize;
    for i in 0..=count {
        let mm = length * i as f32 / count as f32;
        let (p, angle) = (point_along(path, mm), angle_along(path, mm));
        visit(Point { x: p.x - error * angle.sin(), y: p.y + error * angle.cos() });
    }
}

/// Works until the current step is complete. It does not go to the next step.
pub fn play_step(work: &mut ItemWork, player: &Player) {
    for _ in 0..100 {
        if work.progress() >= 1.0 {
            return;
        }
        for gesture in gestures(work, player) {
            work.apply(gesture).expect("the target accepts its gesture");
        }
    }
    panic!("no progress: {:?} {:?} at {}", work.step(), work.part(), work.progress());
}

/// Works until the item is complete. Gives the last change.
pub fn finish(work: &mut ItemWork, player: &Player) -> Change {
    let mut change = Change::None;
    while work.step().is_some() {
        play_step(work, player);
        change = work.apply(Gesture::NextStep).expect("the step is complete");
    }
    change
}
