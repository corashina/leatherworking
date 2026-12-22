use leather_core::{Point, polygon_contains};
use serde::{Deserialize, Serialize};

use crate::catalog::{Grade, SizeMm};

/// Two pieces need this distance between them on a sheet.
pub const CUT_GAP_MM: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlawKind {
    Scar,
    Bite,
    Vein,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flaw {
    pub kind: FlawKind,
    pub at: Point,
    pub radius_mm: f32,
}

/// One rectangle of leather. Its centre is 0,0. All points are in mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub id: u32,
    pub leather: String,
    pub grade: Grade,
    pub size_mm: SizeMm,
    pub flaws: Vec<Flaw>,
    /// The outlines of the pieces that the player cut from this sheet.
    pub used: Vec<Vec<Point>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// The outline has less than 3 points, or a number is not finite.
    BadOutline,
    OutsideSheet,
    NoSpace,
}

impl Sheet {
    /// `true` when the outline is on the sheet and does not touch a used part.
    pub fn check_place(&self, outline: &[Point]) -> Result<(), PlaceError> {
        if outline.len() < 3 || !outline.iter().all(|p| p.is_finite()) {
            return Err(PlaceError::BadOutline);
        }
        let [w, h] = self.size_mm.map(|v| v / 2.0 + 1e-3);
        if outline.iter().any(|p| p.x.abs() > w || p.y.abs() > h) {
            return Err(PlaceError::OutsideSheet);
        }
        if self.used.iter().any(|other| too_near(outline, other)) {
            return Err(PlaceError::NoSpace);
        }
        Ok(())
    }

    /// The flaws that are on a piece with this outline.
    pub fn flaws_on<'a>(&'a self, outline: &'a [Point]) -> impl Iterator<Item = &'a Flaw> {
        self.flaws.iter().filter(|flaw| {
            polygon_contains(outline, flaw.at)
                || edges(outline).any(|(a, b)| point_distance(flaw.at, a, b) < flaw.radius_mm)
        })
    }
}

/// `true` when the size fits in the sheet. A quarter turn is allowed.
pub fn fits(size: SizeMm, sheet: SizeMm) -> bool {
    (size[0] <= sheet[0] && size[1] <= sheet[1]) || (size[1] <= sheet[0] && size[0] <= sheet[1])
}

/// Puts rectangles on new sheets in rows. Gives the outlines for each sheet.
/// `None` when a piece is too large for the sheet.
pub fn pack(pieces: &[SizeMm], sheet: SizeMm) -> Option<Vec<Vec<Vec<Point>>>> {
    // Each piece lies with its long side along the sheet's long side, when the sheet permits it.
    let turn = |[w, h]: SizeMm| [h, w];
    let long_x = sheet[0] >= sheet[1];
    let mut pieces: Vec<_> = pieces
        .iter()
        .map(|&piece| {
            let along = if (piece[0] >= piece[1]) == long_x { piece } else { turn(piece) };
            let on_sheet = |p: SizeMm| p[0] <= sheet[0] && p[1] <= sheet[1];
            [along, turn(along)].into_iter().find(|p| on_sheet(*p))
        })
        .collect::<Option<_>>()?;
    pieces.sort_by(|a, b| b[1].total_cmp(&a[1]));

    let mut sheets = Vec::new();
    // The rows: the sheet, the low side, the height and the used width.
    let mut rows: Vec<(usize, f32, f32, f32)> = Vec::new();
    for [w, h] in pieces {
        let room = rows.iter().position(|row| h <= row.2 && row.3 + w <= sheet[0]);
        let i = room.unwrap_or_else(|| {
            let last = rows.last().map(|row| (row.0, row.1 + row.2 + CUT_GAP_MM));
            let (on, low) = last.filter(|(_, low)| low + h <= sheet[1]).unwrap_or_else(|| {
                sheets.push(Vec::new());
                (sheets.len() - 1, 0.0)
            });
            rows.push((on, low, h, 0.0));
            rows.len() - 1
        });
        let (on, low, _, left) = &mut rows[i];
        sheets[*on].push(rectangle(*left - sheet[0] / 2.0, *low - sheet[1] / 2.0, w, h));
        *left += w + CUT_GAP_MM;
    }
    Some(sheets)
}

fn rectangle(left: f32, low: f32, w: f32, h: f32) -> Vec<Point> {
    [(left, low), (left + w, low), (left + w, low + h), (left, low + h)]
        .map(|(x, y)| Point { x, y })
        .to_vec()
}

/// `true` when two outlines overlap or have less than `CUT_GAP_MM` between them.
fn too_near(a: &[Point], b: &[Point]) -> bool {
    let (a_box, b_box) = (bounds(a), bounds(b));
    let apart =
        |i: usize| a_box.1[i] + CUT_GAP_MM <= b_box.0[i] || b_box.1[i] + CUT_GAP_MM <= a_box.0[i];
    if apart(0) || apart(1) {
        return false;
    }
    polygon_contains(a, b[0])
        || polygon_contains(b, a[0])
        || edges(a).any(|(p, q)| edges(b).any(|(r, s)| segments_near(p, q, r, s)))
}

fn bounds(outline: &[Point]) -> ([f32; 2], [f32; 2]) {
    outline.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(low, high), p| {
        ([low[0].min(p.x), low[1].min(p.y)], [high[0].max(p.x), high[1].max(p.y)])
    })
}

/// The sides of a closed outline.
fn edges(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    (0..outline.len()).map(|i| (outline[i], outline[(i + 1) % outline.len()]))
}

fn segments_near(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let cross = side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0;
    // Rectangles from `pack` can be exactly at the gap, so a small error is allowed.
    let gap = CUT_GAP_MM - 1e-3;
    cross
        || [(a, c, d), (b, c, d), (c, a, b), (d, a, b)]
            .iter()
            .any(|(p, q, r)| point_distance(*p, *q, *r) < gap)
}

fn point_distance(p: Point, a: Point, b: Point) -> f32 {
    leather_core::distance_to_path(p, &[a, b])
}

/// Makes the same flaws from the same `seed`. Changes `seed`.
pub(crate) fn make_flaws(seed: &mut u64, size: SizeMm, per_dm2: f32) -> Vec<Flaw> {
    let count = size[0] * size[1] / 10_000.0 * per_dm2 + random(seed);
    (0..count as usize)
        .map(|_| {
            let (kind, small, large) = match (random(seed) * 3.0) as u8 {
                0 => (FlawKind::Scar, 3.0, 9.0),
                1 => (FlawKind::Bite, 1.0, 2.5),
                _ => (FlawKind::Vein, 4.0, 10.0),
            };
            let place = |length: f32, r: f32| (r - 0.5) * length;
            let at = Point { x: place(size[0], random(seed)), y: place(size[1], random(seed)) };
            Flaw { kind, at, radius_mm: small + (large - small) * random(seed) }
        })
        .collect()
}

/// SplitMix64. Gives 0.0..1.0.
fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}
