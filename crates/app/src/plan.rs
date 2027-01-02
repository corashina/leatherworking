//! The page where the player plans the leather: the cutting list, the sheets of the shop, and the
//! selected sheet with all pieces to scale. It works also without the shop, but then there is
//! nothing to buy.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_ui::amount::{PieceView, PlanView, SheetCheck, SheetPick, SheetView};
use game_ui::view::{Choice, Stages};
use game_ui::{Place, Screens, Settings, Units};
use leather_core::Point;
use leather_data::shape::bounds;
use leather_data::{Amount, Job, catalog as data};
use leather_render::LeatherLook;
use shop::ecs::ShopCatalog;
use shop::{Catalog, Grade, Shop, ShopError, SizeMm, fits, pack};

use crate::orders::own_job;
use crate::shop_views::Known;
use crate::trade::{self, OnBench, read_leather_id};
use crate::views::show_catalog;

pub struct PlanPlugin;

impl Plugin for PlanPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (show_plan.run_if(|screens: Res<Screens>| screens.place() == Place::Plan), show_amount)
                .after(crate::shop_views::ShopViewsSet)
                .after(show_catalog),
        );
    }
}

/// The amount for the screen that selects the leather.
fn show_amount(
    choice: Res<Choice>,
    settings: Res<Settings>,
    mut view: ResMut<game_ui::view::Catalog>,
) {
    if !(choice.is_changed() || settings.is_changed() || view.is_changed()) {
        return;
    }
    let selected = choice.item.as_deref().zip(choice.leather.as_deref());
    let new = selected.and_then(|(item, id)| line(item, read_leather_id(id).0, settings.units));
    if view.amount != new {
        view.amount = new;
    }
}

/// All that the page depends on.
#[derive(bevy::ecs::system::SystemParam)]
struct Now<'w> {
    choice: Res<'w, Choice>,
    pick: Res<'w, SheetPick>,
    known: Res<'w, Known>,
    on_bench: Res<'w, OnBench>,
    stages: Res<'w, Stages>,
    settings: Res<'w, Settings>,
    screens: Res<'w, Screens>,
}

impl Now<'_> {
    fn is_changed(&self) -> bool {
        self.choice.is_changed()
            || self.pick.is_changed()
            || self.known.is_changed()
            || self.on_bench.is_changed()
            || self.stages.is_changed()
            || self.settings.is_changed()
            || self.screens.is_changed()
    }
}

fn show_plan(
    now: Now,
    catalog: Res<ShopCatalog>,
    mut images: ResMut<Assets<Image>>,
    mut view: ResMut<PlanView>,
) {
    if !now.is_changed() {
        return;
    }
    let units = now.settings.units;
    let (item, leather) = (now.choice.item.as_deref(), now.choice.leather.as_deref());
    let job = item.zip(leather).and_then(|(item, id)| {
        let leather = read_leather_id(id).0;
        data().job(item, leather).ok()
    });
    let Some(job) = job else {
        view.set_if_neq(PlanView::default());
        return;
    };
    let mut new = list(&job, units);
    let shop = now.known.0.as_ref().filter(|_| now.stages.shop);
    match shop {
        Some(shop) => {
            add_shop(&mut new, &job, shop, &catalog.0, &now, &mut images);
        }
        // Nothing is for sale, so the page shows the cheapest sheets of the shop.
        None => {
            new.ready = true;
            let (item, leather) = (&job.item.id, &job.leather.id);
            let best = trade::cheapest(&catalog.0, item, leather, Grade::Standard);
            if let Some(best) = best {
                let size = catalog.0.prices().sheets[best.size];
                let title = match best.count {
                    1 => format!("You need a sheet of {}", units.size(size)),
                    count => format!("You need {count} sheets of {}", units.size(size)),
                };
                new.check = Some(own_sheet(&job, units, size, &[], None, title, &mut images));
            }
        }
    }
    view.set_if_neq(new);
}

/// The cutting list and the calculation.
fn list(job: &Job, units: Units) -> PlanView {
    let amount = job.amount();
    let piece = |cut: &leather_data::Cutting| PieceView {
        name: if cut.count > 1 {
            format!("{} x {}", cut.count, cut.name)
        } else {
            cut.name.clone()
        },
        size: units.size(cut.size_mm),
        area: units.area(cut.area_mm2 * cut.count as f32),
    };
    let (pieces, needed) = (amount.pieces_mm2(), amount.needed_mm2());
    let sum = [
        ("All pieces".to_string(), pieces),
        (format!("Waste, about {:.0}%", leather_data::WASTE * 100.0), needed - pieces),
        ("Leather to buy".to_string(), needed),
    ];
    PlanView {
        item: job.item.name.clone(),
        leather: job.leather.name.clone(),
        pieces: amount.cuttings.iter().map(piece).collect(),
        sum: sum.into_iter().map(|(name, mm2)| (name, units.area(mm2))).collect(),
        notes: notes(&amount, units),
        ..default()
    }
}

