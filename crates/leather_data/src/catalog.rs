//! Loads the data files. They are inside the program.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use leather_core::{Point, angle_along, path_length, point_along};
use serde::de::DeserializeOwned;

use crate::design::Space;
use crate::model::*;
use crate::shape::{bounds, inset, span, strokes};

macro_rules! item_files {
    ($($id:literal),* $(,)?) => {
        const ITEM_FILES: &[(&str, &str)] =
            &[$(($id, include_str!(concat!("../data/items/", $id, ".json")))),*];
    };
}

// In the order of the tiers.
item_files![
    "key_fob",
    "bookmark",
    "coaster",
    "tassel",
    "luggage_tag",
    "cable_wrap",
    "card_holder",
    "coin_pouch",
    "glasses_case",
    "passport_cover",
    "valet_tray",
    "drawstring_pouch",
    "phone_sleeve",
    "folding_wallet",
    "belt",
    "watch_strap",
    "braided_bracelet",
    "dog_lead",
    "notebook_cover",
    "mate_cup_cover",
    "polishing_mitt",
    "zip_wallet",
    "clutch",
    "shoulder_bag",
    "knife_sheath",
    "rawhide_key_ring",
    "dog_collar",
    "tool_roll",
    "belt_pouch",
    "tote",
    "flap_purse",
    "satchel",
    "backpack",
    "travel_bag",
    "apron",
    "gloves",
    "hat",
    "vest",
    "ankle_boots",
    "jacket"
];

macro_rules! exercise_files {
    ($($id:literal),* $(,)?) => {
        const EXERCISE_FILES: &[(&str, &str)] =
            &[$(($id, include_str!(concat!("../data/exercises/", $id, ".json")))),*];
    };
}

// The simple techniques are first.
exercise_files![
    "straight_cut",
    "round_cut",
    "stitch_line",
    "holes",
    "stitch",
    "round_holes",
    "skive",
    "edge",
    "dye",
    "letters",
];

macro_rules! rush_files {
    ($($id:literal),* $(,)?) => {
        const RUSH_FILES: &[(&str, &str)] =
            &[$(($id, include_str!(concat!("../data/rush/", $id, ".json")))),*];
    };
}

rush_files![
    "disc",
    "heart",
    "tag",
    "zigzag",
    "ring",
    "row",
    "seam",
    "letters",
    "dye",
    "star",
    "cat",
    "bolt",
    "smile",
    "paw",
    "rivets",
    "curve",
    "wave",
    "polish",
    "colour_heart",
    "final_heart",
    "final_star",
    "final_spiral",
];

fn read<T: DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("{name}: {e}"))
}

/// The place of one hole or stitch end on a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleTarget {
    pub at: Point,
    /// Direction of the stitch line, radians, counter-clockwise from +x. The slit slant is not included.
    pub angle_rad: f32,
}

/// The place of a pattern on a sheet of leather.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub piece: String,
    /// The mirrored copy of the piece.
    pub mirrored: bool,
    /// Turned by 90 degrees.
    pub turned: bool,
    /// The centre of the piece on the sheet. The lower left corner of the sheet is 0,0.
    pub at: Point,
}

/// All pieces of the selected leather on one rectangular sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub width_mm: f32,
    pub height_mm: f32,
    pub pieces: Vec<Placed>,
}

/// The space between two patterns on the sheet.
pub const SHEET_GAP_MM: f32 = 4.0;

