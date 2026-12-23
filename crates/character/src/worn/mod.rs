//! Finished leather items on the body. Shapes that follow the body are made here. All other items
//! come from `leather_render` in their closed form.

mod band;
mod carry;
pub(crate) mod draw;
pub(crate) mod garment;
mod path;
mod sheet;
mod shell;
mod wardrobe;

use bevy::prelude::*;
use craft::ItemWork;
use leather_render::{Drawings, Finished, Fitted, PieceDrawing, Tint, arrange, finished};

use crate::data::BodyData;
use crate::figure::Figure;
pub use draw::WornItems;
pub use shell::{Joints, Shell};
pub(crate) use wardrobe::PLACES;
pub use wardrobe::{OnShelf, Wardrobe, place_of};

/// A material that is not leather and not thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Solid {
    Steel,
    Dial,
    Dark,
    Horn,
    Brass,
    Sole,
    /// The cloth inside a garment.
    Lining,
}

/// A piece of leather on the body. The drawing has the look and the marks of the work.
#[derive(Clone, Debug)]
pub struct Wrapped {
    pub drawing: PieceDrawing,
    pub shell: Shell,
}

/// All meshes of a worn item, in the start pose.
#[derive(Clone, Debug, Default)]
pub struct Worn {
    pub leather: Vec<Wrapped>,
    pub thread: Shell,
    pub solid: Vec<(Solid, Shell)>,
    pub firm: Vec<Firm>,
    pub tint: Tint,
}

/// A part that keeps its shape, for example a buckle or a bag.
#[derive(Clone, Debug)]
pub struct Firm {
    pub drawings: Drawings,
    /// In cm, in the start pose.
    pub place: Isometry3d,
    /// The bone that moves it.
    pub bone: usize,
    /// It hangs from this point in the space of the drawings, and stays vertical in each pose.
    pub hangs_from: Option<Vec3>,
    /// Makes the part wider in its own space. 1.0 is its true size.
    pub scale: Vec3,
}

impl Worn {
    /// A metal part. `joints` are of the leather below it.
    fn add_hardware(&mut self, id: &str, place: Isometry3d, joints: &Joints) {
        let most = (0..4).max_by(|&a, &b| joints.1[a].total_cmp(&joints.1[b])).unwrap_or(0);
        let fitted = vec![Fitted::hardware(id, Isometry3d::IDENTITY)];
        self.firm.push(Firm {
            drawings: Drawings { fitted, ..default() },
            place,
            bone: joints.0[most].into(),
            hangs_from: None,
            scale: Vec3::ONE,
        });
    }
}

/// The finished item of the player. Make it once: the calculation is slow.
#[derive(Clone, Debug)]
pub struct MadeItem {
    pub item: String,
    /// The flat pieces of an item that follows the body.
    pieces: Vec<PieceDrawing>,
    /// All other items in their closed form.
    closed: Finished,
    tint: Tint,
}

impl MadeItem {
    pub fn new(work: &ItemWork) -> Self {
        let item = work.item().to_string();
        let tint = Tint::of(work);
        if FOLLOWS_BODY.contains(&&*item) {
            return Self { pieces: arrange(work).pieces, closed: default(), item, tint };
        }
        Self { pieces: vec![], closed: finished(work), item, tint }
    }

    /// The leather of clothes.
    pub(crate) fn pieces(&self) -> &[PieceDrawing] {
        &self.pieces
    }

    /// Gives the selected colours to the threads and the metal.
    pub(crate) fn paint(&self, worn: &mut Worn) {
        worn.tint = self.tint;
        worn.firm.iter_mut().for_each(|part| part.drawings.tint = self.tint);
    }

    /// `over` has the leather clothes that a bag lies on. `None` when the item has no form.
    pub(crate) fn on(&self, data: &BodyData, figure: &Figure, over: &[&Shell]) -> Option<Worn> {
        let mut worn = match self.item.as_str() {
            "belt" => band::belt(data, figure, &self.pieces),
            "watch_strap" => band::watch(data, figure, &self.pieces, over),
            _ => carry::on(&self.item, &self.closed, data, figure, over),
        }?;
        self.paint(&mut worn);
        Some(worn)
    }
}

/// These items get their form here. All others come from `leather_render`.
const FOLLOWS_BODY: [&str; 7] =
    ["belt", "watch_strap", "vest", "jacket", "gloves", "ankle_boots", "apron"];

/// From 0 at `from` to 1 at `to`, without a corner.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
