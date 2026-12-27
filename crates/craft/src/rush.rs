//! The rules of rush mode: small pieces, one after the other, against the clock.
//!
//! - `Round` holds the clock, the level, the points and the sequence of the pieces.
//! - Each complete piece gives points and more time. A higher level gives more points but less time.
//! - The beats of the live score (`Run`) also give points. Its combo goes on from piece to piece.
//! - The clock is the only end of a round. A bad piece gives few points, but the round goes on.
//! - The rules know nothing about the screen. `app` moves the clock and puts the pieces on the bench.

use leather_core::{path_length, signed_area};
use leather_data::{ColorUse, catalog};

use crate::{Beat, Gesture, Grade, ItemWork, Target};

/// The time at the start of a round.
pub const START_S: f32 = 45.0;
/// The clock never shows more than this.
pub const MAX_S: f32 = 60.0;
/// A level has this many pieces.
pub const PIECES_IN_LEVEL: u32 = 4;
pub const LAST_LEVEL: u32 = 9;
/// The points for one, two and three stars.
pub const STARS: [u32; 3] = [5_000, 40_000, 150_000];

/// The extra time for a perfect piece in level 1, and its factor for each next level.
const EXTRA_S: f32 = 5.5;
const EXTRA_FACTOR: f32 = 0.77;
/// A fast piece gives this much more.
const FAST_FACTOR: f32 = 1.5;
const LETTERS: [&str; 8] = ["YES", "WOW", "ACE", "TOP", "HEY", "FUN", "OK", "GO"];

/// The word for a complete piece. A bad piece is also complete, so it gets no bad word.
pub fn word(grade: Grade) -> &'static str {
    match grade {
        Grade::Perfect => "Perfect!",
        Grade::Great => "Great!",
        Grade::Good => "Good",
        Grade::Off => "Done",
    }
}

/// The next piece for the bench.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The id in `Catalog::rush`.
    pub item: &'static str,
    pub leather: &'static str,
    pub letters: &'static str,
    /// Selects the colour by chance, for a piece with thread or dye.
    color: u64,
}

impl Piece {
    /// The work, ready for the one action of the player.
    pub fn start(&self) -> Result<ItemWork, String> {
        let mut work = ItemWork::start(self.item, self.leather, self.letters)?;
        if let Some(what) = work.open_color() {
            let colors = catalog().colors_for(what);
            // White thread is hard to see on some leathers, but a natural colour is not.
            let good = colors.iter().filter(|c| what != ColorUse::Thread || c.id != "white");
            let good: Vec<_> = good.collect();
            let id = good[self.color as usize % good.len()].id.clone();
            work.apply(Gesture::Color { what, id }).map_err(|_| "This colour is not possible.")?;
        }
        Ok(work)
    }
}

/// What a complete piece gave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gain {
    pub grade: Grade,
    pub points: u32,
    /// The extra time.
    pub seconds: f32,
    pub is_fast: bool,
    /// The new level, when this piece was the last of its level.
    pub new_level: Option<u32>,
}

/// One round.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub left_s: f32,
    /// The full time of the round so far.
    pub played_s: f32,
    pub points: u32,
    pub pieces: u32,
    pub perfect: u32,
    pub best_combo: u32,
    /// The time on the current piece.
    piece_s: f32,
    /// The pieces that still come before all pieces come again.
    bag: Vec<usize>,
    last: Option<usize>,
    chance: u64,
}

impl Round {
    /// The same `seed` gives the same pieces.
    pub fn new(seed: u64) -> Self {
        Self {
            left_s: START_S,
            played_s: 0.0,
            points: 0,
            pieces: 0,
            perfect: 0,
            best_combo: 0,
            piece_s: 0.0,
            bag: Vec::new(),
            last: None,
            // The generator cannot start at 0.
            chance: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
        }
    }

