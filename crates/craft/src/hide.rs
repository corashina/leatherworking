//! The sheet of leather that the player bought, for the layout step.

use leather_core::{Point, distance_to_path, polygon_contains};
use leather_data::{Placed, Sheet};
use serde::{Deserialize, Serialize};

/// Two outlines this near to each other only touch.
const TOUCH_MM: f32 = 0.1;

/// All points are in the space of `Gesture::Place`: the lower left corner is 0,0.
/// It holds the pieces of the main leather only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hide {
    /// The number of the sheet in the stock of the player. `craft` does not use it.
    pub id: u32,
    pub width_mm: f32,
    pub height_mm: f32,
    /// A good place for each pattern.
    pub good: Vec<GoodPlace>,
    pub flaws: Vec<Flaw>,
    /// The parts that the player cut out before.
    pub used: Vec<Vec<Point>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoodPlace {
    pub piece: String,
    pub at: Point,
    /// Turned by 90 degrees.
    pub turned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flaw {
    pub at: Point,
    pub radius_mm: f32,
}

impl Hide {
    pub fn sheet(&self) -> Sheet {
        let place = |p: &GoodPlace| Placed {
            piece: p.piece.clone(),
            mirrored: false,
            turned: p.turned,
            at: p.at,
        };
        Sheet {
            width_mm: self.width_mm,
            height_mm: self.height_mm,
            pieces: self.good.iter().map(place).collect(),
        }
    }

    /// The number of flaws on a pattern with this outline.
    pub(crate) fn flaws_on(&self, outline: &[Point]) -> usize {
        self.find_flaws(outline).count()
    }

    pub(crate) fn find_flaws(&self, outline: &[Point]) -> impl Iterator<Item = &Flaw> {
        let line = closed(outline);
        self.flaws.iter().filter(move |flaw| {
            polygon_contains(outline, flaw.at) || distance_to_path(flaw.at, &line) < flaw.radius_mm
        })
    }

    /// True when a part of the pattern is not on free leather.
    pub(crate) fn is_off(&self, outline: &[Point]) -> bool {
        let on_sheet = |p: &Point| {
            (-TOUCH_MM..=self.width_mm + TOUCH_MM).contains(&p.x)
                && (-TOUCH_MM..=self.height_mm + TOUCH_MM).contains(&p.y)
        };
        !outline.iter().all(on_sheet) || self.used.iter().any(|used| overlap(outline, used))
    }

    pub(crate) fn is_correct(&self) -> bool {
        let size = |mm: f32| mm.is_finite() && mm > 0.0;
        size(self.width_mm)
            && size(self.height_mm)
            && self.good.iter().all(|p| p.at.is_finite())
            && self.flaws.iter().all(|f| f.at.is_finite() && size(f.radius_mm))
            && self.used.iter().all(|u| u.len() > 2 && u.iter().all(|p| p.is_finite()))
    }
}

/// Outlines that only touch do not overlap.
pub(crate) fn overlap(a: &[Point], b: &[Point]) -> bool {
    let is_in = |a: &[Point], b: &[Point]| {
        let line = closed(b);
        let inside = |p: &Point| polygon_contains(b, *p) && distance_to_path(*p, &line) > TOUCH_MM;
        samples(a).any(|p| inside(&p))
    };
    is_in(a, b) || is_in(b, a)
}

fn closed(outline: &[Point]) -> Vec<Point> {
    outline.iter().chain(outline.first()).copied().collect()
}

/// Places on the outline, 2 mm apart or less.
fn samples(outline: &[Point]) -> impl Iterator<Item = Point> {
    (0..outline.len()).flat_map(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        let count = (a.distance(b) / 2.0).ceil().max(1.0) as usize;
        (0..count).map(move |k| a.lerp(b, k as f32 / count as f32))
    })
}
