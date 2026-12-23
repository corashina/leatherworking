//! Changes the picture of a finished item in small parts, so the game does not stop. The mesh of a
//! piece of a large item can take 0.1 s, and a jacket has more than 20 pieces.

use leather_data::{Leather, catalog};

use crate::arrange::{Drawings, PieceDrawing};
use crate::look::LeatherLook;

/// The way from the picture on the screen to a new one.
#[derive(Clone, Debug, Default)]
pub struct SlowChange {
    goal: Drawings,
    /// The pieces before this one are ready.
    next: usize,
}

impl SlowChange {
    pub fn new(goal: Drawings) -> Self {
        Self { goal, next: 0 }
    }

    /// Call it one time in each frame, until it gives `true`. It changes the look of all pieces
    /// immediately, but it makes only one new mesh. The hair and the metal parts come last.
    pub fn advance(&mut self, shown: &mut Drawings) -> bool {
        while let Some(piece) = self.goal.pieces.get(self.next) {
            let old = shown.pieces.get(self.next);
            let is_same = old.is_some_and(|old| same_shape(old, piece));
            let new = without_hair(piece);
            match shown.pieces.get_mut(self.next) {
                Some(old) => *old = new,
                None => shown.pieces.push(new),
            }
            self.next += 1;
            if !is_same {
                return false;
            }
        }
        *shown = self.goal.clone();
        true
    }
}

fn without_hair(piece: &PieceDrawing) -> PieceDrawing {
    let mut piece = piece.clone();
    piece.look.hair = None;
    piece
}

/// The two pieces have the same mesh.
fn same_shape(a: &PieceDrawing, b: &PieceDrawing) -> bool {
    a.id == b.id
        && a.view.outline == b.view.outline
        && a.view.thickness_mm == b.view.thickness_mm
        && a.view.stitches == b.view.stitches
        && a.extra.openings == b.extra.openings
        && a.extra.turned == b.extra.turned
        && a.extra.form == b.extra.form
}

impl Drawings {
    /// The same item with the look of another leather. The shape does not change, so this is only a
    /// first picture. Linings and other materials stay.
    pub fn in_leather(&self, from: &str, to: &str) -> Self {
        let look = |id: &str| catalog().leather(id).map(|l: &Leather| LeatherLook::for_leather(l));
        let mut new = self.clone();
        if let (Some(from), Some(to)) = (look(from), look(to)) {
            for piece in new.pieces.iter_mut().filter(|piece| piece.look == from) {
                piece.look = to;
            }
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use craft::ItemWork;
    use craft::robot::{Player, finish};

    use super::*;
    use crate::finished;

    fn made(item: &str, leather: &str) -> Drawings {
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        finish(&mut work, &Player::PERFECT);
        finished(&work).item
    }

    #[test]
    fn a_new_item_comes_piece_by_piece() {
        let goal = made("card_holder", "veg_tan");
        let mut change = SlowChange::new(goal.clone());
        let mut shown = Drawings::default();
        for count in 1..=goal.pieces.len() {
            assert!(!change.advance(&mut shown));
            assert_eq!(shown.pieces.len(), count);
        }
        assert!(change.advance(&mut shown));
        assert!(shown == goal);
    }

    #[test]
    fn a_new_look_comes_at_once() {
        let first = made("card_holder", "veg_tan");
        let other = first.in_leather("veg_tan", "pull_up");
        assert!(first != other);
        let mut shown = first.clone();
        assert!(SlowChange::new(other.clone()).advance(&mut shown));
        assert!(shown == other);
        assert!(other.in_leather("pull_up", "veg_tan") == first);
    }
}
