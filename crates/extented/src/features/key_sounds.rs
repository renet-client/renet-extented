//! Realistic polyphonic mechanical key press sound selection and edge tracking.

use renet_console::keys::{
    KEY_A, KEY_BACKSPACE, KEY_CAPSLOCK, KEY_KP_ENTER, KEY_LALT, KEY_LCTRL, KEY_LEFTBRACKET,
    KEY_LGUI, KEY_LSHIFT, KEY_MOUSE_1, KEY_RALT, KEY_RCTRL, KEY_RETURN, KEY_RETURN2, KEY_RGUI,
    KEY_RIGHTBRACKET, KEY_RSHIFT, KEY_SPACE, KEY_TAB, KEY_Z,
};

use crate::config::ExtentedConfig;

pub const KEY_SOUND_SAMPLE_COUNT: usize = 34;
const MAX_TRACKED_KEY: usize = KEY_MOUSE_1 as usize;

/// All bundled NK Cream key sound sample identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum KeySoundSample {
    A = 0,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Space,
    Enter,
    Backspace,
    Tab,
    Shift,
    Caps,
    BracketLeft,
    BracketRight,
}

impl KeySoundSample {
    pub const ALL: [Self; KEY_SOUND_SAMPLE_COUNT] = [
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::H,
        Self::I,
        Self::J,
        Self::K,
        Self::L,
        Self::M,
        Self::N,
        Self::O,
        Self::P,
        Self::Q,
        Self::R,
        Self::S,
        Self::T,
        Self::U,
        Self::V,
        Self::W,
        Self::X,
        Self::Y,
        Self::Z,
        Self::Space,
        Self::Enter,
        Self::Backspace,
        Self::Tab,
        Self::Shift,
        Self::Caps,
        Self::BracketLeft,
        Self::BracketRight,
    ];

    /// Storage-relative path inside `data/`.
    pub const fn rel_path(self) -> &'static str {
        match self {
            Self::A => "audio/extented/keys/a.opus",
            Self::B => "audio/extented/keys/b.opus",
            Self::C => "audio/extented/keys/c.opus",
            Self::D => "audio/extented/keys/d.opus",
            Self::E => "audio/extented/keys/e.opus",
            Self::F => "audio/extented/keys/f.opus",
            Self::G => "audio/extented/keys/g.opus",
            Self::H => "audio/extented/keys/h.opus",
            Self::I => "audio/extented/keys/i.opus",
            Self::J => "audio/extented/keys/j.opus",
            Self::K => "audio/extented/keys/k.opus",
            Self::L => "audio/extented/keys/l.opus",
            Self::M => "audio/extented/keys/m.opus",
            Self::N => "audio/extented/keys/n.opus",
            Self::O => "audio/extented/keys/o.opus",
            Self::P => "audio/extented/keys/p.opus",
            Self::Q => "audio/extented/keys/q.opus",
            Self::R => "audio/extented/keys/r.opus",
            Self::S => "audio/extented/keys/s.opus",
            Self::T => "audio/extented/keys/t.opus",
            Self::U => "audio/extented/keys/u.opus",
            Self::V => "audio/extented/keys/v.opus",
            Self::W => "audio/extented/keys/w.opus",
            Self::X => "audio/extented/keys/x.opus",
            Self::Y => "audio/extented/keys/y.opus",
            Self::Z => "audio/extented/keys/z.opus",
            Self::Space => "audio/extented/keys/space.opus",
            Self::Enter => "audio/extented/keys/enter.opus",
            Self::Backspace => "audio/extented/keys/backspace.opus",
            Self::Tab => "audio/extented/keys/tab.opus",
            Self::Shift => "audio/extented/keys/shift.opus",
            Self::Caps => "audio/extented/keys/caps.opus",
            Self::BracketLeft => "audio/extented/keys/bracket_left.opus",
            Self::BracketRight => "audio/extented/keys/bracket_right.opus",
        }
    }
}

/// Active client UI/gameplay context used to filter key sound playback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeySoundContext {
    pub in_game: bool,
    pub in_menu: bool,
    pub in_chat: bool,
    pub in_console: bool,
    pub in_spec: bool,
    pub in_demo: bool,
}

/// Returns whether key sounds should play in the current context.
pub fn should_play_key_sound(cfg: &ExtentedConfig, ctx: KeySoundContext) -> bool {
    if cfg.key_sounds == 0 {
        return false;
    }
    if ctx.in_console {
        return cfg.key_sounds_in_console != 0;
    }
    if ctx.in_chat {
        return cfg.key_sounds_in_chat != 0;
    }
    if ctx.in_menu {
        return cfg.key_sounds_in_menu != 0;
    }
    if ctx.in_demo {
        return cfg.key_sounds_in_demo != 0;
    }
    if ctx.in_spec {
        return cfg.key_sounds_in_spec != 0;
    }
    if ctx.in_game {
        return cfg.key_sounds_in_game != 0;
    }
    cfg.key_sounds_in_menu != 0
}

