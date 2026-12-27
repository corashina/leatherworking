//! Small movements when something appears, for example the stars at the end.
//! With "Less movement" in the settings, everything is in its place at once.

use bevy::ecs::system::SystemParam;
use bevy::picking::pointer::PointerPressState;
use bevy::prelude::*;
use bevy::ui::Val2;

use crate::MouseOnUi;
use crate::cover::Cover;
use crate::screen::Screens;
use crate::screens::ScreenRoot;
use crate::settings::Settings;
use crate::skin::Skin;

/// How a new thing appears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// It becomes large, then takes its size.
    Pop,
    /// It comes down from above.
    Drop,
    /// It jumps up a little two times, because the player needs it.
    Hop,
    /// The number in the text counts from 0 to this one.
    Count(u32),
    /// The stitches of `Skin::Row` appear from left to right, until this one.
    Sew(u32),
    /// It comes from this distance, goes a little too far, and takes its place.
    Slide(Vec2),
    /// It is a little smaller at the start.
    Grow,
    /// It is smaller at the start, and goes too far like `Pop`. A click hits it from the start.
    Swell,
}

/// Add it to a new node. It goes away when the movement ends.
#[derive(Component, Clone, Copy, Debug)]
#[require(UiTransform)]
pub struct Enter {
    way: Way,
    /// Seconds. It is less than 0 before the start.
    age: f32,
}

impl Enter {
    pub fn new(way: Way, delay: f32) -> Self {
        Self { way, age: -delay }
    }

    fn seconds(self) -> f32 {
        match self.way {
            Way::Pop | Way::Swell => 0.42,
            Way::Drop => 0.24,
            Way::Hop | Way::Count(_) | Way::Sew(_) => 0.7,
            Way::Slide(_) => 0.5,
            Way::Grow => 0.34,
        }
    }
}

/// A part that moves when its screen opens. It does not move when the screen is built again with new
/// data. Add it to a node of a screen in `ScreenRoot`.
#[derive(Component, Clone, Copy, Debug)]
#[require(UiTransform)]
pub struct Arrive {
    way: Way,
    delay: f32,
}

impl Arrive {
    pub fn new(way: Way, delay: f32) -> Self {
        Self { way, delay }
    }

    /// It comes from above the window, for example a tab.
    pub fn from_above(distance: f32, delay: f32) -> Self {
        Self::new(Way::Slide(Vec2::new(0.0, -distance)), delay)
    }

    pub fn from_below(distance: f32, delay: f32) -> Self {
        Self::new(Way::Slide(Vec2::new(0.0, distance)), delay)
    }

    pub fn from_right(distance: f32, delay: f32) -> Self {
        Self::new(Way::Slide(Vec2::new(distance, 0.0)), delay)
    }
}

/// For how long each screen is open, in seconds. The loading screen does not count.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct OpenFor(Vec<(ScreenRoot, f32)>);

impl OpenFor {
    fn count(&mut self, open: &[ScreenRoot], passed: f32) {
        self.0.retain(|(root, _)| open.contains(root));
        self.0.iter_mut().for_each(|(_, age)| *age += passed);
        for root in open {
            if self.age(*root).is_none() {
                self.0.push((*root, 0.0));
            }
        }
    }

    fn age(&self, root: ScreenRoot) -> Option<f32> {
        self.0.iter().find(|(open, _)| *open == root).map(|(_, age)| *age)
    }
}

/// The time for the movements.
#[derive(SystemParam)]
pub(crate) struct Passed<'w, 's> {
    time: Res<'w, Time<Real>>,
    pointers: Query<'w, 's, &'static PointerPressState>,
    on_ui: Option<Res<'w, MouseOnUi>>,
}

impl Passed<'_, '_> {
    fn seconds(&self) -> f32 {
        // A button must not move away from the mouse during a click.
        let held = self.on_ui.as_ref().is_some_and(|on| on.0)
            && self.pointers.iter().any(PointerPressState::is_primary_pressed);
        // The first picture of a new screen can take long. The movement must still be visible.
        if held { 0.0 } else { self.time.delta_secs().min(0.05) }
    }
}

pub(crate) fn count_open(
    passed: Passed,
    screens: Res<Screens>,
    cover: Res<Cover>,
    mut open: ResMut<OpenFor>,
) {
    let roots: Vec<ScreenRoot> = std::iter::once(ScreenRoot::Place(screens.place()))
        .chain(screens.panels().iter().map(|panel| ScreenRoot::Panel(*panel)))
        .collect();
    open.count(&roots, if cover.is_on() { 0.0 } else { passed.seconds() });
}

