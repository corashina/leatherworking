//! Which screens are open, and which one gets the input.

use bevy::prelude::*;

/// A full screen. One is always at the bottom of the stack.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Place {
    /// The choice of item and leather. The game starts here.
    #[default]
    Choose,
    Bench,
    Result,
    Shelf,
    /// The finished item without the numbers. The `workshop` crate gives the content.
    Photo,
    /// Stage 2.
    Shop,
    /// Stage 3. The `character` crate gives the content.
    Character,
    /// The choice of an exercise on a scrap of leather.
    Exercises,
    /// What the customers ask for. It opens with the shop.
    Orders,
    /// The choice of the leather. The `workshop` crate shows the finished item in the middle.
    Leather,
    /// The player selects a sheet of leather that holds all pieces. See `amount::PlanView`.
    Plan,
    /// The start and the result of rush mode. See `rush::RushView`.
    Rush,
}

/// A panel above a full screen.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Panel {
    /// Only above the bench. The player can work while it is open.
    Help,
    ToolBook,
    Menu,
    Settings,
    /// A question before a step that the player cannot undo.
    Question,
    /// The list of the sold items. The shelf opens it.
    Sold,
    /// The leathers and the looks of the tools that the player collects.
    Collection,
    /// The goals with their badges. See `goals::GoalsView`.
    Goals,
    /// The settings that few players change.
    MoreSettings,
    /// The letters that the player stamps into an item.
    Letters,
}

impl Place {
    /// Where the button "Back" and the Escape key go. `None`: the first screen, the bench, and the
    /// result with its own buttons.
    pub fn back(self) -> Option<Place> {
        match self {
            Self::Choose | Self::Bench | Self::Result => None,
            Self::Photo => Some(Self::Result),
            Self::Plan => Some(Self::Leather),
            _ => Some(Self::Choose),
        }
    }
}

/// The open screens. Change it only with its functions.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Screens {
    place: Place,
    panels: Vec<Panel>,
}

impl Screens {
    pub fn place(&self) -> Place {
        self.place
    }

    /// The open panels. The last one is on top.
    pub fn panels(&self) -> &[Panel] {
        &self.panels
    }

    pub fn is_open(&self, panel: Panel) -> bool {
        self.panels.contains(&panel)
    }

    /// Goes to a full screen and closes all panels.
    pub fn go(&mut self, place: Place) {
        self.place = place;
        self.panels.clear();
    }

    /// Opens a panel on top. A panel that is already open moves to the top.
    /// `Help` opens only above the bench.
    pub fn open(&mut self, panel: Panel) {
        if panel == Panel::Help && self.place != Place::Bench {
            return;
        }
        self.panels.retain(|p| *p != panel);
        self.panels.push(panel);
    }

    /// Closes the top panel. Gives `false` when no panel is open.
    pub fn close_top(&mut self) -> bool {
        self.panels.pop().is_some()
    }

    pub fn close(&mut self, panel: Panel) {
        self.panels.retain(|p| *p != panel);
    }

    /// Opens a closed panel, and closes an open one.
    pub fn toggle(&mut self, panel: Panel) {
        if self.is_open(panel) { self.close(panel) } else { self.open(panel) }
    }

    /// The Escape key: closes the top panel. With no panel, it goes back. On the first screen and
    /// on the bench, it opens the menu.
    pub fn escape(&mut self) {
        if self.close_top() {
            return;
        }
        match self.place.back() {
            Some(place) => self.go(place),
            None if self.place != Place::Result => self.open(Panel::Menu),
            None => {}
        }
    }

    /// The panel that stops all input to the screens below it.
    pub fn blocking_panel(&self) -> Option<Panel> {
        self.panels.iter().rev().copied().find(|p| *p != Panel::Help)
    }

    /// True when the tools on the bench can move.
    pub fn bench_is_active(&self) -> bool {
        self.place == Place::Bench && self.blocking_panel().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(place: Place) -> Screens {
        let mut s = Screens::default();
        s.go(place);
        s
    }

    #[test]
    fn the_game_starts_at_the_choice() {
        assert_eq!(Screens::default().place(), Place::Choose);
        assert!(!Screens::default().bench_is_active());
    }

    #[test]
    fn the_player_can_work_while_help_is_open() {
        let mut s = at(Place::Bench);
        s.open(Panel::Help);
        assert!(s.bench_is_active());
    }

    #[test]
    fn other_panels_stop_the_bench() {
        for panel in [Panel::ToolBook, Panel::Menu, Panel::Settings] {
            let mut s = at(Place::Bench);
            s.open(Panel::Help);
            s.open(panel);
            assert!(!s.bench_is_active(), "{panel:?}");
            assert!(s.close_top());
            assert!(s.bench_is_active() && s.is_open(Panel::Help));
        }
    }

    #[test]
    fn help_opens_only_on_the_bench() {
        let mut s = at(Place::Result);
        s.open(Panel::Help);
        assert!(s.panels().is_empty());
    }

    #[test]
    fn a_panel_opens_only_once() {
        let mut s = at(Place::Bench);
        s.open(Panel::Menu);
        s.open(Panel::Settings);
        s.open(Panel::Menu);
        assert_eq!(s.panels(), [Panel::Settings, Panel::Menu]);
    }

    #[test]
    fn escape_goes_back_one_step_and_then_opens_the_menu() {
        let mut s = at(Place::Bench);
        s.open(Panel::Menu);
        s.open(Panel::Settings);
        s.escape();
        assert_eq!(s.panels(), [Panel::Menu]);
        s.escape();
        assert!(s.bench_is_active());
        s.escape();
        assert!(s.is_open(Panel::Menu));
        let mut photo = at(Place::Photo);
        photo.escape();
        assert_eq!(photo.place(), Place::Result);
        let mut leather = at(Place::Leather);
        leather.escape();
        assert_eq!(leather.place(), Place::Choose);
        let mut choose = Screens::default();
        choose.escape();
        assert_eq!(choose.panels(), [Panel::Menu]);
        for place in [Place::Shop, Place::Shelf, Place::Exercises, Place::Rush, Place::Character] {
            let mut s = at(place);
            s.escape();
            assert_eq!(s.place(), Place::Choose, "{place:?}");
        }
    }

    #[test]
    fn a_new_place_closes_all_panels() {
        let mut s = at(Place::Bench);
        s.open(Panel::Help);
        s.open(Panel::Menu);
        s.go(Place::Choose);
        assert!(s.panels().is_empty());
    }
}