impl Catalog {
    /// Reads all files. An error gives the file and the line.
    pub fn load() -> Result<Self, String> {
        Ok(Self {
            leathers: read("leathers.json", include_str!("../data/leathers.json"))?,
            tools: read("tools.json", include_str!("../data/tools.json"))?,
            hardware: read("hardware.json", include_str!("../data/hardware.json"))?,
            help: read("help.json", include_str!("../data/help.json"))?,
            colors: read("colors.json", include_str!("../data/colors.json"))?,
            items: ITEM_FILES
                .iter()
                .map(|(id, text)| read(&format!("items/{id}.json"), text))
                .collect::<Result<_, _>>()?,
            exercises: EXERCISE_FILES
                .iter()
                .map(|(id, text)| read(&format!("exercises/{id}.json"), text))
                .collect::<Result<_, _>>()?,
            rush: RUSH_FILES
                .iter()
                .map(|(id, text)| read(&format!("rush/{id}.json"), text))
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn leather(&self, id: &str) -> Option<&Leather> {
        self.leathers.iter().find(|x| x.id == id)
    }

    pub fn tool(&self, id: &str) -> Option<&Tool> {
        self.tools.iter().find(|x| x.id == id)
    }

    pub fn hardware(&self, id: &str) -> Option<&Hardware> {
        self.hardware.iter().find(|x| x.id == id)
    }

    /// The colours for one use. The usual colour is first.
    pub fn colors_for(&self, what: ColorUse) -> &[Color] {
        self.colors.get(&what).map_or(&[], Vec::as_slice)
    }

    /// The colour with this id. Without an id, or with an id that we do not know, the usual colour.
    pub fn color(&self, what: ColorUse, id: Option<&str>) -> Option<&Color> {
        let colors = self.colors_for(what);
        id.and_then(|id| colors.iter().find(|c| c.id == id)).or(colors.first())
    }

    /// An item, or the scrap of an exercise or of rush mode.
    pub fn item(&self, id: &str) -> Option<&Item> {
        let exercise = || self.exercise(id).map(|x| &x.item);
        self.items.iter().find(|x| x.id == id).or_else(exercise)
    }

    /// `id` is the id of its item, for example `practice_holes`. It also finds a piece of rush mode.
    pub fn exercise(&self, id: &str) -> Option<&Exercise> {
        self.exercises.iter().chain(&self.rush).find(|x| x.item.id == id)
    }

    /// An item in one leather: only the pieces, seams and steps that this leather needs.
    /// The error is the reason in one line. The player can read it.
    pub fn job(&self, item: &str, leather: &str) -> Result<Job<'_>, String> {
        let item = self.item(item).ok_or("This item does not exist.")?;
        let leather = self.leather(leather).ok_or("This leather does not exist.")?;
        if let Some(suits) = item.leathers.iter().find(|s| s.leather == leather.id) {
            return Ok(Job { item, leather, suits });
        }
        let refusal = item.unsuitable.iter().find(|u| u.leathers.contains(&leather.id));
        Err(refusal.map_or("This leather does not suit this item.".into(), |u| u.why.clone()))
    }
}

/// The game data. The tests check that the files are correct.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::load().expect("the data files are correct"))
}

/// One item in one leather.
#[derive(Clone, Copy, Debug)]
pub struct Job<'a> {
    pub item: &'a Item,
    pub leather: &'a Leather,
    pub suits: &'a Suits,
}

impl<'a> Job<'a> {
    fn fits(&self, when: &When) -> bool {
        (when.edge.is_empty() || when.edge.contains(&self.suits.edge))
            && (when.tan.is_empty() || when.tan.contains(&self.leather.tan))
            && when.core.is_none_or(|core| core == self.suits.core)
            && when.stamp.is_none_or(|stamp| stamp == (self.leather.stamp != Stamp::No))
            && when.carve.is_none_or(|carve| carve == (self.leather.stamp == Stamp::Yes))
            && (when.leather.is_empty() || when.leather.contains(&self.leather.id))
    }

