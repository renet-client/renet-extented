//! Classic keyboard and mouse keystrokes HUD overlay (adapted from BestClient).

use renet_console::keys::{
    KEY_A, KEY_D, KEY_E, KEY_F, KEY_LCTRL, KEY_LSHIFT, KEY_MOUSE_1, KEY_Q, KEY_R, KEY_RCTRL,
    KEY_RSHIFT, KEY_S, KEY_SPACE, KEY_TAB, KEY_W,
};
use renet_game::gamecore::HOOK_IDLE;
use renet_protocol::game::{NetObjCharacter, NetObjPlayerInput};

use crate::config::ExtentedConfig;

pub const KEYSTROKES_ATLAS_SCALE: f32 = 0.14;
pub const KEYSTROKES_WHEEL_HIGHLIGHT_MS: i64 = 150;
const KEYSTROKES_PRESSED_TEXTURE_SPACE: i32 = 3;
const KEYSTROKES_KEYBOARD_ATLAS_WIDTH: i32 = 1725;
const KEYSTROKES_KEYBOARD_ATLAS_HEIGHT: i32 = 1050;
const KEYSTROKES_MOUSE_ATLAS_WIDTH: i32 = 715;
const KEYSTROKES_MOUSE_ATLAS_HEIGHT: i32 = 353;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputKind {
    None,
    Key,
    MouseButton,
    Wheel,
    MouseMove,
}

#[derive(Clone, Copy, Debug)]
struct OverlayElement {
    kind: InputKind,
    key_primary: i32,
    key_secondary: i32,
    mouse_button: i32,
    wheel_dir: i32,
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    pos_x: i32,
    pos_y: i32,
    mouse_type: i32,
    mouse_radius: i32,
    active_only: bool,
}

const fn key_el(
    primary: i32,
    secondary: i32,
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    pos_x: i32,
    pos_y: i32,
) -> OverlayElement {
    OverlayElement {
        kind: InputKind::Key,
        key_primary: primary,
        key_secondary: secondary,
        mouse_button: 0,
        wheel_dir: 0,
        map_x,
        map_y,
        map_w,
        map_h,
        pos_x,
        pos_y,
        mouse_type: 0,
        mouse_radius: 0,
        active_only: false,
    }
}

const fn static_el(
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    pos_x: i32,
    pos_y: i32,
) -> OverlayElement {
    OverlayElement {
        kind: InputKind::None,
        key_primary: 0,
        key_secondary: 0,
        mouse_button: 0,
        wheel_dir: 0,
        map_x,
        map_y,
        map_w,
        map_h,
        pos_x,
        pos_y,
        mouse_type: 0,
        mouse_radius: 0,
        active_only: false,
    }
}

const fn mouse_btn_el(
    button: i32,
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    pos_x: i32,
    pos_y: i32,
) -> OverlayElement {
    OverlayElement {
        kind: InputKind::MouseButton,
        key_primary: 0,
        key_secondary: 0,
        mouse_button: button,
        wheel_dir: 0,
        map_x,
        map_y,
        map_w,
        map_h,
        pos_x,
        pos_y,
        mouse_type: 0,
        mouse_radius: 0,
        active_only: true,
    }
}

const fn wheel_el(
    wheel_dir: i32,
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    pos_x: i32,
    pos_y: i32,
) -> OverlayElement {
    OverlayElement {
        kind: InputKind::Wheel,
        key_primary: 0,
        key_secondary: 0,
        mouse_button: 0,
        wheel_dir,
        map_x,
        map_y,
        map_w,
        map_h,
        pos_x,
        pos_y,
        mouse_type: 0,
        mouse_radius: 0,
        active_only: true,
    }
}

const fn mouse_move_el(
    mouse_type: i32,
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    pos_x: i32,
    pos_y: i32,
    radius: i32,
) -> OverlayElement {
    OverlayElement {
        kind: InputKind::MouseMove,
        key_primary: 0,
        key_secondary: 0,
        mouse_button: 0,
        wheel_dir: 0,
        map_x,
        map_y,
        map_w,
        map_h,
        pos_x,
        pos_y,
        mouse_type,
        mouse_radius: radius,
        active_only: false,
    }
}

