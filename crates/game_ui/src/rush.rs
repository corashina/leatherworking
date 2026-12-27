//! Rush mode on the screens: the clock, the points, and the words that come and go. `app` fills
//! `RushView` and `RushClock`. `screens/rush.rs` builds the fixed parts.

use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::Val2;

use crate::action::UiAction;
use crate::enter::{Enter, Way};
use crate::follow::MouseGoesThrough;
use crate::nav::SceneChange;
use crate::screen::{Place, Screens};
use crate::settings::Settings;
use crate::skin::{Ground, Skin};
use crate::theme::{TextStyle, Theme};
use crate::widgets::column;

/// The clock becomes red when it has this many seconds, and each of them has a small jump.
pub const LAST_SECONDS: f32 = 10.0;
/// The row of stitches shows the time. It has one stitch for each of these seconds.
pub const CLOCK_STITCHES: u32 = 60;
/// After a round, the player still clicks fast. The first clicks on the result do nothing.
const WAIT_SECONDS: f32 = 0.6;
const GAIN_SECONDS: f32 = 1.3;
const GAIN_TOP: f32 = 18.0;
/// The distance of the gain from the middle of the window. The clock is between the two.
const GAIN_SIDE: f32 = 336.0;

/// What a round shows. It changes with each piece, not in each frame.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct RushView {
    /// A round is on the bench. Then the bench screen has no steps and no tools.
    pub on: bool,
    /// All tools of the round are ready, so a new round needs no loading screen.
    pub is_loaded: bool,
    /// One word for the work on this piece, for example `Cut!`.
    pub verb: String,
    /// How to do it.
    pub hint: String,
    pub points: u32,
    pub level: u32,
    pub pieces: u32,
    /// The complete pieces of this level, and all of them.
    pub in_level: (u32, u32),
    /// The large word in the middle, for example `Go!`. A new number shows it.
    pub word: (u32, String),
    /// What the last piece gave. A new number shows it.
    pub gain: (u32, RushGain),
    /// The points for one, two and three stars.
    pub goals: [u32; 3],
    pub best: Option<RushBest>,
    /// The round that ended last.
    pub result: Option<RushResult>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RushGain {
    /// For example `Perfect!`.
    pub word: String,
    pub points: u32,
    pub seconds: f32,
    pub is_fast: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RushBest {
    pub points: u32,
    pub pieces: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RushResult {
    pub points: u32,
    pub stars: u8,
    pub pieces: u32,
    pub perfect: u32,
    pub level: u32,
    pub seconds: f32,
    /// The best points before this round. `None`: this was the first round.
    pub best_before: Option<u32>,
}

impl RushResult {
    /// More points than in all rounds before. The first round has nothing to beat.
    pub fn is_new_best(&self) -> bool {
        self.best_before.is_some_and(|best| self.points > best)
    }
}

/// The clock. It changes in each frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct RushClock {
    pub left_s: f32,
}

/// The seconds in figures.
#[derive(Component)]
pub(crate) struct ClockFigure;

/// The row of stitches that becomes shorter.
#[derive(Component)]
pub(crate) struct ClockRow;

/// It goes away after some seconds.
#[derive(Component)]
pub(crate) struct Fleeting {
    left_s: f32,
    /// It goes up at the end.
    way: f32,
}

/// Which piece the screen showed last. So only a new piece moves its paper.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShownPiece(pub u32);

/// How long the start screen of rush mode is open.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(crate) struct OpenFor(f32);

impl OpenFor {
    pub fn is_ready(self) -> bool {
        self.0 >= WAIT_SECONDS
    }
}

/// `12500` is `12,500`.
pub fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The seconds that the clock shows. It shows 0 only at the end.
pub(crate) fn full_seconds(left_s: f32) -> u32 {
    left_s.max(0.0).ceil() as u32
}

pub(crate) fn clock_row(left_s: f32) -> Skin {
    let done = full_seconds(left_s).min(CLOCK_STITCHES);
    Skin::Row { all: CLOCK_STITCHES, done, on: Ground::Dark, weak: left_s <= LAST_SECONDS }
}

pub(crate) fn remember_piece(view: Res<RushView>, mut shown: ResMut<ShownPiece>) {
    let now = ShownPiece(if view.on { view.pieces + 1 } else { 0 });
    shown.set_if_neq(now);
}

pub(crate) fn move_clock(
    mut commands: Commands,
    clock: Res<RushClock>,
    theme: Res<Theme>,
    mut figures: Query<(Entity, &mut Text, &mut TextColor), With<ClockFigure>>,
    mut rows: Query<&mut Skin, With<ClockRow>>,
) {
    let seconds = full_seconds(clock.left_s);
    let is_last = clock.left_s <= LAST_SECONDS;
    for (entity, mut text, mut color) in &mut figures {
        let new = seconds.to_string();
        if text.0 != new {
            text.0 = new;
            if is_last {
                commands.entity(entity).insert(Enter::new(Way::Hop, 0.0));
            }
        }
        color.set_if_neq(TextColor(theme.clock_color(is_last)));
    }
    for mut row in &mut rows {
        row.set_if_neq(clock_row(clock.left_s));
    }
}

/// Shows the large word in the middle, and what the last piece gave.
pub(crate) fn show_words(
    mut commands: Commands,
    view: Res<RushView>,
    screens: Res<Screens>,
    theme: Res<Theme>,
    old: Query<(Entity, &IsGain)>,
    mut seen: Local<(u32, u32)>,
) {
    let now = (view.word.0, view.gain.0);
    let new = (now.0 != seen.0, now.1 != seen.1);
    *seen = now;
    if !view.on || screens.place() != Place::Bench {
        old.iter().for_each(|(entity, _)| commands.entity(entity).despawn());
        return;
    }
    let mut remove = |gain: bool| {
        old.iter().filter(|(_, is)| is.0 == gain).for_each(|(e, _)| commands.entity(e).despawn());
    };
    if new.0 {
        remove(false);
    }
    if new.1 {
        remove(true);
    }
    if new.0 && !view.word.1.is_empty() {
        let place = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(34),
            align_items: AlignItems::Center,
            ..column(0.0)
        };
        let mouse = (MouseGoesThrough, Pickable::IGNORE);
        commands
            .spawn((
                IsGain(false),
                Fleeting { left_s: 1.0, way: 0.0 },
                place,
                GlobalZIndex(2),
                mouse,
            ))
            .with_child((
                theme.light_text(TextStyle::Figure, view.word.1.clone()),
                Enter::new(Way::Pop, 0.0),
            ));
    }
    if new.1 && !view.gain.1.word.is_empty() {
        let gain = &view.gain.1;
        let place = Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            margin: UiRect::left(px(GAIN_SIDE)),
            top: px(GAIN_TOP),
            align_items: AlignItems::FlexStart,
            ..column(0.0)
        };
        let fleeting = Fleeting { left_s: GAIN_SECONDS, way: -30.0 };
        let mouse = (MouseGoesThrough, Pickable::IGNORE);
        commands
            .spawn((IsGain(true), fleeting, place, GlobalZIndex(1), UiTransform::default(), mouse))
            .with_children(|p| {
                let (text, font, _) = theme.text(TextStyle::Title, gain.word.clone());
                let gold = TextColor(theme.palette.gold);
                p.spawn((text, font, gold, Enter::new(Way::Pop, 0.0)));
                let fast = if gain.is_fast { "Fast  " } else { "" };
                let line = format!("{fast}+{}", grouped(gain.points));
                p.spawn(theme.light_text(TextStyle::Heading, line));
                if gain.seconds >= 0.05 {
                    let line = format!("+{:.1} seconds", gain.seconds);
                    p.spawn(theme.light_text(TextStyle::Name, line));
                }
            });
    }
}