fn notes(amount: &Amount, units: Units) -> Vec<String> {
    let long = amount.cuttings.iter().flat_map(|cut| cut.size_mm).fold(0.0, f32::max);
    let mut notes = vec![
        format!("The longest piece is {}.", units.length(long)),
        format!("Thickness: {}.", thickness(amount, units)),
        units.area_help().into(),
    ];
    if !amount.extras.is_empty() {
        let mut names: Vec<_> = amount
            .extras
            .iter()
            .map(|extra| {
                let of = extra.leather.as_ref().and_then(|id| data().leather(id));
                let of = of.map_or("fabric".into(), |leather| leather.name.to_lowercase());
                format!("{} ({of}, {})", extra.name.to_lowercase(), units.area(extra.area_mm2))
            })
            .collect();
        names.dedup();
        notes.push(format!("Also in this item, free in the game: {}.", names.join(", ")));
    }
    notes.push("A full skin has no straight edges. Then buy 15 to 25% more.".into());
    notes
}

/// The thickness of the pieces, for example `1.2 mm to 2 mm`.
pub fn thickness(amount: &Amount, units: Units) -> String {
    let (low, high) = amount.thickness_mm();
    let [low, high] = [low, high].map(|mm| units.thickness(mm));
    if low == high { low } else { format!("{low} to {high}") }
}

fn size_name(size: &str) -> &'static str {
    match size {
        "small_panel" => "Small panel",
        "panel" => "Panel",
        "medium_panel" => "Square panel",
        "long_panel" => "Long panel",
        "large_panel" => "Large panel",
        "strap" => "Strap",
        "shell" => "Shell",
        "skin" => "Skin",
        "large_skin" => "Large skin",
        "half_side" => "Half of a side",
        "side" => "Side, half of a cow",
        _ => "Sheet",
    }
}

fn add_shop(
    view: &mut PlanView,
    job: &Job,
    shop: &Shop,
    catalog: &Catalog,
    now: &Now,
    images: &mut Assets<Image>,
) {
    view.coins = shop.coins();
    let (item, leather) = (job.item.id.as_str(), job.leather.id.as_str());
    let wanted = now.choice.leather.as_deref().and_then(|id| read_leather_id(id).1);
    let is_on_bench =
        own_job(shop).is_some_and(|job| (&*job.item, &*job.leather) == (item, leather));
    if is_on_bench || trade::usable_grade(shop, catalog, item, leather, wanted).is_some() {
        view.tools = trade::to_buy(shop, catalog, item, leather).filter(|_| !is_on_bench);
        view.ready = view.tools.is_none();
        let units = now.settings.units;
        let own = own_place(shop, catalog, item, leather, wanted);
        view.check = own.map(|(size, used, places)| {
            let title = "You have the leather".into();
            own_sheet(job, units, size, &used, places, title, images)
        });
        return;
    }
    let facts = catalog.facts();
    let leather_level = facts.leathers.get(leather).map(|tier| catalog.level_of_tier(*tier));
    let levels = [leather_level, catalog.item_level(item)];
    if let Some(level) = levels.into_iter().flatten().max().filter(|level| *level > shop.level()) {
        view.locked = Some(ShopError::LevelClosed { level }.to_string());
        return;
    }
    let units = now.settings.units;
    let grade = trade::grade_to_buy(shop, catalog, item, leather, wanted);
    let prices = catalog.prices();
    let mut sizes: Vec<(&String, SizeMm)> = prices
        .leathers
        .get(leather)
        .into_iter()
        .flat_map(|prices| &prices.sheets)
        .filter_map(|id| Some((id, *prices.sheets.get(id)?)))
        .collect();
    sizes.sort_by(|(_, a), (_, b)| (a[0] * a[1]).total_cmp(&(b[0] * b[1])));
    let sheet = |(id, size): &(&String, SizeMm)| {
        Some(SheetView {
            id: id.to_string(),
            name: size_name(id).into(),
            size: units.size(*size),
            area: units.area(size[0] * size[1]),
            price: catalog.sheet_cost(leather, id, grade)?,
        })
    };
    view.sheets = sizes.iter().filter_map(sheet).collect();
    let picked = now.pick.sheet.as_ref().and_then(|id| sizes.iter().find(|(size, _)| *size == id));
    let Some((id, size)) = picked else { return };

    let sheets = trade::sheets_of(catalog, item, leather, id, grade);
    let cheapest = trade::cheapest(catalog, item, leather, grade);
    let best = sheets.is_some() && cheapest.map(|c| c.price) == sheets.as_ref().map(|s| s.price);
    let amount = job.amount();
    let (title, text) = match &sheets {
        None => {
            let too_large = amount.cuttings.iter().find(|cut| !fits(cut.size_mm, *size));
            let line = too_large.map_or_else(String::new, |cut| {
                let name = cut.name.to_lowercase();
                format!("The {name} is {}. It does not fit on this sheet.", units.size(cut.size_mm))
            });
            ("Too small".to_string(), line)
        }
        Some(sheets) => {
            let area = size[0] * size[1] * sheets.count as f32;
            let part = (amount.pieces_mm2() / area * 100.0).round();
            let many = sheets.count > 1;
            let title = match (many, best) {
                (true, _) => format!("You need {} sheets", sheets.count),
                (false, true) => "Good choice".into(),
                (false, false) => "All pieces fit".into(),
            };
            let of = if many { "the sheets" } else { "the sheet" };
            let price = if best {
                "No other size costs less."
            } else {
                "A different size costs less, but the rest stays for the next items."
            };
            let first = if best && now.pick.tries == 1 { " Right at the first try!" } else { "" };
            (title, format!("The pieces use {part}% of {of}. {price}{first}"))
        }
    };
    let (picture, numbers) = to_scale(job, &amount, *size, &[], None, units);
    view.check = Some(SheetCheck {
        id: id.to_string(),
        fits: sheets.is_some(),
        best,
        title,
        text,
        picture_size: picture.size().as_vec2(),
        picture: images.add(picture),
        numbers,
        to_buy: sheets.and_then(|s| trade::to_buy_with(shop, catalog, item, leather, &s)),
    });
}

