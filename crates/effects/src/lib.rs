//! Makes each action of a tool strong: small pieces that fly, light, a short stop and a shake.
//!
//! `work.rs` looks at the work of the player and sends an `Impact` for each moment. `answer` draws
//! each `Impact`, also from the other crates. See `leather_core::ecs::Impact`.
//!
//! Rules:
//! - Only the picture changes. The records, `ToolPose` and the `Transform` of the camera do not, so
//!   the mouse stays exact.
//! - The picture does not shake while a tool is in work.
//! - All bits are small, and they go away in less than a second. They fly away from the next place.
//! - Many impacts in a short time become small ones.

mod bits;
mod dice;
mod draw;
mod kick;
mod shake;
mod work;

use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use game_ui::Settings;
use leather_core::ecs::{BenchCamera, BenchSet, Burst, Impact, ImpactSet, Tier, ToolPose};
use leather_render::Drawings;

use bits::{Bits, GOLD, Kind, Spray};
use kick::Kick;
use shake::Shake;

/// Needs `leather_core::ecs::ContractPlugin`, `craft::ecs::CraftPlugin` and `LeatherRenderPlugin`.
pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bits>()
            .init_resource::<Kick>()
            .init_resource::<Shake>()
            .init_resource::<Pace>()
            .add_systems(Startup, draw::spawn)
            .add_systems(
                Update,
                (
                    work::read_work.in_set(ImpactSet),
                    (answer, kick::move_tool, move_bits, draw::draw)
                        .chain()
                        .after(ImpactSet)
                        .before(BenchSet::Draw),
                ),
            )
            .add_systems(
                PostUpdate,
                shake::shake_camera
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::UpdateFrusta),
            );
    }
}

/// The time of the last strong impacts. The game can do many hits in one second for the player.
#[derive(Resource)]
struct Pace {
    now: f32,
    medium: f32,
    large: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { now: 0.0, medium: -1.0, large: -1.0 }
    }
}

impl Pace {
    /// A tier that comes too soon after the last one becomes smaller. This also keeps the large
    /// flashes below three in one second.
    fn limit(&mut self, tier: Tier) -> Tier {
        const MEDIUM_S: f32 = 0.12;
        const LARGE_S: f32 = 0.4;
        let tier = match tier {
            Tier::Large if self.now - self.large < LARGE_S => Tier::Medium,
            tier => tier,
        };
        // Two impacts of one frame are one moment: the hit, and the gold for its combo.
        let last = self.medium.max(self.large);
        let is_soon = last != self.now && self.now - last < MEDIUM_S;
        match tier {
            Tier::Large => self.large = self.now,
            Tier::Medium if is_soon => return Tier::Small,
            Tier::Medium => self.medium = self.now,
            Tier::Small => {}
        }
        tier
    }
}

fn stop_s(tier: Tier) -> f32 {
    match tier {
        Tier::Small => 0.0,
        Tier::Medium => 0.05,
        Tier::Large => 0.12,
    }
}

/// The camera, as the effects need it.
#[derive(bevy::ecs::system::SystemParam)]
struct Eye<'w, 's> {
    camera: Query<'w, 's, (&'static Transform, &'static Projection), With<BenchCamera>>,
}

impl Eye<'_, '_> {
    /// The place in the centre of the picture, on the top of the bench or in front of the wall.
    fn centre(&self) -> Vec3 {
        const FARTHEST_CM: f32 = 60.0;
        self.camera.single().map_or(Vec3::ZERO, |(eye, _)| {
            let forward = eye.forward();
            let down = -eye.translation.y / forward.y;
            let far = if down > 0.0 { down.min(FARTHEST_CM) } else { FARTHEST_CM };
            eye.translation + forward * far
        })
    }

    /// The height of the picture at a place, in cm.
    fn height_at(&self, place: Vec3) -> f32 {
        let Ok((eye, projection)) = self.camera.single() else { return 10.0 };
        let fov = if let Projection::Perspective(lens) = projection { lens.fov } else { 0.8 };
        2.0 * eye.translation.distance(place) * (fov / 2.0).tan()
    }
}

/// Draws each `Impact`. The strongest one of a frame gives the stop and the shake.
#[allow(clippy::too_many_arguments)]
fn answer(
    mut impacts: MessageReader<Impact>,
    mut pace: ResMut<Pace>,
    mut bits: ResMut<Bits>,
    mut shake: ResMut<Shake>,
    mut kick: ResMut<Kick>,
    drawings: Res<Drawings>,
    pose: Res<ToolPose>,
    settings: Option<Res<Settings>>,
    eye: Eye,
    time: Res<Time>,
) {
    pace.now += time.delta_secs();
    let mut strongest = None;
    let less_light = settings.is_some_and(|s| s.fewer_flashes);
    for impact in impacts.read() {
        let tier = pace.limit(impact.tier);
        strongest = strongest.max(Some(tier));
        let at = impact.at.filter(|at| at.is_finite()).unwrap_or_else(|| eye.centre());
        let height = eye.height_at(at);
        match impact.burst {
            Burst::None => {}
            Burst::Leather => {
                let colors = work::leather_colors(&drawings);
                let count = [5.0, 12.0, 30.0][tier as usize];
                for spray in leather(at, height, count, colors) {
                    bits.spray(spray);
                }
            }
            Burst::Gold => {
                for spray in gold(at, height, tier, less_light) {
                    bits.spray(spray);
                }
            }
        }
    }
    if let Some(tier) = strongest {
        shake.add(tier);
        kick.stop(stop_s(tier), &pose);
    }
}

/// Dust and crumbs go up from a place.
fn leather(at: Vec3, height: f32, count: f32, colors: [Vec3; 2]) -> [Spray; 2] {
    let scale = bits::scale(height);
    let base = Spray { at, colors, scale, ..Spray::new(Kind::Crumb) };
    [
        Spray { count, up: 55.0, fan: 32.0, ..base },
        Spray { kind: Kind::Puff, count: count / 4.0, up: 9.0, fan: 14.0, size: 0.5, ..base },
    ]
}

/// Sparks and a glow. The size of the light goes with the picture, so it never fills it.
fn gold(at: Vec3, height: f32, tier: Tier, less_light: bool) -> Vec<Spray> {
    let at = at + Vec3::Y * 0.1;
    let scale = bits::scale(height);
    let base = Spray { at, colors: GOLD, scale, ..Spray::new(Kind::Spark) };
    let (count, speed, glow) = match tier {
        Tier::Small => (5.0, 34.0, 0.05),
        Tier::Medium => (18.0, 58.0, 0.12),
        Tier::Large => (44.0, 90.0, 0.24),
    };
    let sparks = Spray { count, up: speed, fan: speed, life: 0.7, ..base };
    let ring =
        Spray { kind: Kind::Ring, count: 1.0, size: glow * height / scale, life: 0.4, ..base };
    let mut all = vec![sparks, ring];
    if !less_light {
        all.push(Spray { kind: Kind::Glow, life: 0.3, ..ring });
    }
    all
}

fn move_bits(mut bits: ResMut<Bits>, kick: Res<Kick>, time: Res<Time>, mut old: Local<bool>) {
    // Bits do not move during a stop.
    let is_empty = bits.is_empty();
    if !is_empty || *old {
        bits.step(if kick.is_stopped() { 0.0 } else { time.delta_secs() });
    } else {
        bits.bypass_change_detection().rest(time.delta_secs());
    }
    *old = !is_empty;
}

#[cfg(test)]
mod tests;
