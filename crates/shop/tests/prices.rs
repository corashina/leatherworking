mod common;

use common::*;
use leather_core::{
    BenchEvent, HOLE_ERROR_FOR_0_MM, PieceRecord, PieceSpec, Point, Step, hole_score,
};
use shop::*;

#[test]
fn the_built_in_prices_cover_the_design() {
    let p = Prices::built_in();
    assert_eq!((p.items.len(), p.leathers.len(), p.tools.len()), (39, 24, 65));
    assert_eq!(p.start_coins, 50);
    assert_eq!(p.part_weights.total(), 100);
}

#[test]
fn quality_factor_follows_the_design() {
    let curve = Prices::built_in().quality_factor;
    for (quality, factor) in [(0, 0.3), (35, 0.65), (70, 1.0), (85, 1.25), (100, 1.5)] {
        assert!((factor_at(&curve, quality) - factor).abs() < 1e-5, "{quality}");
    }
}

#[test]
fn quality_is_the_weighted_average() {
    let w = Prices::built_in().part_weights;
    assert_eq!(w.quality(&parts(83)), 83);
    let one_bad = PartScores { stitches: Some(0), ..parts(100) };
    assert_eq!(w.quality(&one_bad), 70);
}

#[test]
fn a_part_that_is_not_used_gives_its_weight_to_the_others() {
    let w = Prices::built_in().part_weights;
    // Cuts 20 and edges 20 stay, so each one is half.
    let scores = PartScores { cuts: Some(100), edges: Some(50), ..Default::default() };
    assert_eq!(w.quality(&scores), 75);
    assert_eq!(w.quality(&PartScores::default()), 0);
}

#[test]
fn price_is_base_x_leather_x_grade_x_quality() {
    let c = catalog();
    let price = |leather, grade, quality| c.sale_price("card_holder", leather, grade, quality);
    assert_eq!(price("veg_tan", Grade::Standard, 70), Some(40));
    assert_eq!(price("veg_tan", Grade::Standard, 100), Some(60));
    assert_eq!(price("veg_tan", Grade::Standard, 0), Some(12));
    assert_eq!(price("carpincho", Grade::Standard, 70), Some(54));
    assert_eq!(price("veg_tan", Grade::Prime, 70), Some(48));
    assert_eq!(c.sale_price("chair", "veg_tan", Grade::Standard, 70), None);
}

#[test]
fn a_better_grade_costs_more_and_scrap_is_not_sold() {
    let c = catalog();
    let costs = Grade::SOLD.map(|g| c.sheet_cost("veg_tan", "panel", g).unwrap());
    assert!(costs.is_sorted_by(|a, b| a < b), "{costs:?}");
    assert_eq!(c.sheet_cost("veg_tan", "panel", Grade::Scrap), None);
    assert_eq!(c.sheet_cost("shell_cordovan", "side", Grade::Prime), None);
}

/// The lowest cost of the full sheets for one item.
fn leather_cost(c: &Catalog, item: &str, leather: &str) -> Option<u32> {
    let sizes = c.prices().leathers[leather].sheets.iter();
    let cost = |size: &String| {
        let count = c.sheets_needed(item, leather, size)? as u32;
        Some(count * c.sheet_cost(leather, size, Grade::Standard)?)
    };
    sizes.filter_map(cost).min()
}

#[test]
fn a_careful_item_pays_for_its_leather() {
    let c = catalog();
    for (id, item) in &c.facts().items {
        for leather in item.leathers.keys() {
            let cost = leather_cost(&c, id, leather).unwrap();
            let price = c.sale_price(id, leather, Grade::Standard, 60).unwrap();
            assert!(price > cost, "{id} in {leather}: costs {cost}, sells for {price}");
        }
    }
}

#[test]
fn data_errors_are_found() {
    let mut facts = facts();
    // No small item fits on the scrap when each of them needs a long piece.
    for item in facts.items.values_mut().filter(|item| item.tier == 1) {
        if let Some(needs) = item.leathers.get_mut("veg_tan") {
            needs.pieces_mm = vec![[290.0, 60.0]];
        }
    }
    let errors = Catalog::new(Prices::built_in(), facts).unwrap_err();
    assert_eq!(errors, ["no tier 1 item fits on the free scrap"]);

    let mut prices = Prices::built_in();
    prices.items.remove("belt");
    prices.tools.remove("mallet");
    prices.tool_levels.get_mut(&ToolLevel::Master).unwrap().help_points = 40.0;
    let errors = Catalog::new(prices, common::facts()).unwrap_err();
    assert_eq!(errors.len(), 3, "{errors:?}");
}

/// Punches all holes with the same error to the side.
fn holes_with_error(error: f32, points: f32) -> u8 {
    let mut r = PieceRecord::new(PieceSpec::sample());
    let line = r.spec.cut_line.clone();
    for p in [line[0], line[line.len() - 1]] {
        r.apply(BenchEvent::CutTo(p)).unwrap();
    }
    r.apply(BenchEvent::CutDone).unwrap();
    assert_eq!(r.step, Step::Punch);
    let error = error * help_factor(error, HOLE_ERROR_FOR_0_MM, points);
    while let Some(p) = r.next_hole() {
        let at = Point { x: p.x, y: p.y + error };
        r.apply(BenchEvent::Punch { at, angle_rad: 0.0, force: 1.0 }).unwrap();
    }
    hole_score(&r)
}

#[test]
fn a_tool_helps_but_gives_15_points_or_less() {
    for tenth in 0..=30 {
        let error = tenth as f32 / 10.0;
        let [basic, good, master] = [0.0, 7.0, 15.0].map(|p| holes_with_error(error, p));
        assert!(basic <= good && good <= master, "{error} mm");
        assert!(master - basic <= 15, "{error} mm: {basic} to {master}");
    }
    assert_eq!(holes_with_error(1.0, 0.0), 50);
    assert_eq!(holes_with_error(1.0, 15.0), 65);
    // More points than the limit do not help more.
    assert_eq!(help_factor(1.0, 2.0, 90.0), help_factor(1.0, 2.0, 15.0));
    assert_eq!(help_factor(0.0, 2.0, 15.0), 0.0);
}