    /// From 1 to `LAST_LEVEL`.
    pub fn level(&self) -> u32 {
        (1 + self.pieces / PIECES_IN_LEVEL).min(LAST_LEVEL)
    }

    pub fn is_over(&self) -> bool {
        self.left_s <= 0.0
    }

    /// Moves the clock. True when the time ends now.
    pub fn tick(&mut self, seconds: f32) -> bool {
        if self.is_over() {
            return false;
        }
        let step = seconds.clamp(0.0, self.left_s);
        self.played_s += step;
        self.piece_s += step;
        self.left_s -= step;
        self.is_over()
    }

    /// Selects the next piece. All pieces come one time before a piece comes again.
    pub fn next_piece(&mut self) -> Piece {
        let rush = &catalog().rush;
        if self.bag.is_empty() {
            self.bag = (0..rush.len()).collect();
            for i in (1..self.bag.len()).rev() {
                let other = self.random(i + 1);
                self.bag.swap(i, other);
            }
            // The last entry comes first. The same piece must not come two times in sequence.
            if self.bag.last() == self.last.as_ref() {
                self.bag.rotate_right(1);
            }
        }
        let index = self.bag.pop().expect("the data has pieces for rush mode");
        self.last = Some(index);
        self.piece_s = 0.0;
        let item = &rush[index].item;
        let leather = &item.leathers[self.random(item.leathers.len())].leather;
        let letters = LETTERS[self.random(LETTERS.len())];
        Piece { item: &item.id, leather, letters, color: self.random(1 << 16) as u64 }
    }

    /// Counts one beat of the live score.
    pub fn beat(&mut self, beat: &Beat) {
        self.points += beat.points;
        self.best_combo = self.best_combo.max(beat.combo);
    }

    /// Counts a complete piece. `par_s` is the time of a fast player, see `par_s`.
    /// `multiplier` is 1 without a combo.
    pub fn complete(&mut self, quality: u8, par_s: f32, multiplier: u32) -> Gain {
        let level = self.level();
        let is_fast = self.piece_s <= par_s;
        let grade = Grade::of(quality.into());
        let more = 1.0 + 0.25 * (level - 1) as f32;
        let fast = if is_fast { FAST_FACTOR } else { 1.0 };
        let points = (f32::from(quality) * more * fast).round() as u32 * 10 * multiplier.max(1);
        let good = ((f32::from(quality) - 30.0) / 60.0).clamp(0.2, 1.0);
        let seconds = EXTRA_S * EXTRA_FACTOR.powi(level as i32 - 1) * good;
        let seconds = seconds.min(MAX_S - self.left_s).max(0.0);
        self.left_s += seconds;
        self.points += points;
        self.pieces += 1;
        self.perfect += u32::from(grade == Grade::Perfect);
        let new_level = Some(self.level()).filter(|new| *new != level);
        Gain { grade, points, seconds, is_fast, new_level }
    }

    fn random(&mut self, end: usize) -> usize {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 7;
        self.chance ^= self.chance << 17;
        ((self.chance >> 16) % end as u64) as usize
    }
}

/// All pieces with all letters, so the game can prepare the tools.
pub fn all_pieces() -> Vec<Piece> {
    let mut pieces = Vec::new();
    for item in catalog().rush.iter().map(|rush| &rush.item) {
        let words = if item.steps.iter().any(|step| step.action.stamps_letters()) {
            &LETTERS[..]
        } else {
            &LETTERS[..1]
        };
        let leather = &item.leathers[0].leather;
        pieces.extend(words.iter().map(|letters| Piece {
            item: &item.id,
            leather,
            letters,
            color: 0,
        }));
    }
    pieces
}

/// How many stars these points give.
pub fn stars(points: u32) -> u8 {
    STARS.iter().filter(|goal| points >= **goal).count() as u8
}

