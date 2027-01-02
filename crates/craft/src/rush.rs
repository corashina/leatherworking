//! The rules of rush mode: small pieces, one after the other, against the clock.
//!
//! - `Round` holds the clock, the level, the points and the sequence of the pieces.
//! - Each complete piece gives points and more time. A higher level gives more points but less time.
//! - The beats of the live score (`Run`) also give points. Its combo goes on from piece to piece.
//! - The clock is the only end of a round. A bad piece gives few points, but the round goes on.
//! - After 3 to 5 pieces, a special piece comes: gold, a clock or a gift. See `Special`.
//! - When the time ends, one large final piece comes with its own short time.
//! - Each round has a `Twist`: one rule that is different.
//! - `Round::daily` is the challenge of one day: the same pieces for the full day, and two rules.
//! - The rules know nothing about the screen. `app` moves the clock and puts the pieces on the bench.

use leather_core::{path_length, signed_area};
use leather_data::{ColorUse, Exercise, StepKind, catalog};

use crate::{Beat, Gesture, Grade, ItemWork, Target};

/// The time at the start of a round.
pub const START_S: f32 = 45.0;
/// The clock never shows more than this.
pub const MAX_S: f32 = 60.0;
/// A level has this many pieces.
pub const PIECES_IN_LEVEL: u32 = 4;
pub const LAST_LEVEL: u32 = 9;
/// The points for one, two and three stars.
pub const STARS: [u32; 3] = [5_000, 50_000, 300_000];
/// The time for the final piece.
pub const FINAL_S: f32 = 15.0;

/// The extra time for a perfect piece in level 1, and its factor for each next level.
const EXTRA_S: f32 = 5.5;
const EXTRA_FACTOR: f32 = 0.77;
/// A fast piece gives this much more.
const FAST_FACTOR: f32 = 1.5;
const FAST_HANDS_FACTOR: f32 = 3.0;
const STEADY_HANDS_FACTOR: f32 = 2.0;
/// The final piece gives this much more than a small piece.
const FINAL_FACTOR: f32 = 5.0;

/// A gold piece gives this much more.
pub const GOLD_FACTOR: u32 = 5;
/// The extra time of a clock piece in level 1, more than the usual time.
const CLOCK_S: f32 = 7.0;
/// How long a power lasts in level 1.
const POWER_S: f32 = 10.0;
/// In the later levels a slow clock is shorter, or a round of a fast player has no end.
const SLOW_CLOCK_FACTOR: f32 = 0.85;
/// The speed of the slow clock.
const SLOW: f32 = 0.5;
/// This many usual pieces come before a special piece.
const USUAL_PIECES: [usize; 2] = [3, 5];
/// The same, in a round with more special pieces.
const FEW_USUAL_PIECES: [usize; 2] = [1, 2];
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

/// A piece that gives more than points and time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Special {
    /// `GOLD_FACTOR` times the points.
    Gold,
    /// Much more time.
    Clock,
    /// A `Power`. The player sees which one when the piece is complete.
    Gift,
}

/// What a gift gives, for some seconds. It starts immediately, so the player needs no key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Power {
    SlowClock,
    DoublePoints,
}

/// The rule that makes a round different. The first round of a player has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Twist {
    #[default]
    None,
    /// All special pieces are gold, and more of them come.
    GoldRush,
    /// Only pieces that need the hammer.
    HammerParty,
    /// All special pieces are gifts, and more of them come.
    GiftDay,
    /// Fast pieces give much more.
    FastHands,
    /// Perfect pieces give more.
    SteadyHands,
}

impl Twist {
    pub const ALL: [Self; 5] =
        [Self::GoldRush, Self::HammerParty, Self::GiftDay, Self::FastHands, Self::SteadyHands];

    /// The rule of the next round, after this number of full rounds. The player can read it before
    /// the round, so it does not come by chance.
    pub fn after(rounds: u32) -> Self {
        let next = rounds.checked_sub(1).map(|n| Self::ALL[n as usize % Self::ALL.len()]);
        next.unwrap_or_default()
    }

    fn has_more_specials(self) -> bool {
        matches!(self, Self::GoldRush | Self::GiftDay)
    }

    fn permits(self, rush: &Exercise) -> bool {
        self != Self::HammerParty || kind(rush).is_some_and(is_hit)
    }
}

