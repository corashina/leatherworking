//! Quiet guitar pieces with silence between them.

use bevy::prelude::*;

use crate::Started;
use crate::pick::Pick;

/// The time from the first click to the first piece.
const FIRST_WAIT_S: f32 = 4.0;
const SILENCE_S: (f32, f32) = (20.0, 60.0);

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