/// The time of a fast player for this work.
pub fn par_s(work: &ItemWork) -> f32 {
    let line =
        |paths: &[crate::PathTarget]| paths.iter().map(|p| path_length(&p.path)).sum::<f32>();
    let hand = match work.target() {
        Target::Hits(hits) => 0.45 * hits.len() as f32,
        Target::Stitches { count, .. } => 0.7 * count as f32,
        Target::Paths(paths) | Target::Edge(paths) => line(&paths) / 60.0,
        Target::Area { outline, .. } => signed_area(&outline).abs() / 1_000.0,
        _ => 3.0,
    };
    0.8 + hand
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::Run;
    use crate::robot::{Player, gestures, play_step};

    /// A player of the test. Each piece takes `times_par` times its par time.
    struct Kind {
        name: &'static str,
        times_par: f32,
        error_mm: f32,
        /// One piece of this many has an error that is four times larger.
        slip_each: u32,
    }

    /// Plays a full round with the live score.
    fn play(seed: u64, kind: &Kind) -> Round {
        let mut round = Round::new(seed);
        let mut run = Run::default();
        loop {
            let mut work = round.next_piece().start().unwrap();
            run.go_on(&work);
            let par = par_s(&work);
            if round.tick(par * kind.times_par) {
                return round;
            }
            let slips = round.random(kind.slip_each as usize) == 0;
            let error_mm = kind.error_mm * if slips { 4.0 } else { 1.0 };
            let player = Player { error_mm, tension: 1.0 + error_mm * 0.3 };
            while work.progress() < 1.0 {
                for gesture in gestures(&work, &player) {
                    let change = work.apply(gesture.clone()).unwrap();
                    for gain in run.follow(&work, &gesture, change, true) {
                        if let crate::Gain::Beat(beat) = gain {
                            round.beat(&beat);
                        }
                    }
                }
            }
            work.apply(Gesture::NextStep).unwrap();
            let quality = work.step_scores().pop().unwrap().1;
            round.complete(quality, par, run.multiplier());
        }
    }

    #[test]
    fn each_piece_has_one_action_and_can_be_perfect() {
        for rush in &catalog().rush {
            for suits in &rush.item.leathers {
                let piece = Piece {
                    item: &rush.item.id,
                    leather: &suits.leather,
                    letters: "WOW",
                    color: 5,
                };
                let mut work = piece.start().unwrap();
                assert_eq!(work.own_steps().len(), 1, "{piece:?}");
                assert!(!work.can_go_next() && work.current().is_empty(), "{piece:?}");
                play_step(&mut work, &Player::PERFECT);
                assert!(work.can_go_next(), "{piece:?}");
                let step = work.step().unwrap().id.clone();
                work.apply(Gesture::NextStep).unwrap();
                assert!(work.step().is_none(), "{piece:?}: one action only");
                assert!(
                    work.step_score(&step).unwrap() >= 95,
                    "{piece:?}: {:?}",
                    work.step_score(&step)
                );
            }
        }
    }

    #[test]
    fn two_pieces_in_sequence_have_different_steps() {
        // The hand stops when the step changes.
        let steps: BTreeSet<_> = catalog().rush.iter().map(|r| &r.practise[0]).collect();
        assert_eq!(steps.len(), catalog().rush.len());
    }

    #[test]
    fn all_pieces_come_before_a_piece_comes_again() {
        for seed in 0..50 {
            let mut round = Round::new(seed);
            let count = catalog().rush.len();
            let items: Vec<_> = (0..4 * count).map(|_| round.next_piece().item).collect();
            for bag in items.chunks(count) {
                assert_eq!(bag.iter().collect::<BTreeSet<_>>().len(), count, "{seed}");
            }
            assert!(items.windows(2).all(|two| two[0] != two[1]), "{seed}");
        }
    }

    #[test]
    fn rounds_with_other_seeds_are_different() {
        let first = |seed| Round::new(seed).next_piece();
        assert_eq!(first(7), first(7));
        assert!((0..20).map(|seed| first(seed).item).collect::<BTreeSet<_>>().len() > 3);
    }

    #[test]
    fn the_time_ends_one_time() {
        let mut round = Round::new(1);
        assert!(!round.tick(START_S - 0.1));
        assert!(round.tick(5.0));
        assert!(!round.tick(5.0) && round.is_over());
        assert_eq!((round.left_s, round.played_s), (0.0, START_S));
    }

    #[test]
    fn a_good_and_fast_piece_gives_more() {
        let piece = |quality, seconds| {
            let mut round = Round::new(1);
            round.next_piece();
            round.tick(seconds);
            round.complete(quality, 3.0, 1)
        };
        let perfect = piece(100, 2.0);
        assert_eq!((perfect.points, perfect.grade), (1_500, Grade::Perfect));
        assert_eq!((piece(100, 4.0).points, piece(60, 4.0).points), (1_000, 600));
        assert!(perfect.seconds > piece(60, 2.0).seconds);
        assert!(piece(0, 4.0).seconds > 0.0, "a bad piece also gives some time");
    }

    #[test]
    fn a_combo_multiplies_the_points_only() {
        let gain = |multiplier| Round::new(1).complete(80, 0.0, multiplier);
        assert_eq!(gain(3).points, 3 * gain(1).points);
        assert_eq!(gain(3).seconds, gain(1).seconds);
        assert_eq!(gain(0).points, gain(1).points);
    }

    #[test]
    fn a_new_level_gives_more_points_and_less_time() {
        let mut round = Round::new(1);
        let mut gains = Vec::new();
        for _ in 0..PIECES_IN_LEVEL * (LAST_LEVEL + 2) {
            round.left_s = 10.0;
            gains.push(round.complete(90, 0.0, 1));
        }
        let levels: Vec<_> = gains.iter().filter_map(|gain| gain.new_level).collect();
        assert_eq!(levels, (2..=LAST_LEVEL).collect::<Vec<_>>());
        let first: Vec<_> = gains.iter().step_by(PIECES_IN_LEVEL as usize).collect();
        let last = LAST_LEVEL as usize;
        assert!(first[..last].windows(2).all(|w| w[1].points > w[0].points));
        assert!(first[..last].windows(2).all(|w| w[1].seconds < w[0].seconds));
    }

    #[test]
    fn the_clock_has_a_limit() {
        let mut round = Round::new(1);
        for _ in 0..20 {
            round.complete(100, 0.0, 1);
            assert!(round.left_s <= MAX_S);
        }
    }

    /// A round takes about one to two minutes, for a new player and for a fast player.
    #[test]
    fn a_round_is_short_and_a_better_player_gets_more() {
        let mean = |name, times_par, error_mm, slip_each| {
            let kind = Kind { name, times_par, error_mm, slip_each };
            let rounds: Vec<_> = (0..20).map(|seed| play(seed, &kind)).collect();
            let of = |f: fn(&Round) -> f32| rounds.iter().map(f).sum::<f32>() / 20.0;
            let (time, points) = (of(|r| r.played_s), of(|r| r.points as f32));
            println!(
                "{}: {time:.0} s, {:.0} pieces, {:.0} perfect, combo {:.0}, {points:.0} points",
                kind.name,
                of(|r| r.pieces as f32),
                of(|r| r.perfect as f32),
                of(|r| r.best_combo as f32),
            );
            (time, points as u32)
        };
        let new = mean("new", 2.8, 0.7, 2);
        let usual = mean("usual", 1.6, 0.4, 3);
        let good = mean("good", 1.1, 0.25, 5);
        let expert = mean("expert", 0.8, 0.1, 20);
        for (time, _) in [new, usual, good, expert] {
            assert!((55.0..150.0).contains(&time), "{time}");
        }
        assert_eq!([new, usual, good, expert].map(|(_, points)| stars(points)), [1, 2, 3, 3]);
    }
}
