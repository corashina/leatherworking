use leather_core::Point;
use leather_data::{Ground, Laid, Space};

/// What the current step wants.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// Put these patterns on the hide.
    Layout { pieces: Vec<String> },
    /// Follow these lines. The player can start at any place, go in the two directions, and continue
    /// at a different place. `ItemWork::open_lines` gives the parts without work.
    Paths(Vec<PathTarget>),
    /// Hit these places. `ItemWork::next_hit` gives the usual next one, and `ItemWork::open_places`
    /// gives all that are possible now.
    Hits(Vec<HitTarget>),
    /// Pull `count` stitches on this row. `ItemWork::open_places` gives all that are possible now.
    Stitches { seam: String, line: usize, count: usize },
    /// Cover these edges.
    Edge(Vec<PathTarget>),
    /// Cover the full piece.
    Area { piece: String, outline: Vec<Point> },
    /// Press along this fold line.
    Press { piece: String, line: [Point; 2] },
    /// Press the full piece, from the centre to the edges.
    PressArea { piece: String, outline: Vec<Point> },
    /// Pull at each of these places. A braid needs their order. The pull goes to the left of
    /// `HitTarget::angle_rad`: across the braid, or out over the edge of the last.
    /// `ItemWork::next_place` gives the next one.
    Pulls { piece: String, places: Vec<HitTarget> },
    /// Select a design for this space. `ItemWork::drawing` gives its lines.
    Design { piece: String, space: Space, laid: Option<(String, Laid)> },
    /// Cover this ground, but not the picture. `GROUND_REACH_MM` is the radius of the tool.
    Ground { piece: String, ground: Ground },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PathTarget {
    pub piece: String,
    /// The first point is also the last point when the path is closed.
    pub path: Vec<Point>,
    pub closed: bool,
    /// The largest error to the right and to the left, at equal steps along the path. Empty: other
    /// lines are not important.
    pub(crate) space: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HitTarget {
    pub piece: String,
    pub at: Point,
    /// The direction of the tool. The slant of a slit is included. 0.0 for a round tool.
    pub angle_rad: f32,
}

/// A place where the next hit or pull can be.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenPlace {
    /// For `Gesture::GoTo`.
    pub place: usize,
    pub target: HitTarget,
    /// The other hole of a stitch. The player can also pull the stitch there.
    pub other: Option<Point>,
}

impl PathTarget {
    pub(crate) fn new(piece: &str, path: Vec<Point>) -> Self {
        let closed = path.len() > 2 && path[0].distance(path[path.len() - 1]) < 0.01;
        Self { piece: piece.into(), path, closed, space: Vec::new() }
    }
}
