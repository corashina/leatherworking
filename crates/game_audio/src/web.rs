//! Plays the sounds with the Web Audio system of the browser.

use std::cell::RefCell;
use std::rc::Rc;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioScheduledSourceNode, Blob,
    BlobPropertyBag, GainNode, HtmlAudioElement, OfflineAudioContext, Url,
};

use crate::music::Quiet;
use crate::pick::Pick;
use crate::{AudioSystems, Level, Loop, PIECES, PlayMusic, PlaySound, Sound, Started, Volumes};

/// The files have this rate. Loops have no gap only when the browser does not change it.
const RATE_HZ: f32 = 48_000.0;
/// Fade times of a loop.
const FADE_IN_S: f64 = 0.03;
const FADE_OUT_S: f64 = 0.08;
/// A loop stops when no frame comes for this time, for example in a hidden tab.
const NO_FRAME_S: f64 = 0.3;

pub struct WebAudioPlugin;

impl Plugin for WebAudioPlugin {
    fn build(&self, app: &mut App) {
        let buffers = Buffers::default();
        if let Err(error) = decode_all(&buffers) {
            warn!("The browser cannot read the sounds: {error:?}");
        }
        app.insert_non_send(Speaker {
            buffers,
            desk: None,
            loops: HashMap::default(),
            music: None,
        })
        .add_systems(
            Update,
            (open, play_sounds, play_loops, play_music, set_volumes).chain().after(AudioSystems),
        );
    }
}

type Buffers = Rc<RefCell<HashMap<(Sound, usize), AudioBuffer>>>;

/// The sound output. It opens after the first click, because the browser permits no sound before that.
struct Desk {
    context: AudioContext,
    sounds: GainNode,
}

struct Voice {
    source: AudioBufferSourceNode,
    gain: GainNode,
}

struct Music {
    player: HtmlAudioElement,
    address: String,
}

struct Speaker {
    buffers: Buffers,
    desk: Option<Desk>,
    loops: HashMap<Sound, Voice>,
    music: Option<Music>,
}

/// Decodes all tool sounds in the background. This does not need a click.
fn decode_all(buffers: &Buffers) -> Result<(), JsValue> {
    let context =
        OfflineAudioContext::new_with_number_of_channels_and_length_and_sample_rate(1, 1, RATE_HZ)?;
    for &sound in Sound::ALL {
        for (file, bytes) in sound.files().iter().enumerate() {
            let bytes = js_sys::Uint8Array::from(*bytes).buffer();
            let decoded = context.decode_audio_data(&bytes)?;
            let buffers = buffers.clone();
            spawn_local(async move {
                match JsFuture::from(decoded).await {
                    Ok(buffer) => {
                        buffers.borrow_mut().insert((sound, file), buffer.unchecked_into());
                    }
                    Err(error) => warn!("The browser cannot read {sound:?} {file}: {error:?}"),
                }
            });
        }
    }
    Ok(())
}

fn open(started: Res<Started>, mut speaker: NonSendMut<Speaker>) {
    if started.0 && started.is_changed() {
        match Desk::new() {
            Ok(desk) => speaker.desk = Some(desk),
            Err(error) => warn!("The browser cannot play sound: {error:?}"),
        }
    }
}

impl Desk {
    fn new() -> Result<Self, JsValue> {
        let options = web_sys::AudioContextOptions::new();
        options.set_sample_rate(RATE_HZ);
        let context = AudioContext::new_with_context_options(&options)?;
        let sounds = context.create_gain()?;
        sounds.connect_with_audio_node(&context.destination())?;
        Ok(Self { context, sounds })
    }

    fn source(&self, buffer: &AudioBuffer) -> Result<AudioBufferSourceNode, JsValue> {
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(buffer));
        Ok(source)
    }

    fn play(&self, buffer: &AudioBuffer, play: &PlaySound) -> Result<(), JsValue> {
        let source = self.source(buffer)?;
        source.playback_rate().set_value(play.speed);
        if play.volume == 1.0 {
            source.connect_with_audio_node(&self.sounds)?;
        } else {
            let gain = self.context.create_gain()?;
            gain.gain().set_value(play.volume);
            source.connect_with_audio_node(&gain)?.connect_with_audio_node(&self.sounds)?;
        }
        source.start_with_when(self.context.current_time() + f64::from(play.delay_s))
    }

    /// Starts a silent loop at a random place.
    fn start_loop(&self, buffer: &AudioBuffer, part: f32) -> Result<Voice, JsValue> {
        let source = self.source(buffer)?;
        source.set_loop(true);
        let gain = self.context.create_gain()?;
        gain.gain().set_value(0.0);
        source.connect_with_audio_node(&gain)?.connect_with_audio_node(&self.sounds)?;
        source.start_with_when_and_grain_offset(0.0, buffer.duration() * f64::from(part))?;
        Ok(Voice { source, gain })
    }
}