const KEYBOARD_MINIMAL: &[OverlayElement] = &[
    key_el(KEY_Q, 0, 1, 1, 157, 128, 137, 0),
    key_el(KEY_W, 0, 161, 1, 157, 128, 274, 0),
    key_el(KEY_E, 0, 321, 1, 157, 128, 411, 0),
    key_el(KEY_LSHIFT, KEY_RSHIFT, 481, 1, 157, 128, 0, 133),
    key_el(KEY_A, 0, 641, 1, 157, 128, 137, 133),
    key_el(KEY_S, 0, 801, 1, 157, 128, 274, 133),
    key_el(KEY_D, 0, 961, 1, 157, 128, 411, 133),
    key_el(KEY_LCTRL, KEY_RCTRL, 1121, 1, 157, 128, 0, 266),
    key_el(KEY_SPACE, 0, 1301, 1, 421, 128, 137, 266),
];

const KEYBOARD_FULL: &[OverlayElement] = &[
    key_el(KEY_Q, 0, 1, 1, 157, 128, 137, 0),
    key_el(KEY_W, 0, 161, 1, 157, 128, 274, 0),
    key_el(KEY_E, 0, 321, 1, 157, 128, 411, 0),
    key_el(KEY_TAB, 0, 1, 263, 157, 128, 0, 0),
    key_el(KEY_LSHIFT, KEY_RSHIFT, 481, 1, 157, 128, 0, 133),
    key_el(KEY_A, 0, 641, 1, 157, 128, 137, 133),
    key_el(KEY_S, 0, 801, 1, 157, 128, 274, 133),
    key_el(KEY_D, 0, 961, 1, 157, 128, 411, 133),
    key_el(KEY_R, 0, 161, 263, 157, 128, 548, 0),
    key_el(KEY_F, 0, 321, 263, 157, 128, 548, 133),
    key_el(KEY_LCTRL, KEY_RCTRL, 1121, 1, 157, 128, 0, 266),
    key_el(KEY_SPACE, 0, 1301, 1, 421, 128, 137, 266),
];

const KEYBOARD_MICRO: &[OverlayElement] = &[
    key_el(KEY_A, 0, 641, 1, 157, 128, 30, 0),
    key_el(KEY_S, 0, 801, 1, 157, 128, 167, 0),
    key_el(KEY_D, 0, 961, 1, 157, 128, 304, 0),
    key_el(KEY_SPACE, 0, 1301, 1, 421, 128, 5, 133),
];

const MOUSE_ARROW: &[OverlayElement] = &[
    static_el(328, 1, 283, 242, 2, 179),
    static_el(1, 1, 139, 174, 2, 0),
    static_el(143, 1, 139, 174, 146, 0),
    static_el(285, 246, 48, 95, 117, 79),
    static_el(285, 1, 40, 62, 0, 210),
    static_el(284, 1, 41, 62, 11, 273),
    mouse_move_el(1, 614, 1, 100, 100, 95, 238, 50),
    mouse_btn_el(1, 1, 178, 139, 174, 2, 0),
    mouse_btn_el(2, 143, 178, 139, 174, 146, 0),
    mouse_btn_el(3, 336, 246, 48, 95, 117, 79),
    wheel_el(1, 387, 246, 48, 95, 117, 79),
    wheel_el(2, 438, 246, 48, 95, 117, 79),
    mouse_btn_el(5, 285, 66, 40, 62, 0, 210),
    mouse_btn_el(4, 285, 66, 40, 62, 11, 273),
];