    pub fn pieces(&self) -> impl Iterator<Item = &'a Piece> {
        let job = *self;
        self.item.pieces.iter().filter(move |p| job.fits(&p.when))
    }

    pub fn piece(&self, id: &str) -> Option<&'a Piece> {
        self.pieces().find(|p| p.id == id)
    }

    pub fn seams(&self) -> impl Iterator<Item = &'a Seam> {
        let job = *self;
        self.item.seams.iter().filter(move |s| job.fits(&s.when))
    }

    pub fn seam(&self, id: &str) -> Option<&'a Seam> {
        self.seams().find(|s| s.id == id)
    }

    pub fn folds(&self) -> impl Iterator<Item = &'a Fold> {
        let job = *self;
        self.item.folds.iter().filter(move |f| job.fits(&f.when))
    }

    pub fn fittings(&self) -> impl Iterator<Item = &'a Fitting> {
        let job = *self;
        self.item.fittings.iter().filter(move |f| job.fits(&f.when))
    }

    /// The steps in the correct order.
    pub fn steps(&self) -> impl Iterator<Item = &'a Step> {
        let job = *self;
        self.item.steps.iter().filter(move |s| job.fits(&s.when))
    }

    /// The free space for a design, from a `decorate` step.
    pub fn space(&self, action: &Action) -> Option<Space> {
        let Action::Decorate { at, area_mm, turn_deg, .. } = action else { return None };
        Some(Space { at: point(*at), size_mm: *area_mm, turn_deg: *turn_deg })
    }

    /// The colour that this work puts on the item.
    pub fn color_use(&self, action: &Action) -> Option<ColorUse> {
        let is_metal = |id: &String| {
            let fitting = self.fittings().find(|f| f.id == *id);
            fitting.and_then(|f| catalog().hardware(&f.hardware)).is_some_and(|h| h.metal)
        };
        match action {
            Action::Dye { .. } => Some(ColorUse::Dye),
            Action::Stitch { .. } => Some(ColorUse::Thread),
            Action::FinishEdge { method: Edge::Paint, .. } => Some(ColorUse::Edge),
            Action::SetHardware { fittings } => {
                fittings.iter().any(is_metal).then_some(ColorUse::Metal)
            }
            Action::SetZip { .. } => Some(ColorUse::Metal),
            _ => None,
        }
    }

    /// All tools that this item needs in this leather.
    pub fn tools(&self) -> BTreeSet<&'a str> {
        self.steps().flat_map(|s| &s.tools).map(String::as_str).collect()
    }

    pub fn thickness_mm(&self, piece: &Piece) -> f32 {
        match piece.material {
            Material::Main(Layer::Outer) => self.suits.outer_mm,
            Material::Main(Layer::Inner) => self.suits.inner_mm,
            Material::Leather { mm, .. } | Material::Fabric { mm } => mm,
        }
    }

    /// The total leather thickness that a fitting holds. 0.0: it has no holes.
    pub fn grip_mm(&self, fitting: &Fitting) -> f32 {
        let pieces = fitting.holes.iter().filter_map(|h| self.piece(h.split_once('.')?.0));
        pieces.map(|p| self.thickness_mm(p)).sum()
    }

    /// The shape to cut. With a folded edge it is larger than the finished shape.
    pub fn cut_outline(&self, piece: &'a Piece) -> &'a [Point] {
        match &piece.turned_outline {
            Some(turned) if self.suits.edge == Edge::Fold => &turned.0,
            _ => &piece.outline.0,
        }
    }

    /// The outline as separate pulls of the knife. It splits at sharp corners.
    pub fn cut_strokes(&self, piece: &'a Piece) -> Vec<Vec<Point>> {
        const SHARP_DEG: f32 = 30.0;
        strokes(self.cut_outline(piece), SHARP_DEG)
    }

    /// The points of a line. `None` when its piece is not in this job.
    pub fn line(&self, line: &Line) -> Option<Vec<Point>> {
        match line {
            Line::Free(free) => self.piece(&free.piece).map(|_| free.path.0.clone()),
            Line::AlongEdge(edge) => {
                let outline = inset(&self.piece(&edge.piece)?.outline.0, edge.inset);
                let mut points = part_of(&outline, edge.from, edge.to);
                if edge.reversed {
                    points.reverse();
                }
                Some(points)
            }
        }
    }

    /// The points of a part of an edge.
    pub fn edge(&self, edge: &EdgeSpan) -> Option<Vec<Point>> {
        let piece = self.piece(&edge.piece)?;
        let Some(id) = &edge.cutout else {
            return Some(part_of(&piece.outline.0, edge.from, edge.to));
        };
        let cutout = piece.cutouts.iter().find(|c| c.id == *id)?;
        Some(part_of(&cutout.points(), None, None))
    }

    /// The number of holes of a seam. All its lines have the same number.
    pub fn hole_count(&self, seam: &Seam) -> usize {
        let line = seam.lines.first().and_then(|line| self.line(line)).unwrap_or_default();
        let spaces = (path_length(&line) / seam.spacing_mm).round().max(1.0) as usize;
        if is_closed(&line) { spaces } else { spaces + 1 }
    }

    /// The exact holes on line `line` of a seam. The holes divide the line into equal parts, thus
    /// the real spacing can be a little different from `spacing_mm`.
    pub fn holes(&self, seam: &Seam, line: usize) -> Vec<HoleTarget> {
        let Some(points) = seam.lines.get(line).and_then(|line| self.line(line)) else {
            return Vec::new();
        };
        let count = self.hole_count(seam);
        let spaces = if is_closed(&points) { count } else { count - 1 };
        let step = path_length(&points) / spaces.max(1) as f32;
        (0..count)
            .map(|i| i as f32 * step)
            .map(|mm| HoleTarget {
                at: point_along(&points, mm),
                angle_rad: angle_along(&points, mm),
            })
            .collect()
    }

    /// The smallest sheet we found for all pieces of the selected leather. It is a simple
    /// arrangement in rows, thus a person can possibly find a smaller one.
    pub fn sheet(&self) -> Sheet {
        self.sheet_limited(f32::INFINITY)
    }

    /// The same, but the sheet is not wider than `max_width_mm` if that is possible.
    pub fn sheet_limited(&self, max_width_mm: f32) -> Sheet {
        let mut boxes = Vec::new();
        for piece in self.pieces().filter(|p| matches!(p.material, Material::Main(_))) {
            let (low, high) = bounds(self.cut_outline(piece));
            let middle = low.lerp(high, 0.5);
            for mirrored in [false, true] {
                if !mirrored || piece.mirrored_copy {
                    boxes.push((
                        piece.id.clone(),
                        mirrored,
                        high.x - low.x,
                        high.y - low.y,
                        middle,
                    ));
                }
            }
        }
        let total: f32 = boxes.iter().map(|b| b.2 + b.3 + SHEET_GAP_MM).sum();
        let smallest = boxes.iter().map(|b| b.2.min(b.3)).fold(0.0, f32::max);
        let limit = max_width_mm.max(smallest);
        let mut best: Option<Sheet> = None;
        // Each possible width is the sum of some box sides. A fine search is sufficient.
        for tall in [false, true] {
            for i in 0..=400 {
                let width = (smallest + (total - smallest) * i as f32 / 400.0).min(limit);
                let sheet = rows(&boxes, width, tall);
                // The screen is wide, so of two equal sheets the wide one is better.
                let better = |b: &Sheet| {
                    let more = sheet.width_mm * sheet.height_mm - b.width_mm * b.height_mm;
                    more < -0.5 || (more < 0.5 && sheet.width_mm > b.width_mm + 0.5)
                };
                if best.as_ref().is_none_or(better) {
                    best = Some(sheet);
                }
            }
        }
        best.unwrap_or(Sheet { width_mm: 0.0, height_mm: 0.0, pieces: Vec::new() })
    }
}