/// The places of the pieces on one sheet.
type Places = Vec<Vec<Point>>;

/// The sheet of the player for this item: its size, its used parts and the places of the pieces.
/// `None` when the item needs more sheets, or when its pieces are already cut.
fn own_place(
    shop: &Shop,
    catalog: &Catalog,
    item: &str,
    leather: &str,
    wanted: Option<Grade>,
) -> Option<(SizeMm, Vec<Vec<Point>>, Option<Places>)> {
    let grade = trade::usable_grade(shop, catalog, item, leather, wanted)?;
    let pieces = trade::pieces(catalog, item, leather);
    let Some(mut layout) = trade::find_in_stock(shop, pieces, leather, grade) else {
        // The player gets new scrap for free.
        return (grade == Grade::Scrap).then(|| (catalog.prices().scrap_mm, Vec::new(), None));
    };
    let (id, places) = layout.pop().filter(|_| layout.is_empty())?;
    let sheet = trade::stock(shop, leather).find(|sheet| sheet.id == id)?;
    Some((sheet.size_mm, sheet.used.clone(), Some(places)))
}

/// The answer without a choice: this sheet holds all pieces, or some new sheets of this size do.
fn own_sheet(
    job: &Job,
    units: Units,
    size: SizeMm,
    used: &[Vec<Point>],
    places: Option<Places>,
    title: String,
    images: &mut Assets<Image>,
) -> SheetCheck {
    let amount = job.amount();
    let places_known = places.is_some();
    let places = places.map(|places| vec![places]);
    let (picture, numbers) = to_scale(job, &amount, size, used, places, units);
    let pieces: Vec<SizeMm> = amount
        .cuttings
        .iter()
        .flat_map(|cut| std::iter::repeat_n(cut.size_mm, cut.count))
        .collect();
    let count = if places_known { 1 } else { pack(&pieces, size).map_or(1, |sheets| sheets.len()) };
    let area = size[0] * size[1] * count as f32;
    let part = (amount.pieces_mm2() / area * 100.0).round();
    let text = match count {
        1 => format!("The sheet is {}. The pieces use {part}% of it.", units.size(size)),
        _ => format!("The pieces use {part}% of the sheets."),
    };
    SheetCheck {
        fits: true,
        title,
        text,
        picture_size: picture.size().as_vec2(),
        picture: images.add(picture),
        numbers,
        ..default()
    }
}

/// One line for the choice of a leather, for example `4.2 dm² in 4 pieces, 1.2 mm thick`.
fn line(item: &str, leather: &str, units: Units) -> Option<String> {
    let amount = data().job(item, leather).ok()?.amount();
    let count = amount.count();
    let pieces = if count == 1 { "1 piece".into() } else { format!("{count} pieces") };
    let area = units.area(amount.needed_mm2());
    Some(format!("{area} for {pieces}, {} thick", thickness(&amount, units)))
}