/// Starts the movement of the new parts. A screen that is built again continues it.
pub(crate) fn arrive(
    mut commands: Commands,
    open: Res<OpenFor>,
    new: Query<(Entity, &Arrive), Added<Arrive>>,
    parents: Query<&ChildOf>,
    roots: Query<&ScreenRoot>,
) {
    for (entity, arrive) in &new {
        let root = parents.iter_ancestors(entity).find_map(|parent| roots.get(parent).ok());
        let age = root.and_then(|root| open.age(*root)).unwrap_or(0.0);
        let enter = Enter { way: arrive.way, age: age - arrive.delay };
        if enter.age < enter.seconds() {
            commands.entity(entity).insert(enter);
        }
    }
}

/// Fast at the start, slow at the end.
pub(crate) fn slow_down(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// 0 at the start, a little more than 1 near the end, then 1.
pub(crate) fn pop(t: f32) -> f32 {
    let u = t - 1.0;
    1.0 + 2.7 * u.powi(3) + 1.7 * u.powi(2)
}

/// The same, but it goes much less too far. For large parts.
fn settle(t: f32) -> f32 {
    let u = t - 1.0;
    1.0 + 2.2 * u.powi(3) + 1.2 * u.powi(2)
}

/// Two jumps from 0 to 1 and back. The second one is lower.
fn hop(t: f32) -> f32 {
    (t * std::f32::consts::TAU).sin().abs() * (1.0 - 0.6 * t)
}

type Moving<'a> =
    (Entity, &'a mut Enter, &'a mut UiTransform, Option<&'a mut Text>, Option<&'a mut Skin>);

pub(crate) fn play(
    mut commands: Commands,
    passed: Passed,
    settings: Res<Settings>,
    mut moving: Query<Moving>,
) {
    let passed = passed.seconds();
    for (entity, mut enter, mut place, text, skin) in &mut moving {
        let t = if settings.less_motion { 1.0 } else { enter.age / enter.seconds() };
        let t = t.clamp(0.0, 1.0);
        match enter.way {
            Way::Pop => place.scale = Vec2::splat(pop(t).max(0.0)),
            Way::Drop => place.translation = Val2::px(0.0, -34.0 * (1.0 - slow_down(t))),
            Way::Hop => place.translation = Val2::px(0.0, -14.0 * hop(t)),
            Way::Slide(from) => {
                let away = from * (1.0 - settle(t));
                place.translation = Val2::px(away.x, away.y);
            }
            Way::Grow => place.scale = Vec2::splat(0.84 + 0.16 * pop(t)),
            Way::Swell => place.scale = Vec2::splat(0.55 + 0.45 * pop(t)),
            Way::Count(to) => {
                if let Some(mut text) = text {
                    text.0 = ((to as f32 * slow_down(t)).round() as u32).to_string();
                }
            }
            Way::Sew(to) => {
                if let Some(mut skin) = skin
                    && let Skin::Row { all, on, weak, .. } = *skin
                {
                    let done = (to as f32 * slow_down(t)).round() as u32;
                    skin.set_if_neq(Skin::Row { all, done, on, weak });
                }
            }
        }
        if t >= 1.0 {
            commands.entity(entity).try_remove::<Enter>();
        }
        enter.age += passed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Place;

    #[test]
    fn each_movement_ends_in_its_place() {
        assert!((pop(1.0) - 1.0).abs() < 1e-6 && (slow_down(1.0) - 1.0).abs() < 1e-6);
        assert!(pop(0.0).abs() < 1e-6 && slow_down(0.0).abs() < 1e-6);
        assert!(hop(0.0).abs() < 1e-6 && hop(1.0).abs() < 1e-6 && hop(0.25) > 0.8);
        assert!(pop(0.7) > 1.0, "a star is too large for a moment");
        assert!(settle(0.0).abs() < 1e-6 && (settle(1.0) - 1.0).abs() < 1e-6);
        assert!((0..=20).all(|i| settle(i as f32 / 20.0) < 1.08), "a large part stays near");
    }

    #[test]
    fn a_screen_that_is_built_again_does_not_start_again() {
        let (levels, menu) =
            (ScreenRoot::Place(Place::Choose), ScreenRoot::Panel(crate::Panel::Menu));
        let mut open = OpenFor::default();
        open.count(&[levels], 0.02);
        assert_eq!(open.age(levels), Some(0.0));
        open.count(&[levels, menu], 0.02);
        assert_eq!((open.age(levels), open.age(menu)), (Some(0.02), Some(0.0)));
        open.count(&[levels], 0.02);
        open.count(&[levels, menu], 0.02);
        assert_eq!(open.age(menu), Some(0.0), "a panel that opens again moves again");
    }
}
