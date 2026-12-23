//! The loading screen. It covers the window before the game starts to prepare a new scene, and it
//! goes away when the scene is ready. Without it, the game only seems to stop.
//!
//! This crate decides when it is there. `app` draws it above the canvas, because the browser can
//! move it also while the game is busy. It exists only with `Stages::covers`.

use bevy::prelude::*;

use crate::action::UiAction;
use crate::screen::{Place, Screens};

/// The cover needs this time to appear. The work starts after it, so the player sees the cover.
const APPEAR_SECONDS: f32 = 0.2;
const APPEAR_FRAMES: u32 = 3;
/// A shorter time looks like an error of the picture.
const SHORTEST_SECONDS: f32 = 0.7;
/// The scene is ready when this many frames in sequence are not slow.
const QUIET_FRAMES: u32 = 4;
const SLOW_FRAME_SECONDS: f32 = 0.1;
/// On a slow computer all frames are slow, so the cover does not wait longer than this.
const LONGEST_WAIT_SECONDS: f32 = 3.0;

/// The place to go to, and the action to send, when the cover is there.
#[derive(Clone, Debug, Default, PartialEq)]
struct Change {
    place: Option<Place>,
    action: Option<UiAction>,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Away,
    /// The cover appears. The old scene is still there.
    Appears(Change),
    /// The game prepares the new scene.
    Works,
}

/// The loading screen.
#[derive(Resource, Clone, Debug, Default)]
pub struct Cover {
    stage: Stage,
    /// The name of the new scene, for example `Key fob`.
    pub title: String,
    /// What the game does now, for the player.
    pub text: &'static str,
    /// The number of things that are not ready. `app` writes it.
    pub left: usize,
    /// The largest number of things that were not ready.
    most: usize,
    /// The time and the frames in this stage.
    seconds: f32,
    frames: u32,
    quiet: u32,
    waited: f32,
}

impl Cover {
    pub fn is_on(&self) -> bool {
        self.stage != Stage::Away
    }

    /// The part of the work that is done, from 0 to 100.
    pub fn percent(&self) -> u32 {
        match self.stage {
            Stage::Works if self.most > 0 => {
                (100 * self.most.saturating_sub(self.left) / self.most) as u32
            }
            // There is nothing to count.
            Stage::Works => (90.0 * self.seconds / SHORTEST_SECONDS).min(90.0) as u32,
            Stage::Away | Stage::Appears(_) => 0,
        }
    }

    /// Goes to a new scene behind the cover.
    pub(crate) fn hide(&mut self, title: String, place: Option<Place>, action: Option<UiAction>) {
        let text = match place {
            Some(Place::Shelf) => "Putting your work on the shelf",
            Some(Place::Character) => "Getting the clothes and the bags",
            Some(_) => "Laying out the leather and the tools",
            None => "Bringing it to the bench",
        };
        let stage = Stage::Appears(Change { place, action });
        *self = Self { stage, title, text, ..default() };
    }

    /// Counts one frame. It gives the change of the scene when the cover is there.
    fn step(&mut self, seconds: f32) -> Option<Change> {
        if !self.is_on() {
            return None;
        }
        self.frames += 1;
        // A slow frame before this one must not make the cover appear too fast.
        self.seconds += if self.stage == Stage::Works { seconds } else { seconds.min(0.05) };
        if let Stage::Appears(change) = &mut self.stage {
            if self.frames < APPEAR_FRAMES || self.seconds < APPEAR_SECONDS {
                return None;
            }
            let change = std::mem::take(change);
            (self.stage, self.frames) = (Stage::Works, 0);
            return Some(change);
        }
        self.most = self.most.max(self.left);
        if self.left > 0 {
            (self.quiet, self.waited) = (0, 0.0);
            return None;
        }
        self.waited += seconds;
        self.quiet = if seconds < SLOW_FRAME_SECONDS { self.quiet + 1 } else { 0 };
        let is_quiet = self.quiet >= QUIET_FRAMES || self.waited > LONGEST_WAIT_SECONDS;
        // The first frame after the change has the time of the frame before it.
        if is_quiet && self.frames > QUIET_FRAMES && self.seconds >= SHORTEST_SECONDS {
            self.stage = Stage::Away;
        }
        None
    }
}

pub(crate) fn is_away(cover: Res<Cover>) -> bool {
    !cover.is_on()
}

pub(crate) fn play(
    time: Res<Time<Real>>,
    mut cover: ResMut<Cover>,
    mut screens: ResMut<Screens>,
    mut actions: MessageWriter<UiAction>,
) {
    if !cover.is_on() {
        return;
    }
    if let Some(change) = cover.step(time.delta_secs()) {
        if let Some(place) = change.place {
            screens.go(place);
        }
        if let Some(action) = change.action {
            actions.write(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover() -> Cover {
        let mut cover = Cover::default();
        cover.hide("Key fob".into(), Some(Place::Bench), Some(UiAction::ShowMe));
        cover
    }

    /// The number of frames until the change of the scene.
    fn appear(cover: &mut Cover, seconds: f32) -> usize {
        let frames = (1..100).find(|_| cover.step(seconds).is_some());
        frames.expect("the scene changes")
    }

    #[test]
    fn the_player_sees_the_cover_before_the_work_starts() {
        assert!(appear(&mut cover(), 0.01) >= 20);
        assert!(appear(&mut cover(), 2.0) >= 3, "slow frames");
        assert_eq!(Cover::default().step(1.0), None);
    }

    #[test]
    fn it_stays_until_all_things_are_ready() {
        let mut cover = cover();
        appear(&mut cover, 0.01);
        cover.left = 4;
        for _ in 0..500 {
            assert_eq!(cover.step(0.01), None);
        }
        assert!(cover.is_on() && cover.percent() == 0);
        cover.left = 1;
        cover.step(0.01);
        assert_eq!(cover.percent(), 75);
        cover.left = 0;
        cover.step(1.5);
        assert!(cover.is_on(), "a slow frame shows that the game still works");
        for _ in 0..QUIET_FRAMES {
            cover.step(0.01);
        }
        assert!(!cover.is_on());
    }

    #[test]
    fn it_does_not_flash() {
        let mut cover = cover();
        appear(&mut cover, 0.01);
        let frames = (1..500).find(|_| {
            cover.step(0.01);
            !cover.is_on()
        });
        assert!(frames.is_some_and(|frames| (45..60).contains(&frames)), "{frames:?}");
    }

    #[test]
    fn it_goes_away_on_a_slow_computer() {
        let mut cover = cover();
        appear(&mut cover, 0.5);
        for _ in 0..8 {
            cover.step(0.5);
        }
        assert!(!cover.is_on());
    }
}