/// Maps a physical keyboard key code to its closest NK Cream switch sample.
pub fn key_sound_sample_for_key(key: i32) -> Option<KeySoundSample> {
    if key <= 0 || key >= KEY_MOUSE_1 {
        return None;
    }
    if (KEY_A..=KEY_Z).contains(&key) {
        return Some(KeySoundSample::ALL[(key - KEY_A) as usize]);
    }
    let sample = match key {
        KEY_SPACE => KeySoundSample::Space,
        KEY_RETURN | KEY_RETURN2 | KEY_KP_ENTER => KeySoundSample::Enter,
        KEY_BACKSPACE => KeySoundSample::Backspace,
        KEY_TAB => KeySoundSample::Tab,
        KEY_LSHIFT | KEY_RSHIFT => KeySoundSample::Shift,
        KEY_CAPSLOCK | KEY_LCTRL | KEY_RCTRL | KEY_LALT | KEY_RALT | KEY_LGUI | KEY_RGUI => {
            KeySoundSample::Caps
        }
        KEY_LEFTBRACKET => KeySoundSample::BracketLeft,
        KEY_RIGHTBRACKET => KeySoundSample::BracketRight,
        other => KeySoundSample::ALL[(other as usize * 7) % 26],
    };
    Some(sample)
}

/// Tracks currently held physical keys to prevent repeat spam and preserve true overlaps.
#[derive(Clone, Debug)]
pub struct KeySoundsTracker {
    pressed: [bool; MAX_TRACKED_KEY],
}

impl Default for KeySoundsTracker {
    fn default() -> Self {
        Self {
            pressed: [false; MAX_TRACKED_KEY],
        }
    }
}

impl KeySoundsTracker {
    /// Clears all held-key tracking (e.g. on focus loss or reset).
    pub fn release_all(&mut self) {
        self.pressed.fill(false);
    }

    /// Processes a raw input event and returns a sample only on an initial physical key down.
    pub fn on_key_event(
        &mut self,
        key: i32,
        is_press: bool,
        is_release: bool,
        is_repeat: bool,
    ) -> Option<KeySoundSample> {
        if key <= 0 || key >= KEY_MOUSE_1 {
            return None;
        }
        let idx = key as usize;
        if is_release {
            self.pressed[idx] = false;
            return None;
        }
        if !is_press || is_repeat || self.pressed[idx] {
            return None;
        }
        self.pressed[idx] = true;
        key_sound_sample_for_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use renet_console::keys::{KEY_D, KEY_ESCAPE, KEY_JOYSTICK_BUTTON_0, KEY_W};

    #[test]
    fn tracker_ignores_repeats_and_supports_overlapping_keys() {
        let mut tracker = KeySoundsTracker::default();
        assert_eq!(
            tracker.on_key_event(KEY_A, true, false, false),
            Some(KeySoundSample::A)
        );
        // OS repeat or duplicate press while held does not re-trigger.
        assert_eq!(tracker.on_key_event(KEY_A, true, false, true), None);
        assert_eq!(tracker.on_key_event(KEY_A, true, false, false), None);

        // Concurrent overlapping keys still trigger cleanly while A is held.
        assert_eq!(
            tracker.on_key_event(KEY_D, true, false, false),
            Some(KeySoundSample::D)
        );
        assert_eq!(
            tracker.on_key_event(KEY_SPACE, true, false, false),
            Some(KeySoundSample::Space)
        );

        // Releasing A allows pressing A again without affecting D/Space.
        assert_eq!(tracker.on_key_event(KEY_A, false, true, false), None);
        assert_eq!(
            tracker.on_key_event(KEY_A, true, false, false),
            Some(KeySoundSample::A)
        );

        tracker.release_all();
        assert_eq!(
            tracker.on_key_event(KEY_W, true, false, false),
            Some(KeySoundSample::W)
        );
    }

    #[test]
    fn non_keyboard_events_are_ignored_and_special_keys_map_cleanly() {
        let mut tracker = KeySoundsTracker::default();
        assert_eq!(tracker.on_key_event(KEY_MOUSE_1, true, false, false), None);
        assert_eq!(
            tracker.on_key_event(KEY_JOYSTICK_BUTTON_0, true, false, false),
            None
        );
        assert_eq!(
            key_sound_sample_for_key(KEY_LEFTBRACKET),
            Some(KeySoundSample::BracketLeft)
        );
        assert!(key_sound_sample_for_key(KEY_ESCAPE).is_some());
    }

    #[test]
    fn context_filtering_respects_overlays_and_modes() {
        let mut cfg = ExtentedConfig::default();
        cfg.key_sounds = 1;
        cfg.key_sounds_in_menu = 0;
        cfg.key_sounds_in_chat = 0;
        cfg.key_sounds_in_spec = 0;
        cfg.key_sounds_in_demo = 0;
        cfg.key_sounds_in_console = 0;

        assert!(should_play_key_sound(
            &cfg,
            KeySoundContext {
                in_game: true,
                ..Default::default()
            }
        ));
        assert!(!should_play_key_sound(
            &cfg,
            KeySoundContext {
                in_game: true,
                in_chat: true,
                ..Default::default()
            }
        ));
        assert!(!should_play_key_sound(
            &cfg,
            KeySoundContext {
                in_game: true,
                in_menu: true,
                ..Default::default()
            }
        ));
        assert!(!should_play_key_sound(
            &cfg,
            KeySoundContext {
                in_game: true,
                in_spec: true,
                ..Default::default()
            }
        ));
        assert!(!should_play_key_sound(
            &cfg,
            KeySoundContext {
                in_demo: true,
                ..Default::default()
            }
        ));
        assert!(!should_play_key_sound(
            &cfg,
            KeySoundContext {
                in_console: true,
                ..Default::default()
            }
        ));
    }
}