// ------------------------------------------------------------------- the picture

/// The largest picture in pixels. The screen shows it at half of this size.
const LARGEST: Vec2 = Vec2::new(1040.0, 544.0);
/// A smaller piece has no space for its number.
const NUMBER_SPACE: f32 = 24.0;
/// A grid with smaller squares is only grey.
const SMALLEST_SQUARE: f32 = 9.0;
/// The space between two sheets, as a part of the longer side of a sheet.
const SHEET_SPACE: f32 = 0.03;

const PAPER: Vec3 = Vec3::new(244.0, 235.0, 214.0);
const EDGE: Vec3 = Vec3::new(92.0, 66.0, 44.0);
const TOO_LARGE: Vec3 = Vec3::new(214.0, 92.0, 74.0);

/// A shape on the picture. The left upper corner of the first sheet is 0,0.
struct Drawn {
    number: usize,
    outline: Vec<Point>,
    fits: bool,
}

/// Draws the sheets with the paper patterns on them. If a piece is too large, only that piece shows.
/// It also gives the numbers of the pieces with their places, from 0 to 1.
/// `used`: the holes in the first sheet. `places`: the pieces for each sheet, if they are known.
fn to_scale(
    job: &Job,
    amount: &Amount,
    sheet: SizeMm,
    used: &[Vec<Point>],
    places: Option<Vec<Places>>,
    units: Units,
) -> (Image, Vec<(usize, Vec2)>) {
    let outline = |piece: &str| job.piece(piece).map_or(&[][..], |piece| job.cut_outline(piece));
    let mut left: Vec<(usize, &str, SizeMm)> = Vec::new();
    for (i, cut) in amount.cuttings.iter().enumerate() {
        left.extend(std::iter::repeat_n((i + 1, cut.piece.as_str(), cut.size_mm), cut.count));
    }
    let too_large = left.iter().find(|(.., size)| !fits(*size, sheet)).copied();
    let sizes: Vec<SizeMm> = left.iter().map(|(.., size)| *size).collect();
    // The longer side of the sheet and of the piece have the same direction.
    let space = sheet[0].max(sheet[1]) * SHEET_SPACE;
    let mut sheets = 1;
    let shapes: Vec<Drawn> = match (too_large, places.or_else(|| pack(&sizes, sheet))) {
        (None, Some(packed)) => {
            sheets = packed.len();
            let places = packed.iter().enumerate().flat_map(|(i, boxes)| {
                let move_x = sheet[0] / 2.0 + i as f32 * (sheet[0] + space);
                boxes.iter().map(move |one| (move_x, bounds(one)))
            });
            let mut shapes = Vec::new();
            for (move_x, (low, high)) in places {
                let size = [high.x - low.x, high.y - low.y];
                let same =
                    |other: SizeMm| other.iter().zip(size).all(|(a, b)| (a - b).abs() < 0.01);
                let find = |turn: bool| {
                    left.iter()
                        .position(|(.., [w, h])| same(if turn { [*h, *w] } else { [*w, *h] }))
                };
                let Some((index, turned)) =
                    find(false).map(|i| (i, false)).or_else(|| Some((find(true)?, true)))
                else {
                    continue;
                };
                let (number, piece, _) = left.remove(index);
                let corner = Point { x: low.x + move_x, y: low.y + sheet[1] / 2.0 };
                shapes.push(Drawn {
                    number,
                    outline: put(outline(piece), corner, turned),
                    fits: true,
                });
            }
            shapes
        }
        (Some((number, piece, size)), _) => {
            let turned = (size[0] >= size[1]) != (sheet[0] >= sheet[1]);
            let corner = Point { x: 0.0, y: 0.0 };
            vec![Drawn { number, outline: put(outline(piece), corner, turned), fits: false }]
        }
        (None, None) => Vec::new(),
    };

    let end = |i: usize| {
        let points = shapes.iter().flat_map(|shape| &shape.outline);
        points.map(|p| [p.x, p.y][i]).fold(0.0, f32::max)
    };
    let all_sheets = sheet[0] * sheets as f32 + space * (sheets - 1) as f32;
    let full = Vec2::new(all_sheets.max(end(0)), sheet[1].max(end(1)));
    let scale = (LARGEST / full).min_element();
    let size = (full * scale).round().max(Vec2::ONE);
    let (wide, high) = (size.x as usize, size.y as usize);

    // 0 is not leather, 1 is leather, 2 and more are the pieces.
    let mut area = vec![0usize; wide * high];
    let sheet_px = [sheet[0] * scale, sheet[1] * scale];
    let sheet_at = |x: f32| x % (sheet_px[0] + space * scale);
    for (y, row) in area.chunks_mut(wide).enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let on = sheet_at(x as f32) < sheet_px[0] && (y as f32) < sheet_px[1];
            *cell = usize::from(on && x as f32 / (sheet_px[0] + space * scale) < sheets as f32);
        }
    }
    for hole in used {
        let hole: Vec<Point> = hole
            .iter()
            .map(|p| Point { x: p.x + sheet[0] / 2.0, y: p.y + sheet[1] / 2.0 })
            .collect();
        fill(&hole, scale, wide, &mut area, 0);
    }
    for (i, shape) in shapes.iter().enumerate() {
        fill(&shape.outline, scale, wide, &mut area, i + 2);
    }

    let leather = LeatherLook::for_leather(job.leather).color.to_srgba();
    let leather = Vec3::new(leather.red, leather.green, leather.blue) * 255.0;
    let light = if leather.element_sum() < 330.0 { Vec3::splat(255.0) } else { Vec3::ZERO };
    let [small, large] = units.grid_mm().map(|mm| mm * scale);
    let on_line = |at: f32, square: f32, line: f32| at % square < line && at >= line;
    let mut data = Vec::with_capacity(wide * high * 4);
    for y in 0..high {
        for x in 0..wide {
            let one = area[y * wide + x];
            // The page is behind the parts without leather.
            if one == 0 {
                data.extend([0; 4]);
                continue;
            }
            let near = |dx: usize, dy: usize| {
                let (left, up) = (x.saturating_sub(dx), y.saturating_sub(dy));
                let (right, down) = ((x + dx).min(wide - 1), (y + dy).min(high - 1));
                area[up * wide + left] != one || area[down * wide + right] != one
            };
            let is_edge = near(2, 0) || near(0, 2);
            let at = [sheet_at(x as f32), y as f32];
            let is_line = |square, line| at.iter().any(|at| on_line(*at, square, line));
            let grid = if is_line(large, 3.0) {
                0.42
            } else if small >= SMALLEST_SQUARE && is_line(small, 1.0) {
                0.2
            } else {
                0.0
            };
            let color = match one {
                1 => leather.lerp(light, grid),
                _ if is_edge => EDGE,
                n if shapes[n - 2].fits => PAPER.lerp(EDGE, grid * 0.7),
                _ => TOO_LARGE.lerp(EDGE, grid * 0.7),
            };
            data.extend([color.x as u8, color.y as u8, color.z as u8, 255]);
        }
    }
    let numbers = shapes.iter().filter_map(|shape| {
        let (low, high) = bounds(&shape.outline);
        let is_large = (high.x - low.x).min(high.y - low.y) * scale >= NUMBER_SPACE;
        let middle = low.lerp(high, 0.5);
        is_large.then(|| (shape.number, Vec2::new(middle.x, middle.y) * scale / size))
    });
    let extent = Extent3d { width: wide as u32, height: high as u32, depth_or_array_layers: 1 };
    let (flat, format) = (TextureDimension::D2, TextureFormat::Rgba8UnormSrgb);
    let image = Image::new(extent, flat, data, format, RenderAssetUsages::RENDER_WORLD);
    (image, numbers.collect())
}