const MOUSE_DOT: &[OverlayElement] = &[
    static_el(328, 1, 283, 242, 1, 179),
    static_el(1, 1, 139, 174, 2, 0),
    static_el(143, 1, 139, 174, 146, 0),
    static_el(285, 246, 48, 95, 117, 79),
    static_el(285, 1, 40, 62, 0, 210),
    static_el(284, 1, 41, 62, 11, 273),
    static_el(493, 245, 100, 100, 91, 245),
    mouse_move_el(0, 614, 207, 20, 20, 132, 284, 50),
    mouse_btn_el(1, 1, 178, 139, 174, 2, 0),
    mouse_btn_el(2, 143, 178, 139, 174, 146, 0),
    mouse_btn_el(3, 336, 246, 48, 95, 117, 79),
    wheel_el(1, 387, 246, 48, 95, 117, 79),
    wheel_el(2, 438, 246, 48, 95, 117, 79),
    mouse_btn_el(5, 285, 66, 40, 62, 0, 210),
    mouse_btn_el(4, 285, 66, 40, 62, 11, 273),
];

const MOUSE_PLAIN: &[OverlayElement] = &[
    static_el(328, 1, 283, 242, 2, 179),
    static_el(1, 1, 139, 174, 2, 0),
    static_el(143, 1, 139, 174, 146, 0),
    static_el(285, 246, 48, 95, 117, 79),
    static_el(285, 1, 40, 62, 0, 210),
    static_el(284, 1, 41, 62, 11, 273),
    mouse_btn_el(1, 1, 178, 139, 174, 2, 0),
    mouse_btn_el(2, 143, 178, 139, 174, 146, 0),
    mouse_btn_el(3, 336, 246, 48, 95, 117, 79),
    wheel_el(1, 387, 246, 48, 95, 117, 79),
    wheel_el(2, 438, 246, 48, 95, 117, 79),
    mouse_btn_el(5, 285, 66, 40, 62, 0, 210),
    mouse_btn_el(4, 285, 66, 40, 62, 11, 273),
];

#[derive(Clone, Copy)]
struct OverlayPreset {
    width: i32,
    height: i32,
    pressed_offset_y: i32,
    atlas_w: i32,
    atlas_h: i32,
    elements: &'static [OverlayElement],
}

const KEYBOARD_PRESETS: [OverlayPreset; 3] = [
    OverlayPreset {
        width: 568,
        height: 394,
        pressed_offset_y: 130,
        atlas_w: KEYSTROKES_KEYBOARD_ATLAS_WIDTH,
        atlas_h: KEYSTROKES_KEYBOARD_ATLAS_HEIGHT,
        elements: KEYBOARD_MINIMAL,
    },
    OverlayPreset {
        width: 705,
        height: 394,
        pressed_offset_y: 130,
        atlas_w: KEYSTROKES_KEYBOARD_ATLAS_WIDTH,
        atlas_h: KEYSTROKES_KEYBOARD_ATLAS_HEIGHT,
        elements: KEYBOARD_FULL,
    },
    OverlayPreset {
        width: 461,
        height: 261,
        pressed_offset_y: 130,
        atlas_w: KEYSTROKES_KEYBOARD_ATLAS_WIDTH,
        atlas_h: KEYSTROKES_KEYBOARD_ATLAS_HEIGHT,
        elements: KEYBOARD_MICRO,
    },
];

const MOUSE_PRESETS: [OverlayPreset; 3] = [
    OverlayPreset {
        width: 285,
        height: 421,
        pressed_offset_y: 0,
        atlas_w: KEYSTROKES_MOUSE_ATLAS_WIDTH,
        atlas_h: KEYSTROKES_MOUSE_ATLAS_HEIGHT,
        elements: MOUSE_ARROW,
    },
    OverlayPreset {
        width: 285,
        height: 421,
        pressed_offset_y: 0,
        atlas_w: KEYSTROKES_MOUSE_ATLAS_WIDTH,
        atlas_h: KEYSTROKES_MOUSE_ATLAS_HEIGHT,
        elements: MOUSE_DOT,
    },
    OverlayPreset {
        width: 285,
        height: 421,
        pressed_offset_y: 0,
        atlas_w: KEYSTROKES_MOUSE_ATLAS_WIDTH,
        atlas_h: KEYSTROKES_MOUSE_ATLAS_HEIGHT,
        elements: MOUSE_PLAIN,
    },
];

