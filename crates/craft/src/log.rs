//! The records of the player's work, and their short text form.
//! Lengths are kept in steps of 0.01 mm, so the text gives back exactly the same work.

use leather_core::Point;
use leather_data::Laid;
use serde::{Deserialize, Serialize};

/// No coordinate is larger than this.
pub const MAX_MM: f32 = 10_000.0;

/// All records of one step, or of one part of a step. It uses only one kind of record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepLog {
    pub id: String,
    /// The part of the step. A step with one part does not write it.
    #[serde(default, skip_serializing_if = "is_first")]
    pub part: usize,
    pub state: State,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<PlaceLog>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<PathLog>,
    #[serde(default, skip_serializing_if = "Hits::is_empty")]
    pub hits: Hits,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pulls: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covers: Vec<CoverLog>,
    /// The target of each hit or pull. Empty: the player worked in the order of the targets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Open,
    Done,
    /// The player skipped it.
    Skipped,
    /// It needs a step that the player skipped.
    NotNeeded,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceLog {
    pub piece: String,
    pub at: Point,
    pub turn_deg: f32,
    /// The size of a design, 0..=1. A pattern of the layout does not write it.
    #[serde(default = "full_size", skip_serializing_if = "is_full_size")]
    pub scale: f32,
}

impl PlaceLog {
    /// The place of a design. Then `piece` is the id of the design.
    pub fn laid(&self) -> Laid {
        Laid { at: self.at, turn_deg: self.turn_deg, scale: self.scale }
    }
}

fn full_size() -> f32 {
    1.0
}

fn is_full_size(scale: &f32) -> bool {
    *scale == 1.0
}

impl PlaceLog {
    /// The outline of the piece at this place, in the space of the sheet.
    pub fn on_sheet(&self, outline: &[Point]) -> Vec<Point> {
        let (sin, cos) = self.turn_deg.to_radians().sin_cos();
        let turned = outline.iter().map(|p| Point {
            x: self.at.x + p.x * cos - p.y * sin,
            y: self.at.y + p.x * sin + p.y * cos,
        });
        turned.collect()
    }
}

/// The work on one part of a line. A line has more than one part when the player worked at
/// different places.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathLog {
    /// Index of the target.
    pub path: usize,
    /// Where the part starts, along the target.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub from: f32,
    /// Where the part ends, along the target.
    pub mm: f32,
    /// The places of the tool, from the start of the part to its end.
    pub points: Points,
}

/// One coat on one target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverLog {
    /// Index of the target.
    pub target: usize,
    /// The coat is complete.
    pub full: bool,
    pub dabs: Dabs,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitMark {
    pub at: Point,
    pub angle_rad: f32,
    pub force: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub at: Point,
    pub pressure: f32,
}

/// Text form: x, y of the first point, then the difference to the point before.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<i64>", into = "Vec<i64>")]
pub struct Points(pub Vec<Point>);

/// Text form: x, y as for `Points`, then the pressure.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<i64>", into = "Vec<i64>")]
pub struct Dabs(pub Vec<Dab>);

/// Text form: x, y as for `Points`, then the angle and the force.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<i64>", into = "Vec<i64>")]
pub struct Hits(pub Vec<HitMark>);

impl StepLog {
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
            && self.paths.is_empty()
            && self.hits.is_empty()
            && self.pulls.is_empty()
            && self.covers.is_empty()
    }

    /// The number of hits or pulls. A step has only one of them.
    pub fn count(&self) -> usize {
        self.hits.0.len().max(self.pulls.len())
    }

    /// The target of hit or pull `i`.
    pub fn target_of(&self, i: usize) -> usize {
        self.order.get(i).copied().unwrap_or(i)
    }

    /// The targets with a hit or a pull, in the order of the work.
    pub fn targets(&self) -> impl DoubleEndedIterator<Item = usize> {
        (0..self.count()).map(|i| self.target_of(i))
    }

    /// The number of the hit or the pull at each of `all` targets.
    pub fn at_targets(&self, all: usize) -> Vec<Option<usize>> {
        let mut found = vec![None; all];
        for (i, target) in self.targets().enumerate() {
            if let Some(place) = found.get_mut(target) {
                *place = Some(i);
            }
        }
        found
    }

    /// Call it before the record gets a hit or a pull at this target.
    pub fn next_is(&mut self, target: usize) {
        if self.order.is_empty() {
            if target == self.count() {
                return;
            }
            self.order = (0..self.count()).collect();
        }
        self.order.push(target);
    }

    /// Keeps only the first hits or pulls.
    pub fn keep_first(&mut self, count: usize) {
        self.hits.0.truncate(count);
        self.pulls.truncate(count);
        self.order.truncate(count);
    }
}

