//! What the screens show about the amount of leather. `app` fills it with ready texts.

use bevy::prelude::*;

use crate::view::{Id, ToBuy};

/// The page `Place::Plan`: the player selects a sheet for the item and the leather in `Choice`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PlanView {
    pub item: String,
    pub leather: String,
    pub coins: u32,
    /// The cutting list. The largest piece is first.
    pub pieces: Vec<PieceView>,
    /// The calculation: a name and an area. The last line is the leather to buy.
    pub sum: Vec<(String, String)>,
    /// More facts, one line each, for example the thickness.
    pub notes: Vec<String>,
    /// The sheets that the shop sells, the smallest first.
    pub sheets: Vec<SheetView>,
    /// The sheet that the player selected, and if all pieces fit on it. Or the sheet that the
    /// player has.
    pub check: Option<SheetCheck>,
    /// The player has the leather. Only these tools are missing.
    pub tools: Option<ToBuy>,
    /// The player has the leather and all tools.
    pub ready: bool,
    /// Why the player cannot buy this leather now.
    pub locked: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PieceView {
    /// For example `2 x Thumb`.
    pub name: String,
    pub size: String,
    /// The area of all copies.
    pub area: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetView {
    pub id: Id,
    /// For example `Square panel`.
    pub name: String,
    pub size: String,
    pub area: String,
    /// The price of one sheet.
    pub price: u32,
}

/// The answer after the player selected a sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetCheck {
    /// The `id` of the `SheetView`. Empty for a sheet of the player.
    pub id: Id,
    pub fits: bool,
    /// The cheapest leather that holds all pieces.
    pub best: bool,
    /// One word or two, for example `Too small`.
    pub title: String,
    pub text: String,
    /// The sheet and the pieces to scale. The large squares are one unit of area.
    pub picture: Handle<Image>,
    /// The size of the picture in its own pixels.
    pub picture_size: Vec2,
    /// The numbers of the pieces, each with its place on the picture, from 0 to 1.
    pub numbers: Vec<(usize, Vec2)>,
    /// What the player pays: the sheets and the tools that are missing. `None` if it does not fit.
    pub to_buy: Option<ToBuy>,
}

/// The sheet that the player selected on the page. `game_ui` changes it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetPick {
    pub sheet: Option<Id>,
    /// The number of sheets that the player selected since the page opened.
    pub tries: usize,
}

impl SheetPick {
    pub fn pick(&mut self, sheet: Id) {
        if self.sheet.as_ref() != Some(&sheet) {
            *self = Self { sheet: Some(sheet), tries: self.tries + 1 };
        }
    }
}

/// What to buy for the finished item at home. `None` for an exercise.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LeatherUsed(pub Option<String>);

/// The sizes on the bench while the player puts the patterns on the leather.
/// They move with the camera.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Measures(pub Vec<Measure>);

/// A length in logical pixels of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    pub from: Vec2,
    pub to: Vec2,
    pub text: String,
    /// `false`: only the text shows, in the middle.
    pub line: bool,
}