/// Single sprite quad computed for classic keystrokes rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeystrokeSprite {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rotation: f32,
}

/// Snapshot/local input source read by the keystrokes builder.
#[derive(Clone, Copy)]
pub enum KeystrokeInputSource<'a> {
    Local {
        is_key_pressed: &'a dyn Fn(i32) -> bool,
        aim_x: f32,
        aim_y: f32,
        max_aim_distance: f32,
    },
    Tracked {
        latest_input: Option<&'a NetObjPlayerInput>,
        prev_char: Option<&'a NetObjCharacter>,
        cur_char: Option<&'a NetObjCharacter>,
        aim_x: f32,
        aim_y: f32,
        max_aim_distance: f32,
    },
}

/// Tracks transient highlights (mouse wheel and tracked attack ticks) for keystrokes.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeystrokesState {
    pub wheel_up_end_ms: i64,
    pub wheel_down_end_ms: i64,
    pub mouse1_end_ms: i64,
}

impl KeystrokesState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn record_wheel_up(&mut self, now_ms: i64) {
        self.wheel_up_end_ms = now_ms + KEYSTROKES_WHEEL_HIGHLIGHT_MS;
    }

    pub fn record_wheel_down(&mut self, now_ms: i64) {
        self.wheel_down_end_ms = now_ms + KEYSTROKES_WHEEL_HIGHLIGHT_MS;
    }

    pub fn record_tracked_attack(&mut self, now_ms: i64) {
        self.mouse1_end_ms = now_ms + KEYSTROKES_WHEEL_HIGHLIGHT_MS;
    }
}

fn keyboard_preset(preset: i32) -> &'static OverlayPreset {
    let idx = preset.clamp(0, (KEYBOARD_PRESETS.len() - 1) as i32) as usize;
    &KEYBOARD_PRESETS[idx]
}

fn mouse_preset(preset: i32) -> &'static OverlayPreset {
    let idx = preset.clamp(0, (MOUSE_PRESETS.len() - 1) as i32) as usize;
    &MOUSE_PRESETS[idx]
}

fn keystrokes_scale(cfg: &ExtentedConfig) -> f32 {
    (cfg.keystrokes_scale as f32 / 100.0).clamp(0.25, 3.0) * KEYSTROKES_ATLAS_SCALE
}

fn clamp_origin(x: f32, y: f32, w: f32, h: f32, hud_w: f32, hud_h: f32) -> (f32, f32) {
    let max_x = (hud_w - w).max(0.0);
    let max_y = (hud_h - h).max(0.0);
    (x.clamp(0.0, max_x), y.clamp(0.0, max_y))
}

/// Returns the HUD `(x, y, w, h)` rectangle for the keyboard keystrokes overlay.
pub fn keystrokes_keyboard_rect(
    cfg: &ExtentedConfig,
    hud_w: f32,
    hud_h: f32,
) -> (f32, f32, f32, f32) {
    let preset = keyboard_preset(cfg.keystrokes_keyboard_preset);
    let scale = keystrokes_scale(cfg);
    let w = preset.width as f32 * scale;
    let h = preset.height as f32 * scale;
    let raw_x = (hud_w - w).max(0.0) * (cfg.keystrokes_x.clamp(0, 100) as f32 / 100.0);
    let raw_y = (hud_h - h).max(0.0) * (cfg.keystrokes_y.clamp(0, 100) as f32 / 100.0);
    let (x, y) = clamp_origin(raw_x, raw_y, w, h, hud_w, hud_h);
    (x, y, w, h)
}

