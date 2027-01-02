//! The player's settings. `app` saves them.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::units::Units;

/// The text sizes that the player can select, in percent.
pub const TEXT_SIZES: [u16; 5] = [90, 100, 125, 150, 200];

/// The letters for the initials.
pub const LETTERS: &str = "ABCDEFGHIJKLMNÑOPQRSTUVWXYZ";

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Percent. One of `TEXT_SIZES`.
    pub text_size: u16,
    /// Tool sounds, 0..=1.
    pub sound: f32,
    /// Music, 0..=1.
    pub music: f32,
    /// The tools go nearer to the lines and the marks. `bench` uses this.
    pub easy_mouse: bool,
    /// The camera and the panels move immediately, without a slow movement.
    pub less_motion: bool,
    /// The letters that the player stamps into an item. 0 to 3 capital letters.
    pub initials: String,
    /// Help opens by itself in the first item and at each new kind of step.
    pub first_help: bool,
    /// The room needs less time from the graphics card. `workshop` uses this.
    pub simple_room: bool,
    /// Bright things shine, and the picture has stronger colours. `workshop` uses this.
    pub glow: bool,
    /// The units of all sizes on the screens.
    pub units: Units,
    /// How strong the picture shakes after a hit, 0..=1. `effects` uses this. Read `shake()`.
    pub shake: f32,
    /// No bright flashes. Each effect that makes a large part of the picture brighter reads this.
    pub fewer_flashes: bool,
    /// A complete step goes to the next one by itself. Patterns that the player knows go to their
    /// places by themselves. Only with `Stages::quick`.
    pub quick_steps: bool,
    /// The game gives the correct tool in each step, and the ruler for straight lines. `false`: the
    /// player takes the tools. A new player starts with it, see `app::save`.
    pub auto_tools: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            text_size: 100,
            sound: 0.8,
            music: 0.5,
            easy_mouse: false,
            less_motion: false,
            initials: "AB".into(),
            first_help: true,
            simple_room: false,
            glow: true,
            units: Units::Centimetres,
            shake: 0.7,
            fewer_flashes: false,
            quick_steps: true,
            auto_tools: false,
        }
    }
}

impl Settings {
    /// Adds a letter to the initials. After three letters, it starts again.
    pub fn add_letter(&mut self, letter: char) {
        if self.initials.chars().count() >= 3 {
            self.initials.clear();
        }
        self.initials.push(letter);
    }

    /// The shake that the player permits. `Less movement` stops it.
    pub fn shake(&self) -> f32 {
        if self.less_motion { 0.0 } else { self.shake }
    }

    /// Corrects values from an old or damaged save file.
    pub fn repaired(self) -> Self {
        let standard = Self::default();
        let volume = |v: f32, instead: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { instead };
        let text_size = TEXT_SIZES
            .into_iter()
            .min_by_key(|size| size.abs_diff(self.text_size))
            .unwrap_or(standard.text_size);
        Self {
            text_size,
            sound: volume(self.sound, standard.sound),
            music: volume(self.music, standard.music),
            shake: volume(self.shake, standard.shake),
            initials: self.initials.chars().filter(|c| LETTERS.contains(*c)).take(3).collect(),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_survive_a_save() {
        let s = Settings { text_size: 150, music: 0.0, easy_mouse: true, ..default() };
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), s);
    }

    #[test]
    fn an_old_save_without_a_setting_gets_the_standard_value() {
        let s: Settings = serde_json::from_str(r#"{"sound":0.25}"#).unwrap();
        assert_eq!(s, Settings { sound: 0.25, ..default() });
    }

    #[test]
    fn less_movement_stops_the_shake() {
        assert!(Settings::default().shake() > 0.0);
        assert_eq!(Settings { less_motion: true, ..default() }.shake(), 0.0);
    }

    #[test]
    fn the_fourth_letter_starts_new_initials() {
        let mut s = Settings { initials: "K".into(), ..default() };
        s.add_letter('L');
        s.add_letter('M');
        assert_eq!(s.initials, "KLM");
        s.add_letter('P');
        assert_eq!(s.initials, "P");
    }

    #[test]
    fn bad_values_are_repaired() {
        let bad = Settings {
            text_size: 5000,
            sound: f32::NAN,
            music: -3.0,
            shake: f32::INFINITY,
            ..default()
        };
        let good = bad.repaired();
        assert_eq!((good.text_size, good.sound, good.music, good.shake), (200, 0.8, 0.0, 0.7));
        let bad = Settings { initials: "a4KÑMX".into(), ..default() };
        assert_eq!(bad.repaired().initials, "KÑM");
        assert!(TEXT_SIZES.contains(&Settings::default().text_size));
    }
}
