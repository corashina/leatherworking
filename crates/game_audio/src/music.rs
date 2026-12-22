//! Quiet guitar pieces with silence between them.

use bevy::prelude::*;

use crate::pick::Pick;
use crate::{PlaySound, Sound, Started};

/// The time from the first click to the first piece.
const FIRST_WAIT_S: f32 = 4.0;
const SILENCE_S: (f32, f32) = (20.0, 60.0);
/// The guitar signs last about this time.
const SIGN_S: f32 = 3.0;
/// The music is this loud during a sign.
const LOW: f32 = 0.15;
const LOW_RATE: f32 = 6.0;

pub struct Piece {
    pub title: &'static str,
    pub file: &'static [u8],
    pub seconds: f32,
}

pub const PIECES: [Piece; 3] = [
    Piece {
        title: "Bench light",
        file: include_bytes!("../music/bench_light.ogg"),
        seconds: 136.2,
    },
    Piece {
        title: "Slow milonga",
        file: include_bytes!("../music/slow_milonga.ogg"),
        seconds: 117.3,
    },
    Piece {
        title: "Evening shelf",
        file: include_bytes!("../music/evening_shelf.ogg"),
        seconds: 124.6,
    },
];

/// Starts a piece. The number is an index in `PIECES`.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct PlayMusic(pub usize);

pub struct Turn {
    last: Option<usize>,
    wait_s: f32,
}

impl Default for Turn {
    fn default() -> Self {
        Self { last: None, wait_s: FIRST_WAIT_S }
    }
}

pub fn next_piece(
    time: Res<Time>,
    started: Res<Started>,
    mut turn: Local<Turn>,
    mut pick: ResMut<Pick>,
    mut out: MessageWriter<PlayMusic>,
) {
    if !started.0 {
        return;
    }
    turn.wait_s -= time.delta_secs();
    if turn.wait_s <= 0.0 {
        let piece = pick.other(turn.last, PIECES.len());
        turn.last = Some(piece);
        turn.wait_s = PIECES[piece].seconds + pick.between(SILENCE_S.0, SILENCE_S.1);
        out.write(PlayMusic(piece));
    }
}

/// The music is almost silent while a guitar sign plays, because the two can have different keys.
#[derive(Resource, Debug)]
pub struct Quiet {
    /// The signs that come: the times to their starts.
    signs: Vec<f32>,
    /// The loudness of the music now, from `LOW` to 1.0.
    pub part: f32,
}

impl Default for Quiet {
    fn default() -> Self {
        Self { signs: Vec::new(), part: 1.0 }
    }
}

pub fn be_quiet(time: Res<Time>, mut plays: MessageReader<PlaySound>, mut quiet: ResMut<Quiet>) {
    let signs = plays.read().filter(|p| matches!(p.sound, Sound::ItemDone | Sound::TierOpen));
    let new: Vec<f32> = signs.map(|p| p.delay_s).collect();
    if new.is_empty() && quiet.signs.is_empty() && quiet.part >= 1.0 {
        return;
    }
    let seconds = time.delta_secs();
    quiet.signs.extend(new);
    quiet.signs.iter_mut().for_each(|start_s| *start_s -= seconds);
    quiet.signs.retain(|start_s| *start_s > -SIGN_S);
    // The music goes down a little before the sign.
    let low = quiet.signs.iter().any(|start_s| *start_s < 0.4);
    let goal = if low { LOW } else { 1.0 };
    quiet.part += (goal - quiet.part) * (1.0 - (-LOW_RATE * seconds).exp());
    if (quiet.part - goal).abs() < 0.01 {
        quiet.part = goal;
    }
}