/// The one action of a piece.
fn kind(rush: &Exercise) -> Option<StepKind> {
    rush.item.steps.last().map(|step| step.action.kind())
}

/// One click of the player is one hit.
fn is_hit(kind: StepKind) -> bool {
    use StepKind::*;
    matches!(kind, PunchSeam | PunchRound | Stamp | SetHardware)
}

/// The two rules of each day. Two days in sequence have four different ones. Then they start again.
const DAILY: [[Twist; 2]; 10] = {
    use Twist::*;
    [
        [GoldRush, HammerParty],
        [GiftDay, FastHands],
        [HammerParty, SteadyHands],
        [GoldRush, GiftDay],
        [FastHands, SteadyHands],
        [HammerParty, GiftDay],
        [GoldRush, FastHands],
        [GiftDay, SteadyHands],
        [HammerParty, FastHands],
        [GoldRush, SteadyHands],
    ]
};

/// The rules of the challenge on this day. `day` counts from any fixed day.
pub fn daily_twists(day: u32) -> [Twist; 2] {
    DAILY[day as usize % DAILY.len()]
}

/// The next piece for the bench.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The id in `Catalog::rush`.
    pub item: &'static str,
    pub leather: &'static str,
    pub letters: &'static str,
    pub special: Option<Special>,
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
    pub special: Option<Special>,
    /// From a gift.
    pub power: Option<Power>,
    /// It was the final piece. The round is over.
    pub is_final: bool,
    /// The new level, when this piece was the last of its level.
    pub new_level: Option<u32>,
}

/// One round.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    /// A usual round has one rule or none. The second one is only for the challenge of the day.
    pub twists: [Twist; 2],
    /// The day of the challenge. `None`: a usual round.
    pub day: Option<u32>,
    pub left_s: f32,
    /// The full time of the round so far.
    pub played_s: f32,
    pub points: u32,
    pub pieces: u32,
    pub perfect: u32,
    pub best_combo: u32,
    /// The complete gold pieces, clock pieces and gifts.
    pub specials: u32,
    pub gold: u32,
    /// The player completed the final piece.
    pub did_final: bool,
    /// The open power, with the seconds that it still has.
    power: Option<(Power, f32)>,
    is_final: bool,
    special: Option<Special>,
    /// This many usual pieces come before the next special piece.
    usual_left: usize,
    /// The time on the current piece.
    piece_s: f32,
    /// The pieces that still come before all pieces come again.
    bag: Vec<usize>,
    last: Option<usize>,
    chance: u64,
}

impl Round {
    /// The same `seed` and `twist` give the same pieces.
    pub fn new(seed: u64, twist: Twist) -> Self {
        Self::with([twist, Twist::None], None, chance(seed))
    }

    /// The challenge of this day. Each player gets the same pieces in the same sequence, and also the
    /// same final piece.
    pub fn daily(day: u32) -> Self {
        Self::with(daily_twists(day), Some(day), chance(day.into()))
    }

    fn with(twists: [Twist; 2], day: Option<u32>, chance: u64) -> Self {
        let mut round = Self {
            twists,
            day,
            left_s: START_S,
            played_s: 0.0,
            points: 0,
            pieces: 0,
            perfect: 0,
            best_combo: 0,
            specials: 0,
            gold: 0,
            did_final: false,
            power: None,
            is_final: false,
            special: None,
            usual_left: 0,
            piece_s: 0.0,
            bag: Vec::new(),
            last: None,
            chance,
        };
        round.usual_left = round.some_usual_pieces();
        round
    }

    fn has(&self, twist: Twist) -> bool {
        self.twists.contains(&twist)
    }

    fn some_usual_pieces(&mut self) -> usize {
        let is_few = self.twists.iter().any(|twist| twist.has_more_specials());
        let [low, high] = if is_few { FEW_USUAL_PIECES } else { USUAL_PIECES };
        low + self.random(high - low + 1)
    }

    /// From 1 to `LAST_LEVEL`.
    pub fn level(&self) -> u32 {
        (1 + self.pieces / PIECES_IN_LEVEL).min(LAST_LEVEL)
    }

    /// The time ended. Before the end of the round, `final_piece` gives more time.
    pub fn is_over(&self) -> bool {
        self.left_s <= 0.0
    }

