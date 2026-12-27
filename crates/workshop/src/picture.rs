//! The last touch of the picture: bright things glow, the colours are stronger, and the border is a
//! little darker, so the eye stays on the work.
//!
//! The setting `glow` stops all of this. Then the picture needs less time from the graphics card.

use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use game_ui::Settings;
use leather_core::ecs::BenchCamera;

/// The glow starts at this light. White paper in the sun is less than this, and a point of light on
/// brass is more.
const BRIGHT: f32 = 0.8;

fn glow() -> Bloom {
    Bloom {
        intensity: 0.22,
        low_frequency_boost: 0.6,
        low_frequency_boost_curvature: 0.9,
        high_pass_frequency: 0.9,
        prefilter: BloomPrefilter { threshold: BRIGHT, threshold_softness: 0.5 },
        composite_mode: BloomCompositeMode::Additive,
        ..default()
    }
}

fn dark_border() -> Vignette {
    Vignette {
        intensity: 0.62,
        radius: 1.02,
        smoothness: 1.1,
        color: Color::srgb(0.045, 0.018, 0.010),
        ..default()
    }
}

/// Warm light, a little violet in the shadows, and more colour in all parts.
fn colors() -> ColorGrading {
    ColorGrading {
        global: ColorGradingGlobal {
            exposure: 0.1,
            post_saturation: 1.12,
            ..default()
        },
        shadows: ColorGradingSection { saturation: 1.05, ..default() },
        midtones: ColorGradingSection { saturation: 1.05, ..default() },
        highlights: ColorGradingSection::default(),
    }
}

pub(crate) fn finish(
    mut commands: Commands,
    settings: Option<Res<Settings>>,
    cameras: Query<(Entity, Has<Bloom>), With<BenchCamera>>,
) {
    let wanted = settings.is_none_or(|settings| settings.glow);
    for (camera, has) in &cameras {
        match (wanted, has) {
            (true, false) => {
                commands.entity(camera).insert((glow(), dark_border(), colors()));
            }
            (false, true) => {
                commands
                    .entity(camera)
                    .remove::<(Bloom, Vignette)>()
                    .insert(ColorGrading::default());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_stops_the_glow() {
        let mut app = App::new();
        app.insert_resource(Settings::default()).add_systems(Update, finish);
        let camera = app.world_mut().spawn(BenchCamera).id();
        app.update();
        let lit = app.world().entity(camera);
        assert!(lit.contains::<Bloom>() && lit.contains::<Vignette>());
        app.world_mut().resource_mut::<Settings>().glow = false;
        app.update();
        let camera = app.world().entity(camera);
        assert!(!camera.contains::<Bloom>() && !camera.contains::<Vignette>());
        assert_eq!(camera.get::<ColorGrading>().unwrap().global.post_saturation, 1.0);
    }
}
