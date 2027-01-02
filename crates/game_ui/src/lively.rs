//! Buttons that move like a thing with a spring below it, and the gold light around them.
//! All buttons of `widgets` do this. With "Less movement" in the settings, they stay in place.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::Button;

use crate::enter::Enter;
use crate::settings::Settings;
use crate::theme::GOLD;
use crate::widgets::{ButtonLook, FocusKey};

/// How strong the spring pulls back, and how fast it becomes quiet.
const PULL: f32 = 520.0;
const FRICTION: f32 = 21.0;
/// A slow frame has more than one step of the spring.
const STEP: f32 = 1.0 / 120.0;
const SLOWEST: f32 = 0.05;
/// The light of a button that calls becomes stronger and weaker in this time.
const CALL_SECONDS: f32 = 1.9;

/// A slow gold light calls the player to this button. Use it for one button on a screen.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Calls;

/// The movement of one button. The scale is `1 + grown / width`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spring {
    /// How much wider the button is, in px.
    grown: f32,
    speed: f32,
    /// The strength of the gold light, 0 to 1.
    light: f32,
}

impl Spring {
    fn step(&mut self, wanted: f32, light: f32, seconds: f32) {
        let mut left = seconds.min(SLOWEST);
        while left > 0.0 {
            let part = left.min(STEP);
            self.speed += ((wanted - self.grown) * PULL - self.speed * FRICTION) * part;
            self.grown += self.speed * part;
            left -= part;
        }
        self.light += (light - self.light) * (1.0 - (-14.0 * seconds).exp());
        // At rest, nothing changes, so nothing is drawn again.
        if (wanted - self.grown).abs() < 0.02 && self.speed.abs() < 0.3 {
            (self.grown, self.speed) = (wanted, 0.0);
        }
        if (light - self.light).abs() < 0.004 {
            self.light = light;
        }
    }
}

/// How much wider a button becomes below the mouse, in px. A button in a row with a seam moves less.
fn growth(look: ButtonLook) -> f32 {
    match look {
        ButtonLook::Main => 14.0,
        ButtonLook::Patch | ButtonLook::Clear => 11.0,
        ButtonLook::Normal | ButtonLook::Chosen => 8.0,
        ButtonLook::Card => 6.0,
        ButtonLook::Pocket | ButtonLook::InHand | ButtonLook::Hole => 3.0,
    }
}

type Moving<'a> = (
    Entity,
    &'a ButtonLook,
    &'a FocusKey,
    &'a ComputedNode,
    (&'a Hovered, Has<Pressed>, Has<InteractionDisabled>, Has<Calls>),
    Option<&'a mut Spring>,
    &'a mut UiTransform,
    Option<&'a mut BoxShadow>,
);

/// The state of the button before the screen was built again, for the same button of the new one.
#[derive(Default)]
pub(crate) struct Kept(Vec<(FocusKey, Spring)>);

pub(crate) fn move_buttons(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut kept: Local<Kept>,
    mut buttons: Query<Moving, (With<Button>, Without<Enter>)>,
) {
    let seconds = time.delta_secs();
    let call = 0.5 - 0.5 * (time.elapsed_secs() / CALL_SECONDS * std::f32::consts::TAU).cos();
    let mut moving = Vec::new();
    for (entity, look, key, node, state, spring, mut place, shadow) in &mut buttons {
        let (hovered, is_pressed, is_off, calls) = state;
        let is_on = hovered.get() && !is_off;
        let wanted = match (is_on, is_pressed) {
            _ if settings.less_motion => 0.0,
            // From the large size of the mouse, this is a clear step down. The edge stays below the
            // mouse, so the click is not lost.
            (true, true) => 0.0,
            (true, false) => growth(*look),
            (false, _) => 0.0,
        };
        let called = if settings.less_motion { 0.6 } else { 0.25 + 0.75 * call };
        let light = match (is_on, calls && !is_off) {
            (true, _) => 1.0,
            (false, true) => 0.75 * called,
            (false, false) => 0.0,
        };
        let is_new = spring.is_none();
        let old = match &spring {
            Some(spring) => **spring,
            None => kept.0.iter().find(|(k, _)| k == key).map_or(default(), |(_, s)| *s),
        };
        let mut now = old;
        now.step(wanted, light, seconds);
        if now != default() {
            moving.push((key.clone(), now));
        }
        if is_new {
            commands.entity(entity).insert(now);
        } else if let Some(mut spring) = spring {
            spring.set_if_neq(now);
        }
        if now == old && !is_new {
            continue;
        }
        let width = (node.size().max_element() * node.inverse_scale_factor).max(40.0);
        let scale = Vec2::splat(1.0 + now.grown / width);
        if place.scale != scale {
            place.scale = scale;
        }
        if let Some(mut shadow) = shadow
            && let Some(halo) = shadow.0.last_mut()
        {
            *halo = halo_style(now.light);
        }
    }
    kept.0 = moving;
}

/// The light around a button. It is the last shadow of each button, so it lies below the others.
pub(crate) fn halo_style(light: f32) -> ShadowStyle {
    ShadowStyle {
        color: GOLD.with_alpha(0.62 * light),
        x_offset: px(0),
        y_offset: px(0),
        spread_radius: px(1.0 + 4.0 * light),
        blur_radius: px(9.0 + 9.0 * light),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(spring: &mut Spring, wanted: f32, frames: usize, seconds: f32) -> f32 {
        let mut most = 0.0_f32;
        for _ in 0..frames {
            spring.step(wanted, 0.0, seconds);
            most = most.max(spring.grown);
        }
        most
    }

    #[test]
    fn a_button_goes_a_little_too_far_and_then_rests() {
        for seconds in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 20.0] {
            let mut spring = Spring::default();
            let most = after(&mut spring, 10.0, (1.5 / seconds) as usize, seconds);
            assert!((10.3..14.0).contains(&most), "{seconds}: {most}");
            assert_eq!((spring.grown, spring.speed), (10.0, 0.0), "{seconds}");
        }
    }

    #[test]
    fn a_very_slow_frame_does_not_break_the_spring() {
        let mut spring = Spring::default();
        let most = after(&mut spring, 10.0, 60, 2.0);
        assert!(most < 14.0 && (spring.grown - 10.0).abs() < 0.1);
    }

    #[test]
    fn a_press_goes_down_from_the_size_below_the_mouse() {
        let mut spring = Spring { grown: 10.0, ..default() };
        let (mut least, mut frames) = (10.0_f32, 0);
        while frames < 200 {
            spring.step(0.0, 0.0, 1.0 / 120.0);
            least = least.min(spring.grown);
            frames += 1;
        }
        // The mouse is at the edge of the button at most. It must stay on it.
        assert!(least > -4.0 && spring.grown == 0.0, "{least}");
    }
}
