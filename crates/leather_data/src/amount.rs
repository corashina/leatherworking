//! How much leather an item needs in real life: its pieces, the waste and the smallest sheet.

use leather_core::Point;

use crate::shape::bounds;
use crate::{Job, Layer, Material, Piece};

/// The usual part of the bought leather that becomes waste. A maker plans for 10 to 15 percent.
/// Source: <https://www.weaverleathersupply.com/pages/no-more-guesswork-a-maker-s-guide-to-pricing-leather-goods>
pub const WASTE: f32 = 0.15;

/// One shape of the selected leather to cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Cutting {
    pub piece: String,
    pub name: String,
    /// 2 for a piece with a mirrored copy.
    pub count: usize,
    /// The width and the height of the shape, with the leather for a folded edge.
    pub size_mm: [f32; 2],
    /// The area of one shape.
    pub area_mm2: f32,
    pub thickness_mm: f32,
}

/// A piece of a different leather, or of fabric. The game gives it for free.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub name: String,
    /// The id of the leather. `None`: fabric.
    pub leather: Option<String>,
    /// The area of all its copies.
    pub area_mm2: f32,
    pub thickness_mm: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Amount {
    /// The largest piece is first.
    pub cuttings: Vec<Cutting>,
    pub extras: Vec<Extra>,
    /// The smallest rectangle that we found for all pieces of the selected leather.
    pub sheet_mm: [f32; 2],
}

impl Amount {
    /// The leather in the pieces, without waste.
    pub fn pieces_mm2(&self) -> f32 {
        self.cuttings.iter().map(|cut| cut.area_mm2 * cut.count as f32).sum()
    }

    /// The leather to buy: the pieces are the part that is not waste.
    pub fn needed_mm2(&self) -> f32 {
        self.pieces_mm2() / (1.0 - WASTE)
    }

    /// The number of shapes to cut.
    pub fn count(&self) -> usize {
        self.cuttings.iter().map(|cut| cut.count).sum()
    }

    /// The thickness of the thinnest and of the thickest piece.
    pub fn thickness_mm(&self) -> (f32, f32) {
        let all = self.cuttings.iter().map(|cut| cut.thickness_mm);
        all.fold((f32::INFINITY, 0.0), |(low, high), mm| (low.min(mm), high.max(mm)))
    }
}

impl Job<'_> {
    pub fn amount(&self) -> Amount {
        let size = |piece| {
            let (low, high) = bounds(self.cut_outline(piece));
            [high.x - low.x, high.y - low.y]
        };
        let copies = |piece: &Piece| if piece.mirrored_copy { 2 } else { 1 };
        let mut cuttings = Vec::new();
        let mut extras = Vec::new();
        for piece in self.pieces() {
            let area_mm2 = area(self.cut_outline(piece));
            let thickness_mm = self.thickness_mm(piece);
            let leather = match &piece.material {
                Material::Main(Layer::Outer | Layer::Inner) => {
                    cuttings.push(Cutting {
                        piece: piece.id.clone(),
                        name: piece.name.clone(),
                        count: copies(piece),
                        size_mm: size(piece),
                        area_mm2,
                        thickness_mm,
                    });
                    continue;
                }
                Material::Leather { id, .. } => Some(id.clone()),
                Material::Fabric { .. } => None,
            };
            let area_mm2 = area_mm2 * copies(piece) as f32;
            extras.push(Extra { name: piece.name.clone(), leather, area_mm2, thickness_mm });
        }
        cuttings.sort_by(|a, b| b.area_mm2.total_cmp(&a.area_mm2));
        let sheet = self.sheet();
        Amount { cuttings, extras, sheet_mm: [sheet.width_mm, sheet.height_mm] }
    }
}

/// The area inside a closed outline.
fn area(outline: &[Point]) -> f32 {
    let next = outline.iter().cycle().skip(1);
    let sum: f32 = outline.iter().zip(next).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
    sum.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    fn amount(item: &str, leather: &str) -> Amount {
        catalog().job(item, leather).unwrap().amount()
    }

    #[test]
    fn a_rectangle_has_its_real_area() {
        let corners = [[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [0.0, 20.0]];
        assert_eq!(area(&corners.map(|[x, y]| Point { x, y })), 600.0);
    }

    #[test]
    fn a_card_holder_needs_four_pieces_and_some_waste() {
        let holder = amount("card_holder", "veg_tan");
        assert_eq!(holder.count(), 4);
        let pieces = holder.pieces_mm2();
        assert!((20_000.0..30_000.0).contains(&pieces), "{pieces}");
        assert!((pieces / holder.needed_mm2() - 0.85).abs() < 1e-4);
    }

    #[test]
    fn a_piece_with_a_copy_counts_two_times() {
        let gloves = amount("gloves", "deerskin");
        assert!(gloves.cuttings.iter().all(|cut| cut.count == 2));
        assert_eq!(gloves.count(), gloves.cuttings.len() * 2);
    }

    #[test]
    fn a_folded_edge_needs_more_leather() {
        let more = amount("card_holder", "carpincho").pieces_mm2();
        assert!(more > amount("card_holder", "veg_tan").pieces_mm2());
    }

    #[test]
    fn the_pieces_of_each_item_fit_in_their_sheet() {
        for item in &catalog().items {
            for suits in &item.leathers {
                let at = format!("{} in {}", item.id, suits.leather);
                let amount = amount(&item.id, &suits.leather);
                let [w, h] = amount.sheet_mm;
                assert!(amount.pieces_mm2() <= w * h + 1.0, "{at}");
                let (low, high) = amount.thickness_mm();
                assert!(low > 0.0 && low <= high && high < 7.0, "{at}: {low} {high}");
                for cut in &amount.cuttings {
                    let [w, h] = cut.size_mm;
                    assert!(cut.area_mm2 > 0.0 && cut.area_mm2 <= w * h + 1.0, "{at}: {cut:?}");
                }
            }
        }
    }
}