/// Moves the outline, so that the corner of its box is at `corner`.
fn put(outline: &[Point], corner: Point, turned: bool) -> Vec<Point> {
    let turn = |p: &Point| if turned { Point { x: p.y, y: p.x } } else { *p };
    let outline: Vec<Point> = outline.iter().map(turn).collect();
    let low = bounds(&outline).0;
    outline.iter().map(|p| Point { x: p.x - low.x + corner.x, y: p.y - low.y + corner.y }).collect()
}

/// Writes `value` in all cells inside the outline, one row after the other.
fn fill(outline: &[Point], scale: f32, wide: usize, area: &mut [usize], value: usize) {
    for (y, row) in area.chunks_mut(wide).enumerate() {
        let at = (y as f32 + 0.5) / scale;
        let mut cuts: Vec<f32> = (0..outline.len())
            .filter_map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                ((a.y > at) != (b.y > at)).then(|| a.x + (at - a.y) / (b.y - a.y) * (b.x - a.x))
            })
            .collect();
        cuts.sort_by(f32::total_cmp);
        for pair in cuts.as_chunks::<2>().0 {
            let cell = |x: f32| ((x * scale).round().max(0.0) as usize).min(wide);
            row[cell(pair[0])..cell(pair[1])].fill(value);
        }
    }
}
