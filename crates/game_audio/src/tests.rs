use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::input::mouse::MouseButtonInput;
use bevy::time::TimeUpdateStrategy;
use leather_core::ecs::ContractPlugin;

use super::*;

mod items;
mod screens;

const FRAME_S: f32 = 1.0 / 64.0;

fn add_audio(app: &mut App) {
    app.add_plugins((MinimalPlugins, ContractPlugin, GameAudioPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)));
}

/// How this loop sounds now.
fn level(app: &App, sound: Sound) -> Level {
    match app.world().resource::<Loop>().0 {
        Some((now, level)) if now == sound => level,
        _ => Level { volume: 0.0, speed: 1.0 },
    }
}

struct Radio {
    app: App,
    music: MessageCursor<PlayMusic>,
}

impl Radio {
    fn new() -> Self {
        let mut app = App::new();
        add_audio(&mut app);
        app.update();
        Self { app, music: default() }
    }

    fn click(&mut self) {
        self.app.world_mut().write_message(WindowEvent::from(MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            window: Entity::PLACEHOLDER,
        }));
    }

    fn music_in(&mut self, seconds: f32) -> Vec<usize> {
        // Longer frames make this test fast.
        let frame_s = 0.2;
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(frame_s)));
        let mut pieces = Vec::new();
        for _ in 0..(seconds / frame_s) as usize {
            self.app.update();
            let messages = self.app.world().resource::<Messages<PlayMusic>>();
            pieces.extend(self.music.read(messages).map(|play| play.0));
        }
        pieces
    }
}

#[test]
fn music_waits_for_the_first_click() {
    let mut radio = Radio::new();
    assert!(radio.music_in(20.0).is_empty());
    radio.click();
    assert!(radio.music_in(3.0).is_empty());
    assert_eq!(radio.music_in(2.0).len(), 1);
}

#[test]
fn pieces_change_and_have_silence_between_them() {
    let mut radio = Radio::new();
    radio.click();
    let mut last = radio.music_in(5.0)[0];
    for _ in 0..4 {
        let mut waited_s = 0.0;
        let next = loop {
            waited_s += 1.0;
            assert!(waited_s < 300.0, "no more music");
            if let [next] = radio.music_in(1.0)[..] {
                break next;
            }
        };
        let silence_s = waited_s - PIECES[last].seconds;
        assert!((18.0..62.0).contains(&silence_s), "{silence_s}");
        assert_ne!(next, last);
        last = next;
    }
}

#[test]
fn volumes_are_safe() {
    let gains = |sound, music| {
        let v = Volumes { sound, music };
        (v.sound_gain(), v.music_gain())
    };
    assert_eq!(gains(0.0, 0.0), (0.0, 0.0));
    assert_eq!(gains(1.0, 1.0), (1.0, 1.0));
    assert_eq!(gains(0.5, 0.5), (0.25, 0.25));
    assert_eq!(gains(7.0, -1.0), (1.0, 0.0));
    assert_eq!(gains(f32::NAN, f32::INFINITY), (0.0, 0.0));
}

#[test]
fn a_strong_impact_has_a_deep_layer_and_a_note_has_a_string() {
    use leather_core::ecs::{Burst, Impact, Tier};
    let sounds = |impacts: &[Impact]| {
        let mut app = Radio::new().app;
        for impact in impacts {
            app.world_mut().write_message(*impact);
        }
        app.update();
        let mut cursor = MessageCursor::<PlaySound>::default();
        let messages = app.world().resource::<Messages<PlaySound>>();
        cursor.read(messages).map(|play| play.sound).collect::<Vec<_>>()
    };
    let new = Impact::new;
    assert!(sounds(&[new(Tier::Small)]).is_empty(), "the tool has its own sound");
    // Many in one frame are one sound.
    assert_eq!(sounds(&[new(Tier::Medium); 5]), [Sound::Thump]);
    assert_eq!(sounds(&[new(Tier::Large).burst(Burst::Gold)]), [Sound::Thump, Sound::Shine]);
    assert_eq!(sounds(&[new(Tier::Small).note(3)]), [Sound::Pluck]);
}
