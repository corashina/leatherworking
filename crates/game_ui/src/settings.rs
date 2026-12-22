//! The player's settings. `app` saves them.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// The text sizes that the player can select, in percent.
pub const TEXT_SIZES: [u16; 5] = [90, 100, 125, 150, 200];

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Percent. One of `TEXT_SIZES`.
    pub text_size: u16,
    /// Tool sounds, 0..=1.
    pub sound: f32,
    /// Music, 0..=1.
    pub music: f32,
    /// Slower tools and more reach. `bench` uses this.
    pub easy_mouse: bool,
    /// The camera and the panels move immediately, without a slow movement.
    pub less_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { text_size: 100, sound: 0.8, music: 0.5, easy_mouse: false, less_motion: false }
    }
}

impl Settings {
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
    fn bad_values_are_repaired() {
        let bad = Settings { text_size: 5000, sound: f32::NAN, music: -3.0, ..default() };
        let good = bad.repaired();
        assert_eq!((good.text_size, good.sound, good.music), (200, 0.8, 0.0));
        assert!(TEXT_SIZES.contains(&Settings::default().text_size));
    }
}
