#![allow(dead_code)]

use leather_core::Point;
use shop::*;

pub fn facts() -> Facts {
    Facts::from_data(leather_data::catalog())
}

pub fn catalog() -> Catalog {
    Catalog::new(Prices::built_in(), facts()).unwrap()
}

/// All parts have the same score.
pub fn parts(score: u8) -> PartScores {
    let s = Some(score);
    PartScores { stitches: s, cuts: s, edges: s, holes: s, assembly: s, surface: s }
}

pub fn square(x: f32, y: f32, side: f32) -> Vec<Point> {
    [(x, y), (x + side, y), (x + side, y + side), (x, y + side)].map(|(x, y)| Point { x, y }).into()
}

pub fn start(item: &str, leather: &str) -> ShopAction {
    ShopAction::Start { item: item.into(), leather: leather.into() }
}

pub fn use_leather(sheet: u32, outline: Vec<Point>) -> ShopAction {
    ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines: vec![outline] }
}

pub fn finish(score: u8) -> ShopAction {
    ShopAction::Finish { mode: Mode::Shop, parts: parts(score), details: Details::default() }
}

/// Makes a key fob from free scrap. Gives its id.
pub fn make_key_fob(shop: &mut Shop, catalog: &Catalog, score: u8) -> u32 {
    shop.act(catalog, start("key_fob", "veg_tan")).unwrap();
    shop.act(catalog, ShopAction::NewFreeSheet { mode: Mode::Shop }).unwrap();
    let sheet = shop.scrap().id;
    let outlines = pack(pieces_mm(catalog, "key_fob", "veg_tan"), shop.scrap().size_mm).unwrap();
    for outlines in outlines {
        shop.act(catalog, ShopAction::UseLeather { mode: Mode::Shop, sheet, outlines }).unwrap();
    }
    match shop.act(catalog, finish(score)).unwrap() {
        ShopEvent::Finished { made, .. } => made,
        other => panic!("{other:?}"),
    }
}

pub fn pieces_mm<'a>(catalog: &'a Catalog, item: &str, leather: &str) -> &'a [SizeMm] {
    &catalog.facts().items[item].leathers[leather].pieces_mm
}