type PieceBox = (String, bool, f32, f32, Point);

/// Puts the boxes in rows, the highest boxes first.
fn rows(boxes: &[PieceBox], width: f32, tall: bool) -> Sheet {
    let mut boxes: Vec<_> = boxes
        .iter()
        .map(|(id, mirrored, w, h, middle)| {
            // `tall` puts the long side up when the sheet permits it.
            let long_up = tall || w.max(*h) > width;
            let turned = if long_up { w > h } else { h > w };
            let (w, h) = if turned { (*h, *w) } else { (*w, *h) };
            (id, *mirrored, turned, w, h, *middle)
        })
        .collect();
    boxes.sort_by(|a, b| b.4.total_cmp(&a.4));
    let (mut x, mut y, mut row, mut widest) = (0.0, 0.0, 0.0f32, 0.0f32);
    let mut pieces = Vec::new();
    for (id, mirrored, turned, w, h, middle) in boxes {
        if x > 0.0 && x + w > width + 0.01 {
            x = 0.0;
            y += row + SHEET_GAP_MM;
            row = 0.0;
        }
        // The centre of the piece is not always the centre of the shape to cut.
        let (mx, my) = (if mirrored { -middle.x } else { middle.x }, middle.y);
        let (mx, my) = if turned { (-my, mx) } else { (mx, my) };
        let at = Point { x: x + w / 2.0 - mx, y: y + h / 2.0 - my };
        pieces.push(Placed { piece: id.clone(), mirrored, turned, at });
        widest = widest.max(x + w);
        row = row.max(h);
        x += w + SHEET_GAP_MM;
    }
    Sheet { width_mm: widest, height_mm: y + row, pieces }
}

fn is_closed(points: &[Point]) -> bool {
    points.len() > 2 && points[0].distance(points[points.len() - 1]) < 0.01
}

fn part_of(outline: &[Point], from: Option<[f32; 2]>, to: Option<[f32; 2]>) -> Vec<Point> {
    let start = outline.first().copied().unwrap_or_default();
    let from = from.map_or(start, point);
    span(outline, from, to.map_or(from, point))
}

impl Cutout {
    /// The outline at its place on the piece.
    pub fn points(&self) -> Vec<Point> {
        let [x, y] = self.at;
        self.outline.0.iter().map(|p| Point { x: p.x + x, y: p.y + y }).collect()
    }
}

impl Placed {
    /// Moves a point from the piece to the sheet.
    pub fn to_sheet(&self, p: Point) -> Point {
        let p = if self.mirrored { Point { x: -p.x, y: p.y } } else { p };
        let p = if self.turned { Point { x: -p.y, y: p.x } } else { p };
        Point { x: p.x + self.at.x, y: p.y + self.at.y }
    }
}

