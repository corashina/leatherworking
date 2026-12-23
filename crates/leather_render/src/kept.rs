//! Keeps the results that do not change while the player works on one step. The picture is calculated
//! again after each movement, and a bag has more than 20 pieces.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bevy::math::Vec3;
use craft::{ItemWork, PieceView};
use leather_core::Point;
use leather_data::{Job, Piece};

use crate::arrange::{PieceDrawing, find_formed_edge, find_front, view_of};
use crate::form::Form;
use crate::marks::Extra;

#[derive(Default)]
struct Kept {
    /// The work of the last picture.
    work: Option<ItemWork>,
    views: HashMap<String, (PieceView, Extra)>,
}

/// The item and its leather, and the front of each piece: its id and the layer.
type Fronts = ([String; 2], HashMap<String, Option<(String, i8)>>);

/// A piece with its form, and the places near its edge.
struct FormedEdge {
    form: Form,
    outline: Vec<Point>,
    thickness_mm: f32,
    places: Rc<Vec<Vec3>>,
}

thread_local! {
    static EDGES: RefCell<HashMap<String, FormedEdge>> = RefCell::default();
    static KEPT: RefCell<Kept> = RefCell::default();
    static FRONTS: RefCell<Fronts> = RefCell::default();
}

/// The picture of each piece. Only the pieces of the current step are calculated again.
pub fn views(work: &ItemWork, job: &Job, pieces: &[&Piece]) -> Vec<(PieceView, Extra)> {
    let in_work = work.pieces_in_work();
    KEPT.with_borrow_mut(|kept| {
        if !kept.work.as_ref().is_some_and(|last| last.has_same_past(work)) {
            *kept = Kept { work: Some(work.clone()), ..Default::default() };
        }
        let view = |piece: &&Piece| {
            if in_work.contains(&piece.id.as_str()) {
                return view_of(work, job, piece);
            }
            let new = || view_of(work, job, piece);
            kept.views.entry(piece.id.clone()).or_insert_with(new).clone()
        };
        pieces.iter().map(view).collect()
    })
}

/// Places on the top and the bottom of a piece, near its edge. In mm, in the space of the piece.
pub fn formed_edge(piece: &PieceDrawing) -> Rc<Vec<Vec3>> {
    let (form, view) = (&piece.extra.form, &piece.view);
    if form.is_flat() {
        return Rc::new(find_formed_edge(piece));
    }
    EDGES.with_borrow_mut(|edges| {
        let is_same = |kept: &&FormedEdge| {
            kept.thickness_mm == view.thickness_mm
                && kept.outline == view.outline
                && kept.form == *form
        };
        if let Some(kept) = edges.get(&piece.id).filter(is_same) {
            return kept.places.clone();
        }
        let places = Rc::new(find_formed_edge(piece));
        let kept = FormedEdge {
            form: form.clone(),
            outline: view.outline.clone(),
            thickness_mm: view.thickness_mm,
            places: places.clone(),
        };
        edges.insert(piece.id.clone(), kept);
        places
    })
}

/// The piece that this piece lies behind, for a lining, a core or a back without a place in the
/// data. The second number is its layer.
pub fn front_of<'a>(job: &Job<'a>, piece: &Piece) -> Option<(&'a Piece, i8)> {
    if piece.place.is_some() {
        return None;
    }
    FRONTS.with_borrow_mut(|(item, fronts)| {
        let now = [&job.item.id, &job.leather.id];
        if now != item.each_ref() {
            *item = now.map(String::clone);
            fronts.clear();
        }
        let new = || find_front(job, piece).map(|(front, layer)| (front.id.clone(), layer));
        let front = fronts.entry(piece.id.clone()).or_insert_with(new).as_ref();
        front.and_then(|(id, layer)| Some((job.piece(id)?, *layer)))
    })
}

#[cfg(test)]
mod tests {
    use craft::Gesture;
    use craft::robot::{Player, gestures, play_step};
    use leather_data::catalog;

    use super::*;
    use crate::{arrange, finished};

    fn forget() {
        EDGES.take();
        KEPT.take();
        FRONTS.take();
    }

    fn check(work: &ItemWork, at: &str) {
        let kept = arrange(work);
        forget();
        assert!(kept == arrange(work), "{} {at}: {:?}", work.item(), work.step().map(|s| &s.id));
    }

    /// Checks the picture at the start, in the middle and at the end of each step, and after the
    /// player goes back.
    fn check_item(item: &str) {
        let leather = &catalog().item(item).unwrap().leathers[0].leather;
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        while work.step().is_some() {
            check(&work, "start");
            let before = work.clone();
            let all = gestures(&work, &Player::PERFECT);
            for part in all.chunks(all.len().div_ceil(2).max(1)) {
                for gesture in part {
                    work.apply(gesture.clone()).unwrap();
                }
                check(&work, "work");
            }
            if work.apply(Gesture::Back).is_ok() {
                check(&work, "back");
            }
            // An older record, as after a load.
            check(&before, "before");
            play_step(&mut work, &Player::PERFECT);
            check(&work, "end");
            work.apply(Gesture::NextStep).unwrap();
        }
        check(&work, "complete");
        let kept = finished(&work);
        forget();
        assert!(kept == finished(&work), "{item} finished");
    }

    #[test]
    fn kept_views_are_the_same_as_new_views() {
        let items: Vec<&str> = catalog().items.iter().map(|i| i.id.as_str()).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let count = std::thread::available_parallelism().map_or(2, |n| n.get());
        std::thread::scope(|scope| {
            for _ in 0..count {
                scope.spawn(|| {
                    let next = || next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    while let Some(item) = items.get(next()) {
                        check_item(item);
                    }
                });
            }
        });
    }
}