impl Hits {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn is_zero(mm: &f32) -> bool {
    *mm == 0.0
}

fn is_first(part: &usize) -> bool {
    *part == 0
}

fn to_int(x: f32) -> i64 {
    (x * 100.0).round() as i64
}

fn from_int(i: i64) -> f32 {
    i as f32 / 100.0
}

/// The nearest value that the text can hold.
pub fn exact(x: f32) -> f32 {
    from_int(to_int(x.clamp(-MAX_MM, MAX_MM)))
}

pub fn exact_point(p: Point) -> Point {
    Point { x: exact(p.x), y: exact(p.y) }
}

fn write<const N: usize>(rows: impl Iterator<Item = (Point, [f32; N])>) -> Vec<i64> {
    let (mut x0, mut y0) = (0, 0);
    let mut out = Vec::new();
    for (p, rest) in rows {
        let (x, y) = (to_int(p.x), to_int(p.y));
        out.extend([x - x0, y - y0]);
        out.extend(rest.map(to_int));
        (x0, y0) = (x, y);
    }
    out
}

fn read<const N: usize>(ints: &[i64]) -> Result<Vec<(Point, [f32; N])>, String> {
    let limit = to_int(MAX_MM);
    if !ints.len().is_multiple_of(N + 2) {
        return Err("a record is not complete".into());
    }
    let (mut x, mut y) = (0i64, 0i64);
    ints.chunks_exact(N + 2)
        .map(|row| {
            (x, y) = (x.saturating_add(row[0]), y.saturating_add(row[1]));
            if [x, y].iter().chain(&row[2..]).any(|v| !(-limit..=limit).contains(v)) {
                return Err("a number is too large".to_string());
            }
            let rest = std::array::from_fn(|i| from_int(row[i + 2]));
            Ok((Point { x: from_int(x), y: from_int(y) }, rest))
        })
        .collect()
}

impl From<Points> for Vec<i64> {
    fn from(p: Points) -> Self {
        write(p.0.iter().map(|p| (*p, [])))
    }
}

impl TryFrom<Vec<i64>> for Points {
    type Error = String;
    fn try_from(ints: Vec<i64>) -> Result<Self, String> {
        Ok(Self(read::<0>(&ints)?.into_iter().map(|(p, _)| p).collect()))
    }
}

impl From<Dabs> for Vec<i64> {
    fn from(d: Dabs) -> Self {
        write(d.0.iter().map(|d| (d.at, [d.pressure])))
    }
}

impl TryFrom<Vec<i64>> for Dabs {
    type Error = String;
    fn try_from(ints: Vec<i64>) -> Result<Self, String> {
        let rows = read::<1>(&ints)?.into_iter();
        Ok(Self(rows.map(|(at, [pressure])| Dab { at, pressure }).collect()))
    }
}

impl From<Hits> for Vec<i64> {
    fn from(h: Hits) -> Self {
        write(h.0.iter().map(|h| (h.at, [h.angle_rad, h.force])))
    }
}

impl TryFrom<Vec<i64>> for Hits {
    type Error = String;
    fn try_from(ints: Vec<i64>) -> Result<Self, String> {
        let rows = read::<2>(&ints)?.into_iter();
        let hit = |(at, [angle_rad, force]): (Point, [f32; 2])| HitMark { at, angle_rad, force };
        Ok(Self(rows.map(hit).collect()))
    }
}
