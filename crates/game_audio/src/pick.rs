//! Random choices.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::Sound;

#[derive(Resource)]
pub struct Pick {
    state: u32,
    last: HashMap<Sound, usize>,
}

impl Default for Pick {
    fn default() -> Self {
        Self { state: 0x9E37_79B9, last: HashMap::default() }
    }
}

impl Pick {
    /// 0.0 to 1.0, but not 1.0. This is xorshift: good for sound, not for secrets.
    pub fn part(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        (self.state >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.part()
    }

    /// A number less than `count`, but not `last`.
    pub fn other(&mut self, last: Option<usize>, count: usize) -> usize {
        match last {
            Some(last) if count > 1 => {
                let step = 1 + (self.part() * (count - 1) as f32) as usize;
                (last + step) % count
            }
            _ => (self.part() * count as f32) as usize,
        }
    }

    /// A file of this sound. It is never the same file two times in a row.
    pub fn file(&mut self, sound: Sound) -> usize {
        let file = self.other(self.last.get(&sound).copied(), sound.files().len());
        self.last.insert(sound, file);
        file
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_does_not_repeat_and_each_file_comes() {
        let mut pick = Pick::default();
        let files: Vec<usize> = (0..200).map(|_| pick.file(Sound::ChiselHitHard)).collect();
        assert!(files.windows(2).all(|pair| pair[0] != pair[1]));
        assert!((0..6).all(|file| files.contains(&file)));
        assert!(files.iter().all(|file| *file < 6));
    }

    #[test]
    fn one_choice_is_always_possible() {
        assert_eq!(Pick::default().other(Some(0), 1), 0);
    }

    #[test]
    fn between_stays_in_the_limits() {
        let mut pick = Pick::default();
        let values: Vec<f32> = (0..1000).map(|_| pick.between(20.0, 60.0)).collect();
        assert!(values.iter().all(|v| (20.0..60.0).contains(v)));
        assert!(values.iter().any(|v| *v < 25.0) && values.iter().any(|v| *v > 55.0));
    }
}
