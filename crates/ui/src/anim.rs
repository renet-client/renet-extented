//! Lightweight per-widget UI animation state used by menus, tabs, selectors,
//! checkboxes, sliders, inputs, and dialogs.

use std::collections::HashMap;

use renet_graphics::Vec2;

use crate::id::UiId;

/// Runtime toggles synced from `ExtentedConfig` controlling UI animations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiAnimConfig {
    pub menu_anim_hover: bool,
    pub menu_anim_settings: bool,
    pub menu_anim_other: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct ButtonAnim {
    hover: f32,
    press: f32,
    active: f32,
    pulse: f32,
    initialized: bool,
    last_frame: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct CheckAnim {
    checked: f32,
    hover: f32,
    press: f32,
    initialized: bool,
    last_frame: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct ScrollbarAnim {
    pos: f32,
    hover: f32,
    active: f32,
    initialized: bool,
    last_frame: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct InputAnim {
    focus: f32,
    hover: f32,
    caret_x: f32,
    caret_y: f32,
    caret_init: bool,
    type_pulse: f32,
    prev_len: usize,
    last_frame: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ButtonAnimSample {
    pub hover: f32,
    pub press: f32,
    pub active: f32,
    pub pulse: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CheckAnimSample {
    pub checked: f32,
    pub hover: f32,
    pub press: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputAnimSample {
    pub focus: f32,
    pub hover: f32,
    pub caret: Vec2,
    pub caret_ready: bool,
    pub type_pulse: f32,
}

/// Persistent animation frame state stored inside [`crate::Ui`].
#[derive(Default)]
pub struct UiAnimState {
    frame: u64,
    dt: f32,
    buttons: HashMap<UiId, ButtonAnim>,
    checks: HashMap<UiId, CheckAnim>,
    scrollbars: HashMap<UiId, ScrollbarAnim>,
    inputs: HashMap<UiId, InputAnim>,
}

/// Exponential smoothing helper clamped to `0.0..=1.0` step.
pub fn ease_exp(cur: f32, target: f32, speed: f32, dt: f32) -> f32 {
    if (target - cur).abs() < 0.0015 {
        return target;
    }
    let alpha = 1.0 - (-speed * dt).exp();
    cur + (target - cur) * alpha
}

/// Smooth cubic ease-out (`0..=1` -> `0..=1`).
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Subtle overshoot ease-out (`0..=1` -> `0..=1`, ~2.5% settle bounce).
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.1;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

impl UiAnimState {
    /// Advances frame clock and periodically evicts stale per-widget records.
    pub fn advance_frame(&mut self, frame_time: f32) {
        self.frame = self.frame.wrapping_add(1);
        self.dt = frame_time.clamp(0.0, 0.05);
        if self.frame.is_multiple_of(64) {
            let cutoff = self.frame.saturating_sub(120);
            self.buttons.retain(|_, v| v.last_frame >= cutoff);
            self.checks.retain(|_, v| v.last_frame >= cutoff);
            self.scrollbars.retain(|_, v| v.last_frame >= cutoff);
            self.inputs.retain(|_, v| v.last_frame >= cutoff);
        }
    }

    pub fn dt(&self) -> f32 {
        self.dt
    }

    /// Updates hover/press/active springs for one button and returns smoothed factors.
    pub fn step_button(
        &mut self,
        id: UiId,
        hot: bool,
        pressed: bool,
        active: bool,
    ) -> ButtonAnimSample {
        let dt = self.dt;
        let frame = self.frame;
        let entry = self.buttons.entry(id).or_default();
        if !entry.initialized {
            entry.active = if active { 1.0 } else { 0.0 };
            entry.initialized = true;
        }
        entry.last_frame = frame;
        entry.hover = ease_exp(entry.hover, if hot { 1.0 } else { 0.0 }, 18.0, dt);
        entry.press = ease_exp(entry.press, if pressed { 1.0 } else { 0.0 }, 28.0, dt);
        entry.active = ease_exp(entry.active, if active { 1.0 } else { 0.0 }, 16.0, dt);
        entry.pulse = (entry.pulse - dt * 4.5).max(0.0);
        ButtonAnimSample {
            hover: entry.hover,
            press: entry.press,
            active: entry.active,
            pulse: entry.pulse,
        }
    }

    /// Triggers a short visual pulse on a button (e.g. reset click feedback).
    pub fn trigger_pulse(&mut self, id: UiId) {
        let entry = self.buttons.entry(id).or_default();
        entry.last_frame = self.frame;
        entry.pulse = 1.0;
    }

    /// Computes animated `button_color_mul` (`1.0` default, `1.5` hot, `0.5` pressed).
    pub fn button_color_mul(&mut self, id: UiId, hot: bool, pressed: bool) -> f32 {
        let s = self.step_button(id, hot, pressed, false);
        let idle_or_hot = 1.0 + 0.5 * s.hover;
        idle_or_hot * (1.0 - s.press) + 0.5 * s.press
    }

    /// Updates smoothed check mark and box state for checkboxes.
    pub fn step_checkbox(
        &mut self,
        id: UiId,
        checked_target: f32,
        hot: bool,
        pressed: bool,
    ) -> CheckAnimSample {
        let dt = self.dt;
        let frame = self.frame;
        let entry = self.checks.entry(id).or_default();
        if !entry.initialized {
            entry.checked = checked_target;
            entry.initialized = true;
        }
        entry.last_frame = frame;
        entry.checked = ease_exp(entry.checked, checked_target, 22.0, dt);
        entry.hover = ease_exp(entry.hover, if hot { 1.0 } else { 0.0 }, 18.0, dt);
        entry.press = ease_exp(entry.press, if pressed { 1.0 } else { 0.0 }, 28.0, dt);
        CheckAnimSample {
            checked: entry.checked,
            hover: entry.hover,
            press: entry.press,
        }
    }

    /// Updates smoothed thumb position (`0..=1`) and hover/drag highlights for scrollbars.
    pub fn step_scrollbar(
        &mut self,
        id: UiId,
        target: f32,
        hot: bool,
        active: bool,
        snap_position: bool,
    ) -> (f32, f32, f32) {
        let dt = self.dt;
        let frame = self.frame;
        let entry = self.scrollbars.entry(id).or_default();
        if !entry.initialized || snap_position {
            entry.pos = target;
            entry.initialized = true;
        } else {
            entry.pos = ease_exp(entry.pos, target, 24.0, dt);
        }
        entry.last_frame = frame;
        entry.hover = ease_exp(entry.hover, if hot { 1.0 } else { 0.0 }, 18.0, dt);
        entry.active = ease_exp(entry.active, if active { 1.0 } else { 0.0 }, 24.0, dt);
        (entry.pos, entry.hover, entry.active)
    }

    /// Updates focus border, caret glide, and typing pulse for an edit box.
    pub fn step_input_box(
        &mut self,
        id: UiId,
        active: bool,
        hot: bool,
        text_len: usize,
        prev_focus_len: Option<usize>,
    ) -> (f32, f32, f32) {
        let dt = self.dt;
        let frame = self.frame;
        let entry = self.inputs.entry(id).or_default();
        entry.last_frame = frame;
        entry.focus = ease_exp(entry.focus, if active { 1.0 } else { 0.0 }, 18.0, dt);
        entry.hover = ease_exp(entry.hover, if hot { 1.0 } else { 0.0 }, 18.0, dt);
        let check_len = prev_focus_len.unwrap_or(entry.prev_len);
        if active && text_len != check_len {
            entry.type_pulse = 1.0;
        }
        entry.prev_len = text_len;
        entry.type_pulse = (entry.type_pulse - dt * 6.5).max(0.0);
        (entry.focus, entry.hover, entry.type_pulse)
    }

    /// Updates smooth caret position after `LineInput::render` reports target caret coordinates.
    pub fn step_input_caret(&mut self, id: UiId, target: Vec2, visible: bool) -> InputAnimSample {
        let dt = self.dt;
        let frame = self.frame;
        let entry = self.inputs.entry(id).or_default();
        entry.last_frame = frame;
        if visible {
            if !entry.caret_init {
                entry.caret_x = target.x;
                entry.caret_y = target.y;
                entry.caret_init = true;
            } else {
                entry.caret_x = ease_exp(entry.caret_x, target.x, 34.0, dt);
                entry.caret_y = ease_exp(entry.caret_y, target.y, 34.0, dt);
            }
        } else {
            entry.caret_init = false;
        }
        InputAnimSample {
            focus: entry.focus,
            hover: entry.hover,
            caret: Vec2::new(entry.caret_x, entry.caret_y),
            caret_ready: visible && entry.caret_init,
            type_pulse: entry.type_pulse,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_animation_converges_and_prunes() {
        let mut state = UiAnimState::default();
        let id = UiId::new_unique();
        for _ in 0..30 {
            state.advance_frame(1.0 / 60.0);
            let _ = state.button_color_mul(id, true, false);
        }
        let hot_mul = state.button_color_mul(id, true, false);
        assert!((hot_mul - 1.5).abs() < 0.01);

        for _ in 0..170 {
            state.advance_frame(1.0 / 60.0);
        }
        assert!(state.buttons.is_empty());
    }

    #[test]
    fn checkbox_and_scrollbar_snap_on_first_frame_then_ease() {
        let mut state = UiAnimState::default();
        state.advance_frame(1.0 / 60.0);
        let cb_id = UiId::new_unique();
        let first = state.step_checkbox(cb_id, 1.0, false, false);
        assert_eq!(first.checked, 1.0);

        state.advance_frame(1.0 / 60.0);
        let mid = state.step_checkbox(cb_id, 0.0, false, false);
        assert!(mid.checked > 0.0 && mid.checked < 1.0);

        let sb_id = UiId::new_unique();
        let (p0, _, _) = state.step_scrollbar(sb_id, 0.25, false, false, false);
        assert_eq!(p0, 0.25);
        state.advance_frame(1.0 / 60.0);
        let (p1, _, _) = state.step_scrollbar(sb_id, 0.75, false, false, false);
        assert!(p1 > 0.25 && p1 < 0.75);
    }
}