impl Place {
    /// Most pieces have no turn, and the calculation is slow for thousands of holes.
    fn sin_cos(&self) -> (f32, f32) {
        if self.turn_deg == 0.0 { (0.0, 1.0) } else { self.turn_deg.to_radians().sin_cos() }
    }

    /// Moves a point from the piece to the base piece.
    pub fn to_base(&self, p: Point) -> Point {
        let p = if self.flipped { Point { x: -p.x, y: p.y } } else { p };
        let (sin, cos) = self.sin_cos();
        Point { x: self.at[0] + p.x * cos - p.y * sin, y: self.at[1] + p.x * sin + p.y * cos }
    }

    /// Moves a point from the base piece to the piece.
    pub fn from_base(&self, p: Point) -> Point {
        let (x, y) = (p.x - self.at[0], p.y - self.at[1]);
        let (sin, cos) = self.sin_cos();
        let p = Point { x: x * cos + y * sin, y: y * cos - x * sin };
        if self.flipped { Point { x: -p.x, y: p.y } } else { p }
    }
}

#[cfg(test)]
mod tests {
    use leather_core::{polygon_contains, signed_area};

    use super::*;

    /// All items in all their leathers.
    fn jobs() -> impl Iterator<Item = Job<'static>> {
        catalog().items.iter().flat_map(|item| {
            item.leathers.iter().map(|s| catalog().job(&item.id, &s.leather).unwrap())
        })
    }

    #[test]
    fn stage_1_has_three_items_in_three_leathers() {
        for item in ["key_fob", "card_holder", "folding_wallet"] {
            for leather in ["veg_tan", "pull_up", "carpincho"] {
                let job = catalog().job(item, leather).unwrap();
                assert!(job.steps().count() >= 8, "{item} in {leather}");
                assert!(job.tools().iter().all(|t| catalog().tool(t).unwrap().stage == 1));
            }
        }
    }

    #[test]
    fn all_40_items_are_there() {
        let count = |tier| catalog().items.iter().filter(|i| i.tier == tier).count();
        assert_eq!([1, 2, 3, 4, 5, 6].map(count), [6, 7, 8, 8, 6, 5]);
        for item in &catalog().items {
            let stage = match item.tier {
                _ if ["key_fob", "card_holder", "folding_wallet"].contains(&&*item.id) => 1,
                1..=3 => 2,
                _ => 3,
            };
            assert_eq!(item.stage, stage, "{}", item.id);
        }
    }

    #[test]
    fn a_step_tells_its_colour() {
        let uses = |item, leather| -> BTreeSet<ColorUse> {
            let job = catalog().job(item, leather).unwrap();
            job.steps().filter_map(|s| job.color_use(&s.action)).collect()
        };
        use ColorUse::*;
        assert_eq!(uses("key_fob", "veg_tan"), [Dye, Metal].into());
        assert_eq!(uses("folding_wallet", "goatskin"), [Thread, Edge].into());
        assert_eq!(catalog().color(Thread, None).unwrap().id, "natural");
        assert_eq!(catalog().color(Thread, Some("gold")).unwrap().id, "natural");
        assert_eq!(catalog().color(Thread, Some("red")).unwrap().id, "red");
    }

    #[test]
    fn a_window_edge_has_points() {
        let job = catalog().job("luggage_tag", "veg_tan").unwrap();
        let edge =
            EdgeSpan { piece: "front".into(), cutout: Some("window".into()), from: None, to: None };
        assert!(path_length(&job.edge(&edge).unwrap()) > 200.0);
    }

    #[test]
    fn stage_1_has_24_tools_and_all_are_used() {
        let mut used = BTreeSet::new();
        for job in jobs().filter(|j| j.item.stage == 1) {
            used.extend(job.tools());
        }
        let stage_1 = catalog().tools.iter().filter(|t| t.stage == 1).map(|t| t.id.as_str());
        assert_eq!(used, stage_1.collect());
        assert_eq!((used.len(), catalog().tools.len()), (24, 65));
        assert_eq!(catalog().leathers.len(), 24);
    }

    #[test]
    fn an_unsuitable_leather_gives_the_reason() {
        let refusal = catalog().job("folding_wallet", "harness").unwrap_err();
        assert_eq!(refusal, "This leather is too thick. The wallet cannot close.");
        assert!(catalog().job("folding_wallet", "gold").is_err());
    }

    #[test]
    fn the_leather_changes_the_steps() {
        let has = |leather, id: &str| {
            catalog().job("folding_wallet", leather).unwrap().steps().any(|s| s.id == id)
        };
        assert!(has("veg_tan", "burnish_rim") && !has("veg_tan", "turn_outer"));
        assert!(!has("carpincho", "burnish_rim") && !has("carpincho", "sand_rim"));
        assert!(has("carpincho", "turn_outer") && has("goatskin", "paint_rim"));
    }

    #[test]
    fn a_key_fob_fits_on_a_free_scrap() {
        for job in jobs().filter(|j| j.item.id == "key_fob") {
            let s = job.sheet();
            let (long, short) = (s.width_mm.max(s.height_mm), s.width_mm.min(s.height_mm));
            assert!(long <= 150.0 && short <= 100.0, "{}: {long} x {short}", job.leather.id);
        }
    }

    #[test]
    fn the_sheet_holds_all_pieces_without_overlap() {
        for job in jobs() {
            let sheet = job.sheet();
            let mut boxes: Vec<(Point, Point)> = Vec::new();
            for placed in &sheet.pieces {
                let outline = job.cut_outline(job.piece(&placed.piece).unwrap());
                let points: Vec<Point> = outline.iter().map(|p| placed.to_sheet(*p)).collect();
                let (low, high) = bounds(&points);
                let at = format!("{} {} {}", job.item.id, job.leather.id, placed.piece);
                assert!(low.x >= -0.1 && low.y >= -0.1, "{at}: {low:?}");
                assert!(high.x <= sheet.width_mm + 0.1 && high.y <= sheet.height_mm + 0.1, "{at}");
                for (a, b) in &boxes {
                    let apart = low.x > b.x || high.x < a.x || low.y > b.y || high.y < a.y;
                    assert!(apart, "{at} is on another piece");
                }
                boxes.push((low, high));
            }
        }
    }

    #[test]
    fn a_narrow_sheet_is_possible() {
        let job = catalog().job("folding_wallet", "veg_tan").unwrap();
        assert!(job.sheet_limited(230.0).width_mm <= 230.0);
    }

    #[test]
    fn a_card_is_visible_in_each_wallet_slot() {
        let job = catalog().job("folding_wallet", "veg_tan").unwrap();
        let y = |id: &str, y: f32| job.piece(id).unwrap().place.unwrap().at[1] + y;
        const CARD: f32 = 54.0;
        // The card stands on the stitches at the base of each slot.
        let upper = y("slot_l", -23.0) + CARD - y("slot_l", 26.0);
        let front = -46.0 + 3.5 + CARD - y("front_l", 26.0);
        for visible in [upper, front] {
            assert!((4.0..8.0).contains(&visible), "{visible}");
        }
        assert!(y("slot_l", -23.0) + CARD < y("lining", 43.5), "the card is above the lining");
    }

    #[test]
    fn holes_divide_the_line_into_equal_parts() {
        for job in jobs() {
            for seam in job.seams() {
                for line in 0..seam.lines.len() {
                    let holes = job.holes(seam, line);
                    assert_eq!(holes.len(), job.hole_count(seam));
                    // A straight distance is a little shorter on a curve.
                    for pair in holes.windows(2) {
                        let d = pair[0].at.distance(pair[1].at);
                        let ok = d <= seam.spacing_mm * 1.3 && d >= seam.spacing_mm * 0.6;
                        assert!(ok, "{} {} line {line}: {d}", job.item.id, seam.id);
                    }
                }
            }
        }
    }

    #[test]
    fn the_strokes_go_around_the_full_outline() {
        for job in jobs() {
            for piece in job.pieces() {
                let outline = job.cut_outline(piece);
                let sum: f32 = job.cut_strokes(piece).iter().map(|s| path_length(s)).sum();
                let closed: Vec<Point> = outline.iter().chain(outline.first()).copied().collect();
                assert!((sum - path_length(&closed)).abs() < 0.5, "{} {}", job.item.id, piece.id);
                assert!(signed_area(outline) > 0.0);
            }
        }
    }

    #[test]
    fn a_place_goes_there_and_back() {
        let place = Place { at: [10.0, -5.0], turn_deg: 30.0, layer: 1, flipped: true };
        let p = Point { x: 3.0, y: 7.0 };
        assert!(place.from_base(place.to_base(p)).distance(p) < 1e-4);
        let square = &catalog().item("key_fob").unwrap().pieces[0].outline.0;
        assert!(polygon_contains(square, Point::default()));
    }
}
