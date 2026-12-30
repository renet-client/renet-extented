//! Polyphonic mechanical switch sound playback (`re_key_sounds`).

use renet_client::input::{FLAG_PRESS, FLAG_RELEASE, FLAG_REPEAT, InputEvent};
use renet_console::Config;
use renet_engine::storage::{Storage, TYPE_ALL};
use renet_extented::{
    ExtentedConfig, KEY_SOUND_SAMPLE_COUNT, KeySoundContext, KeySoundSample, KeySoundsTracker,
    should_play_key_sound,
};
use renet_sound::{STORAGE_TYPE_ALL, Sound};

const CHN_KEYS: i32 = 6;
const BASE_VOLUME: f32 = 0.50;

const EMBEDDED_SAMPLES: [(KeySoundSample, &[u8]); KEY_SOUND_SAMPLE_COUNT] = [
    (KeySoundSample::A, include_bytes!("../../../data/audio/extented/keys/a.opus")),
    (KeySoundSample::B, include_bytes!("../../../data/audio/extented/keys/b.opus")),
    (KeySoundSample::C, include_bytes!("../../../data/audio/extented/keys/c.opus")),
    (KeySoundSample::D, include_bytes!("../../../data/audio/extented/keys/d.opus")),
    (KeySoundSample::E, include_bytes!("../../../data/audio/extented/keys/e.opus")),
    (KeySoundSample::F, include_bytes!("../../../data/audio/extented/keys/f.opus")),
    (KeySoundSample::G, include_bytes!("../../../data/audio/extented/keys/g.opus")),
    (KeySoundSample::H, include_bytes!("../../../data/audio/extented/keys/h.opus")),
    (KeySoundSample::I, include_bytes!("../../../data/audio/extented/keys/i.opus")),
    (KeySoundSample::J, include_bytes!("../../../data/audio/extented/keys/j.opus")),
    (KeySoundSample::K, include_bytes!("../../../data/audio/extented/keys/k.opus")),
    (KeySoundSample::L, include_bytes!("../../../data/audio/extented/keys/l.opus")),
    (KeySoundSample::M, include_bytes!("../../../data/audio/extented/keys/m.opus")),
    (KeySoundSample::N, include_bytes!("../../../data/audio/extented/keys/n.opus")),
    (KeySoundSample::O, include_bytes!("../../../data/audio/extented/keys/o.opus")),
    (KeySoundSample::P, include_bytes!("../../../data/audio/extented/keys/p.opus")),
    (KeySoundSample::Q, include_bytes!("../../../data/audio/extented/keys/q.opus")),
    (KeySoundSample::R, include_bytes!("../../../data/audio/extented/keys/r.opus")),
    (KeySoundSample::S, include_bytes!("../../../data/audio/extented/keys/s.opus")),
    (KeySoundSample::T, include_bytes!("../../../data/audio/extented/keys/t.opus")),
    (KeySoundSample::U, include_bytes!("../../../data/audio/extented/keys/u.opus")),
    (KeySoundSample::V, include_bytes!("../../../data/audio/extented/keys/v.opus")),
    (KeySoundSample::W, include_bytes!("../../../data/audio/extented/keys/w.opus")),
    (KeySoundSample::X, include_bytes!("../../../data/audio/extented/keys/x.opus")),
    (KeySoundSample::Y, include_bytes!("../../../data/audio/extented/keys/y.opus")),
    (KeySoundSample::Z, include_bytes!("../../../data/audio/extented/keys/z.opus")),
    (KeySoundSample::Space, include_bytes!("../../../data/audio/extented/keys/space.opus")),
    (KeySoundSample::Enter, include_bytes!("../../../data/audio/extented/keys/enter.opus")),
    (KeySoundSample::Backspace, include_bytes!("../../../data/audio/extented/keys/backspace.opus")),
    (KeySoundSample::Tab, include_bytes!("../../../data/audio/extented/keys/tab.opus")),
    (KeySoundSample::Shift, include_bytes!("../../../data/audio/extented/keys/shift.opus")),
    (KeySoundSample::Caps, include_bytes!("../../../data/audio/extented/keys/caps.opus")),
    (
        KeySoundSample::BracketLeft,
        include_bytes!("../../../data/audio/extented/keys/bracket_left.opus"),
    ),
    (
        KeySoundSample::BracketRight,
        include_bytes!("../../../data/audio/extented/keys/bracket_right.opus"),
    ),
];

/// Manages decoded key switch samples and edge-triggered polyphonic playback.
#[derive(Debug)]
pub struct KeySounds {
    samples: [i32; KEY_SOUND_SAMPLE_COUNT],
    last_channel_gain: f32,
    tracker: KeySoundsTracker,
}

impl Default for KeySounds {
    fn default() -> Self {
        Self::new()
    }
}

impl KeySounds {
    pub fn new() -> Self {
        Self {
            samples: [-1; KEY_SOUND_SAMPLE_COUNT],
            last_channel_gain: -1.0,
            tracker: KeySoundsTracker::default(),
        }
    }

    pub fn release_all(&mut self) {
        self.tracker.release_all();
    }

    fn ensure_sample(&mut self, sound: &Sound, storage: &Storage, sample: KeySoundSample) -> i32 {
        let idx = sample as usize;
        if self.samples[idx] != -1 {
            return self.samples[idx];
        }
        let rel_path = sample.rel_path();
        let mut id = -1;
        if storage.file_exists(rel_path, TYPE_ALL) {
            id = sound.load_opus(rel_path, STORAGE_TYPE_ALL);
        }
        if id == -1 {
            let bytes = EMBEDDED_SAMPLES[idx].1;
            id = sound.load_opus_from_mem(bytes, false, rel_path);
        }
        self.samples[idx] = id;
        id
    }

    /// Tracks physical key presses and plays overlapping sounds when permitted by context.
    pub fn on_input(
        &mut self,
        sound: &Sound,
        storage: &Storage,
        cfg: &Config,
        ext: &ExtentedConfig,
        ctx: KeySoundContext,
        event: &InputEvent,
    ) {
        let is_press = (event.flags & FLAG_PRESS) != 0;
        let is_release = (event.flags & FLAG_RELEASE) != 0;
        let is_repeat = (event.flags & FLAG_REPEAT) != 0;
        let Some(sample) = self
            .tracker
            .on_key_event(event.key, is_press, is_release, is_repeat)
        else {
            return;
        };

        if cfg.snd_enable == 0 || !sound.is_sound_enabled() || !should_play_key_sound(ext, ctx) {
            return;
        }

        let total_gain = (BASE_VOLUME * (ext.key_sounds_volume.clamp(10, 500) as f32 / 100.0))
            .clamp(0.05, 2.5);
        let channel_gain = total_gain.max(1.0);
        if (channel_gain - self.last_channel_gain).abs() > 0.001 {
            sound.set_channel(CHN_KEYS, channel_gain, 0.0);
            self.last_channel_gain = channel_gain;
        }
        let sample_id = self.ensure_sample(sound, storage, sample);
        if sample_id != -1 {
            let voice_vol = (total_gain / channel_gain).clamp(0.05, 1.0);
            sound.play(CHN_KEYS, sample_id, 0, voice_vol);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_embedded_key_sounds_have_opus_magic_headers() {
        for (idx, (sample, bytes)) in EMBEDDED_SAMPLES.iter().enumerate() {
            assert_eq!(*sample as usize, idx);
            assert!(
                bytes.starts_with(b"OggS"),
                "expected Ogg Opus payload for {}",
                sample.rel_path()
            );
        }
    }
}
