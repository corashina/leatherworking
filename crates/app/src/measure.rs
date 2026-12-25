//! Real sizes in the game: on the leather in the layout step, and on the result screen.

use bevy::prelude::*;
use craft::ItemWork;
use craft::Target;
use craft::ecs::Bench;
use game_ui::amount::{LeatherUsed, Measure, Measures};
use game_ui::{Settings, Units};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, BenchSet, to_world};
use shop::ecs::ShopCatalog;
use shop::{Catalog, Grade};

use crate::trade;

pub struct MeasurePlugin;

impl Plugin for MeasurePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (show_measures.after(BenchSet::Draw), show_leather_used.after(BenchSet::Record)),
        );
    }
}

/// The space between the sheet and the lines of its size, as a part of its longer side.
const SPACE: f32 = 0.04;
/// A smaller movement of the camera does not move the lines.
const STILL_PX: f32 = 0.5;

/// The lines on the bench, in mm.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    from: Point,
    to: Point,
    text: String,
    line: bool,
}

/// The width and the height of the sheet of the player, and the size of each pattern on it.
/// Without such a sheet, the bench shows an area that no shop sells, so it has no size.
fn lines(work: &ItemWork, units: Units) -> Vec<Line> {
    if work.step().is_none() || !matches!(work.target(), Target::Layout { .. }) {
        return Vec::new();
    }
    let (sheet, job) = (work.sheet(), work.job());
    // The centre of the sheet is the centre of the bench.
    let (w, h) = (sheet.width_mm / 2.0, sheet.height_mm / 2.0);
    let at = |x, y| Point { x, y };
    let side = |from, to, mm| Line { from, to, text: units.length(mm), line: true };
    let space = sheet.width_mm.max(sheet.height_mm) * SPACE;
    // The paper with the task covers the space above the sheet.
    let mut lines = Vec::new();
    if work.hide().is_some() {
        lines.push(side(at(-w, -h - space), at(w, -h - space), sheet.width_mm));
        lines.push(side(at(-w - space, -h), at(-w - space, h), sheet.height_mm));
    }
    let amount = job.amount();
    for (piece, centre, turn_deg) in work.patterns() {
        let Some(cut) = amount.cuttings.iter().find(|cut| cut.piece == piece) else { continue };
        let Some(outline) = job.piece(piece).map(|piece| job.cut_outline(piece)) else { continue };
        let (low, high) = leather_data::shape::bounds(outline);
        let middle = low.lerp(high, 0.5);
        let (sin, cos) = turn_deg.to_radians().sin_cos();
        let place = |x: f32| {
            at(centre.x + x * cos - middle.y * sin - w, centre.y + x * sin + middle.y * cos - h)
        };
        let (from, to) = (place(low.x), place(high.x));
        lines.push(Line { from, to, text: units.size(cut.size_mm), line: false });
    }
    lines
}

fn show_measures(
    bench: Option<Res<Bench>>,
    settings: Res<Settings>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
    mut shown: ResMut<Measures>,
    mut known: Local<Vec<Line>>,
) {
    match &bench {
        None => known.clear(),
        Some(bench) if bench.is_changed() || settings.is_changed() => {
            *known = lines(&bench.0, settings.units);
        }
        Some(_) => {}
    }
    let (camera, transform) = *camera;
    let on_screen = |p: Point| {
        let transform = GlobalTransform::from(*transform);
        camera.world_to_viewport(&transform, to_world(p, 0.0)).ok()
    };
    let measure = |one: &Line| {
        let (from, to) = (on_screen(one.from)?, on_screen(one.to)?);
        Some(Measure { from, to, text: one.text.clone(), line: one.line })
    };
    let new: Vec<Measure> = known.iter().filter_map(measure).collect();
    let is_still = new.len() == shown.0.len()
        && new.iter().zip(&shown.0).all(|(a, b)| {
            (&a.text, a.line) == (&b.text, b.line)
                && a.from.distance(b.from) < STILL_PX
                && a.to.distance(b.to) < STILL_PX
        });
    if !is_still {
        shown.0 = new;
    }
}

/// What the player needs for this item at home.
fn show_leather_used(
    bench: Option<Res<Bench>>,
    settings: Res<Settings>,
    catalog: Res<ShopCatalog>,
    mut view: ResMut<LeatherUsed>,
) {
    let Some(bench) = bench else { return };
    if !(bench.is_changed() || settings.is_changed()) || bench.0.step().is_some() {
        return;
    }
    let is_exercise = crate::exercises::is_exercise(&bench.0);
    let line = (!is_exercise).then(|| at_home(&bench.0, &catalog.0, settings.units));
    view.set_if_neq(LeatherUsed(line));
}

fn at_home(work: &ItemWork, catalog: &Catalog, units: Units) -> String {
    let (job, amount) = (work.job(), work.job().amount());
    let need = format!(
        "At home you need {} of {}, {} thick.",
        units.area(amount.needed_mm2()),
        job.leather.name.to_lowercase(),
        crate::plan::thickness(&amount, units)
    );
    let sheets = trade::cheapest(catalog, work.item(), work.leather(), Grade::Standard);
    let buy = sheets.and_then(|sheets| {
        let size = units.size(*catalog.prices().sheets.get(sheets.size)?);
        Some(match sheets.count {
            1 => format!(" Buy a sheet of {size}."),
            count => format!(" Buy {count} sheets of {size}."),
        })
    });
    need + &buy.unwrap_or_default()
}