/// Returns the HUD `(x, y, w, h)` rectangle for the mouse keystrokes overlay.
pub fn keystrokes_mouse_rect(
    cfg: &ExtentedConfig,
    hud_w: f32,
    hud_h: f32,
) -> (f32, f32, f32, f32) {
    let preset = mouse_preset(cfg.keystrokes_mouse_preset);
    let scale = keystrokes_scale(cfg);
    let w = preset.width as f32 * scale;
    let h = preset.height as f32 * scale;
    let (raw_x, raw_y) = if cfg.keystrokes_mouse_follow != 0 {
        let (kb_x, kb_y, kb_w, _) = keystrokes_keyboard_rect(cfg, hud_w, hud_h);
        (kb_x + kb_w + 5.0 * (scale / KEYSTROKES_ATLAS_SCALE), kb_y)
    } else {
        (
            (hud_w - w).max(0.0) * (cfg.keystrokes_mouse_x.clamp(0, 100) as f32 / 100.0),
            (hud_h - h).max(0.0) * (cfg.keystrokes_mouse_y.clamp(0, 100) as f32 / 100.0),
        )
    };
    let (x, y) = clamp_origin(raw_x, raw_y, w, h, hud_w, hud_h);
    (x, y, w, h)
}

fn is_key_pressed_input(input: &NetObjPlayerInput, key: i32) -> bool {
    match key {
        KEY_A => input.direction < 0,
        KEY_D => input.direction > 0,
        KEY_W | KEY_SPACE => input.jump != 0,
        KEY_Q => input.prev_weapon != 0,
        KEY_E => input.next_weapon != 0,
        _ => false,
    }
}

fn is_key_pressed_char(ch: &NetObjCharacter, key: i32) -> bool {
    match key {
        KEY_A => ch.character_core.direction < 0,
        KEY_D => ch.character_core.direction > 0,
        KEY_W | KEY_SPACE => (ch.character_core.jumped & 1) != 0,
        _ => false,
    }
}

fn is_mouse_btn_pressed_input(input: &NetObjPlayerInput, button: i32) -> bool {
    match button {
        1 => (input.fire & 1) != 0,
        2 => input.hook != 0,
        _ => false,
    }
}

fn is_mouse_btn_pressed_char(
    prev: Option<&NetObjCharacter>,
    cur: &NetObjCharacter,
    button: i32,
    now_ms: i64,
    mouse1_end_ms: i64,
) -> bool {
    match button {
        1 => mouse1_end_ms > now_ms || prev.is_some_and(|p| p.attack_tick != cur.attack_tick),
        2 => cur.character_core.hook_state != HOOK_IDLE,
        _ => false,
    }
}

fn is_element_active(
    el: &OverlayElement,
    source: &KeystrokeInputSource<'_>,
    state: &KeystrokesState,
    now_ms: i64,
) -> bool {
    match el.kind {
        InputKind::None => true,
        InputKind::Key => match source {
            KeystrokeInputSource::Local { is_key_pressed, .. } => {
                (el.key_primary > 0 && is_key_pressed(el.key_primary))
                    || (el.key_secondary > 0 && is_key_pressed(el.key_secondary))
            }
            KeystrokeInputSource::Tracked {
                latest_input,
                cur_char,
                ..
            } => {
                if let Some(inp) = latest_input {
                    (el.key_primary > 0 && is_key_pressed_input(inp, el.key_primary))
                        || (el.key_secondary > 0 && is_key_pressed_input(inp, el.key_secondary))
                } else if let Some(ch) = cur_char {
                    (el.key_primary > 0 && is_key_pressed_char(ch, el.key_primary))
                        || (el.key_secondary > 0 && is_key_pressed_char(ch, el.key_secondary))
                } else {
                    false
                }
            }
        },
        InputKind::MouseButton => match source {
            KeystrokeInputSource::Local { is_key_pressed, .. } => {
                (1..=9).contains(&el.mouse_button)
                    && is_key_pressed(KEY_MOUSE_1 + el.mouse_button - 1)
            }
            KeystrokeInputSource::Tracked {
                latest_input,
                prev_char,
                cur_char,
                ..
            } => {
                if let Some(inp) = latest_input {
                    is_mouse_btn_pressed_input(inp, el.mouse_button)
                } else if let Some(ch) = cur_char {
                    is_mouse_btn_pressed_char(*prev_char, ch, el.mouse_button, now_ms, state.mouse1_end_ms)
                } else {
                    false
                }
            }
        },
        InputKind::Wheel => match el.wheel_dir {
            1 => state.wheel_up_end_ms > now_ms,
            2 => state.wheel_down_end_ms > now_ms,
            _ => state.wheel_up_end_ms > now_ms || state.wheel_down_end_ms > now_ms,
        },
        InputKind::MouseMove => true,
    }
}