impl Voice {
    fn set(&self, level: Level, now: f64) -> Result<(), JsValue> {
        // The browser needs about 3 of these times to come near to the new value.
        let gain = self.gain.gain();
        gain.cancel_scheduled_values(now)?;
        gain.set_target_at_time(level.volume, now, FADE_IN_S / 3.0)?;
        gain.set_target_at_time(0.0, now + NO_FRAME_S, FADE_OUT_S / 3.0)?;
        self.source.playback_rate().set_target_at_time(level.speed, now, FADE_IN_S)?;
        Ok(())
    }

    fn stop(self, now: f64) -> Result<(), JsValue> {
        let gain = self.gain.gain();
        gain.cancel_scheduled_values(now)?;
        gain.set_target_at_time(0.0, now, FADE_OUT_S / 3.0)?;
        let source: &AudioScheduledSourceNode = &self.source;
        source.stop_with_when(now + 4.0 * FADE_OUT_S)
    }
}

fn play_sounds(mut plays: MessageReader<PlaySound>, speaker: NonSend<Speaker>) {
    let Some(desk) = &speaker.desk else {
        plays.clear();
        return;
    };
    let buffers = speaker.buffers.borrow();
    for play in plays.read() {
        // Without a buffer, the browser did not decode the file yet.
        if let Some(buffer) = buffers.get(&(play.sound, play.file))
            && let Err(error) = desk.play(buffer, play)
        {
            warn!("Cannot play {:?}: {error:?}", play.sound);
        }
    }
}

fn play_loops(current: Res<Loop>, mut pick: ResMut<Pick>, mut speaker: NonSendMut<Speaker>) {
    let Speaker { buffers, desk: Some(desk), loops: voices, .. } = &mut *speaker else { return };
    let now = desk.context.current_time();
    let mut result = Ok(());
    let sound = current.0.map(|(sound, _)| sound);
    for (_, voice) in voices.extract_if(|other, _| Some(*other) != sound) {
        result = result.and(voice.stop(now));
    }
    if let Some((sound, level)) = current.0 {
        if let Some(voice) = voices.get(&sound) {
            result = result.and(voice.set(level, now));
        } else if let Some(buffer) = buffers.borrow().get(&(sound, pick.file(sound))) {
            result = result.and(desk.start_loop(buffer, pick.part()).and_then(|voice| {
                voice.set(level, now)?;
                voices.insert(sound, voice);
                Ok(())
            }));
        }
    }
    if let Err(error) = result {
        warn_once!("Cannot play {:?}: {error:?}", current.0);
    }
}

/// The browser decodes the music in small parts, so a piece does not fill the memory.
fn play_music(
    mut plays: MessageReader<PlayMusic>,
    volumes: Res<Volumes>,
    quiet: Res<Quiet>,
    mut speaker: NonSendMut<Speaker>,
) {
    for PlayMusic(piece) in plays.read() {
        if let Some(old) = speaker.music.take() {
            let _ = old.player.pause();
            let _ = Url::revoke_object_url(&old.address);
        }
        match start_music(PIECES[*piece].file, volumes.music_gain() * quiet.part) {
            Ok(music) => speaker.music = Some(music),
            Err(error) => warn!("Cannot play the music: {error:?}"),
        }
    }
}

fn start_music(file: &[u8], gain: f32) -> Result<Music, JsValue> {
    let options = BlobPropertyBag::new();
    options.set_type("audio/ogg");
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(file));
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let address = Url::create_object_url_with_blob(&blob)?;
    let player = HtmlAudioElement::new_with_src(&address)?;
    player.set_volume(gain.into());
    let playing = player.play()?;
    spawn_local(async move {
        if let Err(error) = JsFuture::from(playing).await {
            warn!("Cannot play the music: {error:?}");
        }
    });
    Ok(Music { player, address })
}

fn set_volumes(
    volumes: Res<Volumes>,
    quiet: Res<Quiet>,
    speaker: NonSend<Speaker>,
    mut before: Local<Option<(Volumes, f32)>>,
) {
    let Some(desk) = &speaker.desk else { return };
    let now = Some((*volumes, quiet.part));
    if *before == now {
        return;
    }
    *before = now;
    desk.sounds.gain().set_value(volumes.sound_gain());
    if let Some(music) = &speaker.music {
        music.player.set_volume((volumes.music_gain() * quiet.part).into());
    }
}