/// `true`: the gain. `false`: the large word.
#[derive(Component)]
pub(crate) struct IsGain(bool);

pub(crate) fn fade(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut parts: Query<(Entity, &mut Fleeting, Option<&mut UiTransform>)>,
) {
    const END_SECONDS: f32 = 0.2;
    for (entity, mut part, place) in &mut parts {
        part.left_s -= time.delta_secs().min(0.1);
        if part.left_s <= 0.0 {
            commands.entity(entity).despawn();
        } else if let Some(mut place) = place
            && part.left_s < END_SECONDS
            && part.way != 0.0
            && !settings.less_motion
        {
            let part_done = 1.0 - part.left_s / END_SECONDS;
            place.translation = Val2::px(0.0, part.way * part_done);
        }
    }
}

/// Enter, Space or R starts a round.
#[expect(clippy::too_many_arguments, reason = "a key must not start a round behind a panel")]
pub(crate) fn start_with_keys(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    keyboard: Res<InputFocusVisible>,
    mut screens: ResMut<Screens>,
    mut open: ResMut<OpenFor>,
    mut scene: SceneChange,
    mut actions: MessageWriter<UiAction>,
) {
    if screens.place() != Place::Rush {
        *open = OpenFor(0.0);
        return;
    }
    let was_ready = open.is_ready();
    open.0 += time.delta_secs().min(0.1);
    // Enter on a button is for that button.
    let on_button = keyboard.0 && focus.get().is_some();
    let start = keys.just_pressed(KeyCode::KeyR)
        || !on_button
            && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]);
    if start && was_ready && screens.panels().is_empty() {
        scene.start_rush(&mut screens, &mut actions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_numbers_have_groups() {
        let shown = [0, 999, 1_000, 12_500, 1_234_567].map(grouped);
        assert_eq!(shown, ["0", "999", "1,000", "12,500", "1,234,567"]);
    }

    #[test]
    fn the_clock_shows_0_only_at_the_end() {
        assert_eq!([40.0, 39.2, 0.1, 0.0, -1.0].map(full_seconds), [40, 40, 1, 0, 0]);
    }

    #[test]
    fn the_row_is_red_in_the_last_seconds() {
        let weak = |s| matches!(clock_row(s), Skin::Row { weak: true, .. });
        assert!(!weak(11.0) && weak(9.0));
    }

    #[test]
    fn the_first_round_is_not_a_new_best() {
        let result = |best_before| RushResult { points: 500, best_before, ..default() };
        assert!(!result(None).is_new_best());
        assert!(result(Some(400)).is_new_best() && !result(Some(500)).is_new_best());
    }
}
