//! The sheet of the player on the bench: from the stock of the shop to `craft::Hide`, and back.
//! The shop has the centre of a sheet at 0,0. In a `Hide`, the lower left corner is 0,0.

use craft::{Flaw, GoodPlace, Hide, ItemWork};
use leather_core::Point;
use leather_data::Job;
use leather_data::shape::bounds;
use shop::{PlaceError, Sheet, SizeMm, find_layout};

/// More space around each good place, so the player does not have to be exact.
const SPACE_MM: f32 = 4.0;
/// A pattern this near to its good place can move there, if its own place is not possible.
const NEAR_MM: f32 = 4.0;

/// `None` when the item needs more than one sheet, or has mirrored pieces. Then the bench shows
/// a simple sheet, and the shop selects the places.
pub fn hide(work: &ItemWork, sheets: &[&Sheet]) -> Option<Hide> {
    let job = work.job();
    let pieces = job.sheet().pieces;
    if pieces.iter().any(|piece| piece.mirrored) {
        return None;
    }
    let ids: Vec<String> = pieces.into_iter().map(|piece| piece.piece).collect();
    let boxes = ids.iter().map(|id| Some(bounds(job.cut_outline(job.piece(id)?))));
    let boxes: Vec<(Point, Point)> = boxes.collect::<Option<_>>()?;
    [SPACE_MM, 0.0].into_iter().find_map(|space| {
        let size = |(low, high): &(Point, Point)| [high.x - low.x + space, high.y - low.y + space];
        let sizes: Vec<SizeMm> = boxes.iter().map(size).collect();
        let layout = find_layout(sheets, &sizes)?;
        let [(id, outlines)] = &layout[..] else { return None };
        let sheet = sheets.iter().find(|sheet| sheet.id == *id)?;
        let mut left: Vec<usize> = (0..ids.len()).collect();
        let good = outlines.iter().map(|outline| {
            let (low, high) = bounds(outline);
            let same = |a: SizeMm, b: [f32; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
            let (w, h) = (high.x - low.x, high.y - low.y);
            let find = |size: [f32; 2]| left.iter().position(|i| same(sizes[*i], size));
            let (index, turned) =
                find([w, h]).map(|i| (i, false)).or_else(|| Some((find([h, w])?, true)))?;
            let piece = left.remove(index);
            // The centre of the piece is not always the centre of the shape to cut.
            let middle = boxes[piece].0.lerp(boxes[piece].1, 0.5);
            let (x, y) = if turned { (-middle.y, middle.x) } else { (middle.x, middle.y) };
            let centre = low.lerp(high, 0.5);
            let at = from_centre(sheet, Point { x: centre.x - x, y: centre.y - y });
            Some(GoodPlace { piece: ids[piece].clone(), at, turned })
        });
        let good = good.collect::<Option<_>>()?;
        let [width_mm, height_mm] = sheet.size_mm;
        let flaw = |f: &shop::Flaw| Flaw { at: from_centre(sheet, f.at), radius_mm: f.radius_mm };
        let used = |outline: &Vec<Point>| outline.iter().map(|p| from_centre(sheet, *p)).collect();
        Some(Hide {
            id: *id,
            width_mm,
            height_mm,
            good,
            flaws: sheet.flaws.iter().map(flaw).collect(),
            used: sheet.used.iter().map(used).collect(),
        })
    })
}

/// The outlines of the patterns, where the player put them on this sheet.
pub fn outlines(
    work: &ItemWork,
    hide: &Hide,
    sheet: &Sheet,
) -> Result<Vec<Vec<Point>>, PlaceError> {
    let job = work.job();
    let mut sheet = sheet.clone();
    let mut result = Vec::new();
    for good in &hide.good {
        let Some((_, at, turn_deg)) = work.patterns().find(|(id, ..)| *id == good.piece) else {
            continue;
        };
        let own = placed(&job, good, at, turn_deg, &sheet);
        let outline = sheet.check_place(&own).map(|()| own).or_else(|error| {
            let turn = if good.turned { 90.0 } else { 0.0 };
            let near = at.distance(good.at) <= NEAR_MM && (turn_deg - turn).abs() < 1.0;
            let moved = placed(&job, good, good.at, turn, &sheet);
            if near && sheet.check_place(&moved).is_ok() { Ok(moved) } else { Err(error) }
        })?;
        sheet.used.push(outline.clone());
        result.push(outline);
    }
    Ok(result)
}

fn placed(job: &Job, good: &GoodPlace, at: Point, turn_deg: f32, sheet: &Sheet) -> Vec<Point> {
    let (sin, cos) = turn_deg.to_radians().sin_cos();
    let outline = job.piece(&good.piece).map_or(&[][..], |piece| job.cut_outline(piece));
    let [width, height] = sheet.size_mm;
    let place = |p: &Point| Point {
        x: at.x + p.x * cos - p.y * sin - width / 2.0,
        y: at.y + p.x * sin + p.y * cos - height / 2.0,
    };
    outline.iter().map(place).collect()
}

fn from_centre(sheet: &Sheet, p: Point) -> Point {
    Point { x: p.x + sheet.size_mm[0] / 2.0, y: p.y + sheet.size_mm[1] / 2.0 }
}
