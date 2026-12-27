//! The sound of an `Impact`: a deep layer for a strong hit, brass for gold, and a string for a note.
//! The sound of the tool itself comes from `tools.rs`.

use bevy::prelude::*;
use leather_core::ecs::{Burst, HIGHEST_NOTE, Impact, Tier};

use crate::Sound;
use crate::play::Play;

/// A second deep layer or a second string must not come sooner than this. The game can do many hits
/// in one second for the player.
const APART_S: f32 = 0.07;
/// The five tones of `Impact::note`, in semitones above the lowest one: G, A, B, D, E.
const TONES: [i32; 5] = [0, 2, 4, 7, 9];
/// The tones of one file. The middle one has the usual speed.
const TONES_IN_FILE: u8 = 3;

/// The file and the speed for a note.
fn string(note: u8) -> (usize, f32) {
    let semitones = |note: u8| i32::from(note / 5) * 12 + TONES[usize::from(note % 5)];
    let note = note.min(HIGHEST_NOTE);
    let file = note / TONES_IN_FILE;
    let middle = file * TONES_IN_FILE + 1;
    let up = (semitones(note) - semitones(middle)) as f32;
    (usize::from(file), (up / 12.0).exp2())
}

/// The seconds since the last deep layer and the last string.
pub struct Since {
    thump: f32,
    pluck: f32,
}

impl Default for Since {
    fn default() -> Self {
        Self { thump: APART_S, pluck: APART_S }
    }
}

pub fn impact_sounds(
    mut impacts: MessageReader<Impact>,
    time: Res<Time>,
    mut since: Local<Since>,
    mut play: Play,
) {
    since.thump += time.delta_secs();
    since.pluck += time.delta_secs();
    let (mut tier, mut gold, mut note) = (None, None, None);
    for impact in impacts.read() {
        tier = tier.max(Some(impact.tier));
        note = note.max(impact.note);
        if impact.burst == Burst::Gold {
            gold = gold.max(Some(impact.tier));
        }
    }
    if tier > Some(Tier::Small) && since.thump >= APART_S {
        since.thump = 0.0;
        let (speed, volume) = if tier == Some(Tier::Large) { (0.8, 1.5) } else { (1.1, 0.8) };
        play.layer(Sound::Thump, speed, volume);
    }
    match gold {
        Some(Tier::Large) => play.layer(Sound::Shine, 1.0, 1.3),
        Some(Tier::Medium) => play.layer(Sound::Shine, 1.0, 0.8),
        _ => {}
    }
    if let Some(note) = note.filter(|_| since.pluck >= APART_S) {
        since.pluck = 0.0;
        let (file, speed) = string(note);
        play.exact(Sound::Pluck, file, speed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_note_is_higher_than_the_one_before() {
        // The tone of each file, from `punch.py`.
        const FILES: [f32; 5] = [57.0, 64.0, 71.0, 79.0, 86.0];
        let tone = |note| {
            let (file, speed) = string(note);
            assert!((0.83..1.2).contains(&speed), "a string must not sound strange: {speed}");
            FILES[file] + 12.0 * speed.log2()
        };
        let tones: Vec<f32> = (0..=HIGHEST_NOTE).map(tone).collect();
        assert!((tones[0] - 55.0).abs() < 0.01, "{tones:?}");
        assert!(
            tones.windows(2).all(|pair| (1.9..3.1).contains(&(pair[1] - pair[0]))),
            "{tones:?}"
        );
        assert_eq!(string(HIGHEST_NOTE), string(200));
        assert_eq!(usize::from(HIGHEST_NOTE / TONES_IN_FILE) + 1, Sound::Pluck.files().len());
    }
}