/// Builds sprite quads for the classic keyboard keystrokes overlay.
pub fn build_keyboard_keystroke_sprites(
    cfg: &ExtentedConfig,
    hud_w: f32,
    hud_h: f32,
    source: &KeystrokeInputSource<'_>,
    state: &KeystrokesState,
    now_ms: i64,
) -> Vec<KeystrokeSprite> {
    let preset = keyboard_preset(cfg.keystrokes_keyboard_preset);
    let scale = keystrokes_scale(cfg);
    let (base_x, base_y, _, _) = keystrokes_keyboard_rect(cfg, hud_w, hud_h);
    let mut out = Vec::with_capacity(preset.elements.len());
    for el in preset.elements {
        let active = is_element_active(el, source, state, now_ms);
        let mut map_y = el.map_y;
        if active && preset.pressed_offset_y > 0 {
            let candidate = map_y + el.map_h + KEYSTROKES_PRESSED_TEXTURE_SPACE;
            if candidate + el.map_h <= preset.atlas_h {
                map_y = candidate;
            }
        }
        out.push(make_sprite(preset, el, map_y, base_x, base_y, scale, 0.0, 0.0, 0.0));
    }
    out
}

/// Builds sprite quads for the classic mouse keystrokes overlay.
pub fn build_mouse_keystroke_sprites(
    cfg: &ExtentedConfig,
    hud_w: f32,
    hud_h: f32,
    source: &KeystrokeInputSource<'_>,
    state: &KeystrokesState,
    now_ms: i64,
) -> Vec<KeystrokeSprite> {
    let preset = mouse_preset(cfg.keystrokes_mouse_preset);
    let scale = keystrokes_scale(cfg);
    let (base_x, base_y, _, _) = keystrokes_mouse_rect(cfg, hud_w, hud_h);

    let (aim_x, aim_y, max_dist) = match source {
        KeystrokeInputSource::Local {
            aim_x,
            aim_y,
            max_aim_distance,
            ..
        }
        | KeystrokeInputSource::Tracked {
            aim_x,
            aim_y,
            max_aim_distance,
            ..
        } => (*aim_x, *aim_y, (*max_aim_distance).max(0.001)),
    };
    let raw_len = (aim_x * aim_x + aim_y * aim_y).sqrt();
    let (mouse_moved, aim_off_x, aim_off_y, aim_rot) = if raw_len > 0.001 {
        let rot = aim_y.atan2(aim_x) + std::f32::consts::FRAC_PI_2;
        let mut nx = aim_x / max_dist;
        let mut ny = aim_y / max_dist;
        let nlen = (nx * nx + ny * ny).sqrt();
        if nlen > 1.0 {
            nx /= nlen;
            ny /= nlen;
        }
        (true, nx, ny, rot)
    } else {
        (false, 0.0, 0.0, 0.0)
    };

    let mut out = Vec::with_capacity(preset.elements.len());
    for el in preset.elements {
        let active = if el.kind == InputKind::MouseMove {
            mouse_moved
        } else {
            is_element_active(el, source, state, now_ms)
        };
        if el.active_only && !active {
            continue;
        }
        let mut map_y = el.map_y;
        if active && !el.active_only && el.kind == InputKind::MouseButton {
            let candidate = map_y + el.map_h + KEYSTROKES_PRESSED_TEXTURE_SPACE;
            if candidate + el.map_h <= preset.atlas_h {
                map_y = candidate;
            }
        }
        let (dx, dy, rot) = if el.kind == InputKind::MouseMove {
            let r = el.mouse_radius as f32 * scale;
            (
                aim_off_x * r,
                aim_off_y * r,
                if el.mouse_type == 1 { aim_rot } else { 0.0 },
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        out.push(make_sprite(preset, el, map_y, base_x, base_y, scale, dx, dy, rot));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn make_sprite(
    preset: &OverlayPreset,
    el: &OverlayElement,
    map_y: i32,
    base_x: f32,
    base_y: f32,
    scale: f32,
    dx: f32,
    dy: f32,
    rotation: f32,
) -> KeystrokeSprite {
    KeystrokeSprite {
        u0: el.map_x as f32 / preset.atlas_w as f32,
        v0: map_y as f32 / preset.atlas_h as f32,
        u1: (el.map_x + el.map_w) as f32 / preset.atlas_w as f32,
        v1: (map_y + el.map_h) as f32 / preset.atlas_h as f32,
        x: base_x + el.pos_x as f32 * scale + dx,
        y: base_y + el.pos_y as f32 * scale + dy,
        w: el.map_w as f32 * scale,
        h: el.map_h as f32 * scale,
        rotation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_presets_offset_pressed_sprites_and_follow_mouse() {
        let mut cfg = ExtentedConfig::default();
        cfg.keystrokes_keyboard = 1;
        cfg.keystrokes_mouse = 1;
        let is_pressed = |k: i32| k == KEY_W;
        let src = KeystrokeInputSource::Local {
            is_key_pressed: &is_pressed,
            aim_x: 0.0,
            aim_y: 0.0,
            max_aim_distance: 400.0,
        };
        let state = KeystrokesState::default();
        let sprites = build_keyboard_keystroke_sprites(&cfg, 533.0, 300.0, &src, &state, 1000);
        assert_eq!(sprites.len(), KEYBOARD_MINIMAL.len());
        // Q (unpressed) vs W (pressed): W shifts down by map_h + 3 in atlas coordinates.
        let q_v0 = sprites[0].v0;
        let w_v0 = sprites[1].v0;
        assert!(q_v0 < 0.01);
        assert!((w_v0 - (1.0 + 128.0 + 3.0) / 1050.0).abs() < 1e-5);

        let (kb_x, _, kb_w, _) = keystrokes_keyboard_rect(&cfg, 533.0, 300.0);
        let (m_x, _, _, _) = keystrokes_mouse_rect(&cfg, 533.0, 300.0);
        assert!((m_x - (kb_x + kb_w + 5.0)).abs() < 1e-3);
    }

    #[test]
    fn mouse_preset_defaults_to_dot() {
        let cfg = ExtentedConfig::default();
        assert_eq!(cfg.keystrokes_mouse_preset, 1);
    }

    #[test]
    fn mouse_aim_rotates_arrow_and_shows_active_buttons() {
        let mut cfg = ExtentedConfig::default();
        cfg.keystrokes_mouse_preset = 0;
        let is_pressed = |k: i32| k == KEY_MOUSE_1;
        let src = KeystrokeInputSource::Local {
            is_key_pressed: &is_pressed,
            aim_x: 400.0,
            aim_y: 0.0,
            max_aim_distance: 400.0,
        };
        let mut state = KeystrokesState::default();
        state.record_wheel_up(1000);
        let sprites = build_mouse_keystroke_sprites(&cfg, 533.0, 300.0, &src, &state, 1050);
        // 6 static + 1 move + LMB + wheel_up = 9 sprites
        assert_eq!(sprites.len(), 9);
        let arrow = sprites[6];
        assert!((arrow.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }
}