    pub fn is_final(&self) -> bool {
        self.is_final
    }

    /// The open power, with the seconds that it still has.
    pub fn power(&self) -> Option<(Power, f32)> {
        self.power
    }

    /// Moves the clock. True when the time ends now.
    pub fn tick(&mut self, seconds: f32) -> bool {
        if self.is_over() {
            return false;
        }
        let mut rest = seconds.max(0.0);
        // A power can end in the middle of this step.
        if let Some((power, left)) = self.power {
            let part = rest.min(left);
            self.pass(part, if power == Power::SlowClock { SLOW } else { 1.0 });
            rest -= part;
            self.power = Some((power, left - part)).filter(|(_, left)| *left > 0.0);
        }
        self.pass(rest, 1.0);
        self.is_over()
    }

    fn pass(&mut self, seconds: f32, speed: f32) {
        let step = seconds.min(self.left_s / speed);
        self.played_s += step;
        self.piece_s += step;
        self.left_s = (self.left_s - step * speed).max(0.0);
    }

    /// Selects the next piece. All pieces come one time before a piece comes again.
    pub fn next_piece(&mut self) -> Piece {
        let rush = &catalog().rush;
        if self.bag.is_empty() {
            let permits = |rush| self.twists.iter().all(|twist| twist.permits(rush));
            let fits = |i: &usize| !rush[*i].is_final && permits(&rush[*i]);
            self.bag = (0..rush.len()).filter(fits).collect();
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
        // The dye covers the colour of a special piece, so that one waits for the next piece.
        self.special = None;
        if self.usual_left > 0 {
            self.usual_left -= 1;
        } else if kind(&rush[index]) != Some(StepKind::Dye) {
            self.special = Some(self.some_special());
            self.usual_left = self.some_usual_pieces();
        }
        self.piece(index)
    }

    /// The large piece at the end of the round. It has its own time.
    pub fn final_piece(&mut self) -> Piece {
        let rush = &catalog().rush;
        if let Some(day) = self.day {
            // The number of pieces before this one is different in each round.
            self.chance = chance(day.into());
        }
        let finals: Vec<usize> = (0..rush.len()).filter(|i| rush[*i].is_final).collect();
        let index = finals[self.random(finals.len())];
        self.is_final = true;
        self.special = None;
        self.power = None;
        self.left_s = FINAL_S;
        self.piece(index)
    }

    fn piece(&mut self, index: usize) -> Piece {
        self.piece_s = 0.0;
        let item = &catalog().rush[index].item;
        let leather = &item.leathers[self.random(item.leathers.len())].leather;
        let letters = LETTERS[self.random(LETTERS.len())];
        let color = self.random(1 << 16) as u64;
        Piece { item: &item.id, leather, letters, special: self.special, color }
    }

    fn some_special(&mut self) -> Special {
        match (self.has(Twist::GoldRush), self.has(Twist::GiftDay)) {
            (true, true) => [Special::Gold, Special::Gift][self.random(2)],
            (true, false) => Special::Gold,
            (false, true) => Special::Gift,
            (false, false) => {
                [Special::Gold, Special::Gold, Special::Clock, Special::Gift, Special::Gift]
                    [self.random(5)]
            }
        }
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
        let later = level as i32 - 1;
        let is_fast = self.piece_s <= par_s;
        let grade = Grade::of(quality.into());
        let mut factor = 1.0 + 0.25 * later as f32;
        if is_fast {
            let is_twist = self.has(Twist::FastHands);
            factor *= if is_twist { FAST_HANDS_FACTOR } else { FAST_FACTOR };
        }
        if grade == Grade::Perfect && self.has(Twist::SteadyHands) {
            factor *= STEADY_HANDS_FACTOR;
        }
        if self.is_final {
            factor *= FINAL_FACTOR;
        }
        let mut more = multiplier.max(1);
        if self.special == Some(Special::Gold) {
            more *= GOLD_FACTOR;
        }
        if self.power.is_some_and(|(power, _)| power == Power::DoublePoints) {
            more *= 2;
        }
        let points = (f32::from(quality) * factor).round() as u32 * 10 * more;

        let mut seconds = 0.0;
        if self.is_final {
            self.left_s = 0.0;
            self.did_final = true;
        } else {
            let good = ((f32::from(quality) - 30.0) / 60.0).clamp(0.2, 1.0);
            let clock = if self.special == Some(Special::Clock) { CLOCK_S } else { 0.0 };
            seconds = (EXTRA_S + clock) * EXTRA_FACTOR.powi(later) * good;
            seconds = seconds.min(MAX_S - self.left_s).max(0.0);
        }
        let power = (self.special == Some(Special::Gift)).then(|| {
            let power = [Power::SlowClock, Power::DoublePoints][self.random(2)];
            let is_slow = power == Power::SlowClock;
            let time = POWER_S * if is_slow { SLOW_CLOCK_FACTOR.powi(later) } else { 1.0 };
            self.power = Some((power, time));
            power
        });
        self.left_s += seconds;
        self.points += points;
        self.pieces += 1;
        self.perfect += u32::from(grade == Grade::Perfect);
        let special = self.special.take();
        self.specials += u32::from(special.is_some());
        self.gold += u32::from(special == Some(Special::Gold));
        let new_level = Some(self.level()).filter(|new| *new != level && !self.is_final);
        let is_final = self.is_final;
        Gain { grade, points, seconds, is_fast, special, power, is_final, new_level }
    }

    fn random(&mut self, end: usize) -> usize {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 7;
        self.chance ^= self.chance << 17;
        ((self.chance >> 16) % end as u64) as usize
    }
}

/// The start of the generator of chance. It cannot start at 0.
fn chance(seed: u64) -> u64 {
    seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1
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
            special: None,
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

    const KINDS: [Kind; 4] = [
        Kind { name: "new", times_par: 2.8, error_mm: 0.7, slip_each: 2 },
        Kind { name: "usual", times_par: 1.6, error_mm: 0.4, slip_each: 3 },
        Kind { name: "good", times_par: 1.1, error_mm: 0.25, slip_each: 5 },
        Kind { name: "expert", times_par: 0.8, error_mm: 0.1, slip_each: 20 },
    ];

    /// Plays a full round with the live score.
    fn play(mut round: Round, kind: &Kind) -> Round {
        let mut run = Run::default();
        let mut piece = round.next_piece();
        loop {
            let mut work = piece.start().unwrap();
            run.go_on(&work);
            let par = par_s(&work);
            let slips = round.random(kind.slip_each as usize) == 0;
            let error_mm = kind.error_mm * if slips { 4.0 } else { 1.0 };
            let player = Player { error_mm, tension: 1.0 + error_mm * 0.3 };
            let all = gestures(&work, &player);
            let each_s = par * kind.times_par / all.len() as f32;
            let mut is_late = false;
            for gesture in all {
                is_late = round.tick(each_s);
                if is_late {
                    break;
                }
                let change = work.apply(gesture.clone()).unwrap();
                for gain in run.follow(&work, &gesture, change, true) {
                    if let crate::Gain::Beat(beat) = gain {
                        round.beat(&beat);
                    }
                }
            }
            if !is_late {
                play_step(&mut work, &player);
                work.apply(Gesture::NextStep).unwrap();
                let quality = work.step_scores().pop().unwrap().1;
                round.complete(quality, par, run.multiplier());
            }
            piece = match (round.is_over(), round.is_final()) {
                (false, _) => round.next_piece(),
                (true, false) => round.final_piece(),
                (true, true) => return round,
            };
        }
    }

    fn usual_pieces() -> impl Iterator<Item = &'static Exercise> {
        catalog().rush.iter().filter(|rush| !rush.is_final)
    }

