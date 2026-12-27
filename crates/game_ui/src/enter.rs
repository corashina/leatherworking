//! Small movements when something appears, for example the stars at the end.
//! With "Less movement" in the settings, everything is in its place at once.

use bevy::prelude::*;
use bevy::ui::Val2;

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
            Way::Pop => 0.42,
            Way::Drop => 0.24,
            Way::Hop | Way::Count(_) | Way::Sew(_) => 0.7,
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

/// Two jumps from 0 to 1 and back. The second one is lower.
fn hop(t: f32) -> f32 {
    (t * std::f32::consts::TAU).sin().abs() * (1.0 - 0.6 * t)
}

type Moving<'a> =
    (Entity, &'a mut Enter, &'a mut UiTransform, Option<&'a mut Text>, Option<&'a mut Skin>);

pub(crate) fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut moving: Query<Moving>,
) {
    // The first picture of a new screen can take long. The movement must still be visible.
    let passed = time.delta_secs().min(0.05);
    for (entity, mut enter, mut place, text, skin) in &mut moving {
        let t = if settings.less_motion { 1.0 } else { enter.age / enter.seconds() };
        let t = t.clamp(0.0, 1.0);
        match enter.way {
            Way::Pop => place.scale = Vec2::splat(pop(t).max(0.0)),
            Way::Drop => place.translation = Val2::px(0.0, -34.0 * (1.0 - slow_down(t))),
            Way::Hop => place.translation = Val2::px(0.0, -14.0 * hop(t)),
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

    #[test]
    fn each_movement_ends_in_its_place() {
        assert!((pop(1.0) - 1.0).abs() < 1e-6 && (slow_down(1.0) - 1.0).abs() < 1e-6);
        assert!(pop(0.0).abs() < 1e-6 && slow_down(0.0).abs() < 1e-6);
        assert!(hop(0.0).abs() < 1e-6 && hop(1.0).abs() < 1e-6 && hop(0.25) > 0.8);
        assert!(pop(0.7) > 1.0, "a star is too large for a moment");
    }
}