    #[test]
    fn each_piece_has_one_action_and_can_be_perfect() {
        for rush in &catalog().rush {
            for suits in &rush.item.leathers {
                let piece = Piece {
                    item: &rush.item.id,
                    leather: &suits.leather,
                    letters: "WOW",
                    special: None,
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
            let mut round = Round::new(seed, Twist::None);
            let count = usual_pieces().count();
            let items: Vec<_> = (0..4 * count).map(|_| round.next_piece().item).collect();
            for bag in items.chunks(count) {
                assert_eq!(bag.iter().collect::<BTreeSet<_>>().len(), count, "{seed}");
            }
            assert!(items.windows(2).all(|two| two[0] != two[1]), "{seed}");
        }
    }

    #[test]
    fn rounds_with_other_seeds_are_different() {
        let first = |seed| Round::new(seed, Twist::None).next_piece();
        assert_eq!(first(7), first(7));
        assert!((0..20).map(|seed| first(seed).item).collect::<BTreeSet<_>>().len() > 3);
    }

    #[test]
    fn the_time_ends_one_time() {
        let mut round = Round::new(1, Twist::None);
        assert!(!round.tick(START_S - 0.1));
        assert!(round.tick(5.0));
        assert!(!round.tick(5.0) && round.is_over());
        assert_eq!((round.left_s, round.played_s), (0.0, START_S));
    }

    #[test]
    fn a_good_and_fast_piece_gives_more() {
        let piece = |quality, seconds| {
            let mut round = Round::new(1, Twist::None);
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

    /// Completes pieces until this special piece is complete. The clock does not move.
    fn until(round: &mut Round, special: Special) -> Gain {
        for _ in 0..500 {
            round.left_s = 20.0;
            round.next_piece();
            let gain = round.complete(100, 0.0, 1);
            if gain.special == Some(special) {
                return gain;
            }
        }
        panic!("{special:?} does not come");
    }

    #[test]
    fn special_pieces_come_after_some_usual_ones() {
        for (twist, most) in [(Twist::None, 5), (Twist::GoldRush, 2), (Twist::GiftDay, 2)] {
            let mut seen = BTreeSet::new();
            for seed in 0..30 {
                let mut round = Round::new(seed, twist);
                let mut usual = 0;
                for n in 0..60 {
                    let piece = round.next_piece();
                    let Some(special) = piece.special else {
                        usual += 1;
                        continue;
                    };
                    assert!(n > 0 && usual > 0, "{seed}: a usual piece is between them");
                    // A piece with dye is never special, and there are two of them.
                    assert!(usual <= most + 2, "{seed}: {usual}");
                    let is_dye = |rush: &&Exercise| kind(rush) == Some(StepKind::Dye);
                    assert_ne!(catalog().exercise(piece.item).filter(is_dye).is_some(), true);
                    seen.insert(format!("{special:?}"));
                    usual = 0;
                }
            }
            let all = seen.iter().map(String::as_str).collect::<Vec<_>>();
            match twist {
                Twist::GoldRush => assert_eq!(all, ["Gold"]),
                Twist::GiftDay => assert_eq!(all, ["Gift"]),
                _ => assert_eq!(all, ["Clock", "Gift", "Gold"]),
            }
        }
    }

    #[test]
    fn a_gold_piece_gives_more_points_and_a_clock_piece_more_time() {
        let gain = |special| {
            let mut round = Round::new(3, Twist::None);
            (round.special, round.left_s) = (special, 10.0);
            round.complete(100, 0.0, 2)
        };
        let usual = gain(None);
        assert_eq!(gain(Some(Special::Gold)).points, GOLD_FACTOR * usual.points);
        assert_eq!(gain(Some(Special::Gold)).seconds, usual.seconds);
        let clock = gain(Some(Special::Clock));
        assert_eq!((clock.points, clock.seconds), (usual.points, usual.seconds + CLOCK_S));
    }

    #[test]
    fn a_gift_gives_a_power_that_ends() {
        let mut powers = BTreeSet::new();
        for seed in 0..20 {
            let mut round = Round::new(seed, Twist::GiftDay);
            let power = until(&mut round, Special::Gift).power.unwrap();
            powers.insert(format!("{power:?}"));
            round.left_s = 30.0;
            round.special = None;
            let before = round.power().unwrap().1;
            round.tick(4.0);
            let used = if power == Power::SlowClock { 2.0 } else { 4.0 };
            assert!((round.left_s - (30.0 - used)).abs() < 1e-3);
            assert!((round.power().unwrap().1 - (before - 4.0)).abs() < 1e-3);
            let usual = Round { power: None, ..round.clone() }.complete(100, 0.0, 1);
            let now = round.clone().complete(100, 0.0, 1);
            let more = if power == Power::DoublePoints { 2 } else { 1 };
            assert_eq!(now.points, more * usual.points);
            // One long step gives the same as many short ones.
            round.tick(before);
            assert_eq!(round.power(), None);
            let rest = before - 4.0;
            let slow = if power == Power::SlowClock { rest * SLOW } else { rest };
            assert!((round.left_s - (30.0 - used - slow - 4.0)).abs() < 1e-3);
        }
        assert_eq!(powers.len(), 2);
    }

    #[test]
    fn the_first_round_has_no_twist_and_then_each_one_comes() {
        assert_eq!(Twist::after(0), Twist::None);
        assert_eq!((1..=5).map(Twist::after).collect::<Vec<_>>(), Twist::ALL);
        assert_eq!(Twist::after(6), Twist::ALL[0]);
        Twist::after(u32::MAX);
    }

    #[test]
    fn a_twist_changes_the_round() {
        let mut party = Round::new(4, Twist::HammerParty);
        let items: BTreeSet<_> = (0..40).map(|_| party.next_piece().item).collect();
        assert!(items.len() >= 5, "{items:?}");
        for item in items {
            assert!(kind(catalog().exercise(item).unwrap()).is_some_and(is_hit), "{item}");
        }
        let points = |twist, quality, par_s| {
            let mut round = Round::new(4, twist);
            round.tick(1.0);
            round.complete(quality, par_s, 1).points
        };
        assert_eq!(points(Twist::FastHands, 100, 2.0), 3_000);
        assert_eq!(points(Twist::FastHands, 100, 0.0), 1_000);
        assert_eq!(points(Twist::SteadyHands, 100, 0.0), 2_000);
        assert_eq!(points(Twist::SteadyHands, 80, 0.0), 800);
    }

    #[test]
    fn a_final_piece_ends_the_round() {
        for seed in 0..10 {
            let mut round = Round::new(seed, Twist::None);
            round.next_piece();
            assert!(round.tick(START_S) && !round.is_final());
            let piece = round.final_piece();
            assert!(catalog().exercise(piece.item).unwrap().is_final && piece.special.is_none());
            assert_eq!((round.left_s, round.is_final(), round.is_over()), (FINAL_S, true, false));
            let mut late = round.clone();
            assert!(late.tick(FINAL_S) && late.is_over() && !late.did_final);
            round.tick(1.0);
            let gain = round.complete(100, 0.0, 1);
            assert_eq!((gain.points, gain.seconds, gain.new_level), (5_000, 0.0, None));
            assert!(gain.is_final && round.did_final && round.is_over());
        }
    }

    #[test]
    fn a_combo_multiplies_the_points_only() {
        let gain = |multiplier| Round::new(1, Twist::None).complete(80, 0.0, multiplier);
        assert_eq!(gain(3).points, 3 * gain(1).points);
        assert_eq!(gain(3).seconds, gain(1).seconds);
        assert_eq!(gain(0).points, gain(1).points);
    }

    #[test]
    fn a_new_level_gives_more_points_and_less_time() {
        let mut round = Round::new(1, Twist::None);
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
        let mut round = Round::new(1, Twist::None);
        for _ in 0..20 {
            round.complete(100, 0.0, 1);
            assert!(round.left_s <= MAX_S);
        }
    }

    /// A round takes about one to two minutes, for a new player and for a fast player.
    #[test]
    fn a_round_is_short_and_a_better_player_gets_more() {
        test_rounds(&[Twist::None, Twist::GoldRush]);
    }

    #[test]
    fn a_party_round_is_short_and_a_better_player_gets_more() {
        test_rounds(&[Twist::HammerParty, Twist::GiftDay]);
    }

    #[test]
    fn a_hands_round_is_short_and_a_better_player_gets_more() {
        test_rounds(&[Twist::FastHands, Twist::SteadyHands]);
    }

    fn test_rounds(twists: &[Twist]) {
        let mean = |twist, kind: &Kind| {
            const ROUNDS: u64 = 30;
            let rounds: Vec<_> =
                (0..ROUNDS).map(|seed| play(Round::new(seed, twist), kind)).collect();
            let of = |f: fn(&Round) -> f32| rounds.iter().map(f).sum::<f32>() / ROUNDS as f32;
            let (time, points) = (of(|r| r.played_s), of(|r| r.points as f32));
            println!(
                "{} {twist:?}: {time:.0} s, {:.0} pieces, {:.1} special, {:.0} perfect, \
                 combo {:.0}, final {:.1}, {points:.0} points",
                kind.name,
                of(|r| r.pieces as f32),
                of(|r| r.specials as f32),
                of(|r| r.perfect as f32),
                of(|r| r.best_combo as f32),
                of(|r| f32::from(u8::from(r.did_final))),
            );
            (time, points as u32)
        };
        for &twist in twists {
            let all = KINDS.each_ref().map(|kind| mean(twist, kind));
            for (time, _) in all {
                assert!((60.0..180.0).contains(&time), "{twist:?}: {time}");
            }
            let all = all.map(|(_, points)| points);
            assert!(all.is_sorted(), "{twist:?}: {all:?}");
            assert_eq!(all.map(stars), [1, 2, 3, 3], "{twist:?}: {all:?}");
        }
    }

    #[test]
    fn two_days_in_sequence_have_different_rules() {
        for day in 0..DAILY.len() as u32 {
            let (now, next) = (daily_twists(day), daily_twists(day + 1));
            assert!(now[0] != now[1] && !now.contains(&Twist::None));
            let same = now.iter().filter(|twist| next.contains(twist)).count();
            assert!(same == 0 || day == DAILY.len() as u32 - 1, "{day}: {now:?} {next:?}");
        }
        daily_twists(u32::MAX);
    }

    /// The pieces of a full day round, and the final one. The player completes `count` pieces.
    fn pieces_of(day: u32, count: usize, quality: u8) -> (Vec<Piece>, Piece) {
        let mut round = Round::daily(day);
        let mut pieces = Vec::new();
        for _ in 0..count {
            round.left_s = 20.0;
            pieces.push(round.next_piece());
            round.tick(f32::from(quality) * 0.05);
            round.complete(quality, 3.0, 2);
        }
        (pieces, round.final_piece())
    }

    #[test]
    fn a_day_has_the_same_pieces_for_each_round() {
        for day in 20_000..20_020 {
            let (good, last) = pieces_of(day, 40, 100);
            let (bad, last_of_bad) = pieces_of(day, 25, 40);
            assert_eq!(good[..25], bad);
            assert_eq!(last, last_of_bad, "the final piece is also the same");
        }
        let first = |day| pieces_of(day, 6, 80).0;
        let days: Vec<_> = (0..30).map(first).collect();
        assert!(days.windows(2).all(|two| two[0] != two[1]), "each day is different");
    }

    #[test]
    fn a_day_has_both_rules() {
        // A hammer party with gifts.
        let day = DAILY.iter().position(|two| *two == [Twist::HammerParty, Twist::GiftDay]);
        let (pieces, _) = pieces_of(day.unwrap() as u32, 30, 90);
        for piece in &pieces {
            assert!(kind(catalog().exercise(piece.item).unwrap()).is_some_and(is_hit));
            assert!(matches!(piece.special, None | Some(Special::Gift)));
        }
        assert!(pieces.iter().filter(|piece| piece.special.is_some()).count() > 8);
    }

    /// The stars of a usual round are also good for two rules.
    #[test]
    fn a_day_round_is_short_and_a_better_player_gets_more_stars() {
        for day in 0..DAILY.len() as u32 {
            let mean = |kind: &Kind| {
                const ROUNDS: u32 = 3;
                let days = (0..ROUNDS).map(|n| day + n * DAILY.len() as u32);
                let rounds: Vec<_> = days.map(|day| play(Round::daily(day), kind)).collect();
                assert!(rounds.iter().all(|round| (55.0..200.0).contains(&round.played_s)));
                rounds.iter().map(|round| round.points).sum::<u32>() / ROUNDS
            };
            let all = [mean(&KINDS[1]), mean(&KINDS[2])];
            println!("{:?}: {all:?}", daily_twists(day));
            assert!(stars(all[0]) >= 1 && all[0] < all[1] && stars(all[1]) == 3, "{day}: {all:?}");
        }
    }

    #[test]
    fn a_small_piece_takes_some_seconds_and_a_final_one_fits_its_time() {
        for rush in &catalog().rush {
            let leather = &rush.item.leathers[0].leather;
            let work = ItemWork::start(&rush.item.id, leather, "WOW").unwrap();
            let par = par_s(&work);
            println!("{}: {par:.1} s", rush.item.id);
            let limits = if rush.is_final { 5.0..FINAL_S * 0.6 } else { 1.8..5.0 };
            assert!(limits.contains(&par), "{}: {par}", rush.item.id);
        }
    }
}
