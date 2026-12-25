//! Responsive input helpers: sub-tick Input Debounce, A/D Snap Tap, and A/D Micro-Tap.

use renet_protocol::game::NetObjPlayerInput;

pub const MICRO_TAP_ALWAYS: i32 = 0;
pub const MICRO_TAP_GROUND_ONLY: i32 = 1;
pub const MICRO_TAP_AIR_ONLY: i32 = 2;

/// Buffers ultra-short (<1 tick) button releases so they still reach the next 50Hz tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputDebounceState {
    pub direction: i32,
    pub jump: i32,
    pub hook: i32,
}

impl InputDebounceState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Captures a release transition before the next `snap_input` runs.
    pub fn record_release(
        &mut self,
        dir_left: bool,
        dir_right: bool,
        last_input: &NetObjPlayerInput,
        action: DebounceAction,
    ) {
        match action {
            DebounceAction::Left if dir_left && last_input.direction != -1 => {
                self.direction = -1;
            }
            DebounceAction::Right if dir_right && last_input.direction != 1 => {
                self.direction = 1;
            }
            DebounceAction::Jump => {
                self.jump = if last_input.jump != 0 { -1 } else { 1 };
            }
            DebounceAction::Hook => {
                self.hook = if last_input.hook != 0 { -1 } else { 1 };
            }
            _ => {}
        }
    }

    /// Applies buffered short presses to `input` when enabled and clears the buffer.
    pub fn apply_and_clear(&mut self, enabled: bool, input: &mut NetObjPlayerInput) {
        if enabled {
            if input.direction == 0 && self.direction != 0 {
                input.direction = self.direction;
            }
            if self.jump != 0 {
                input.jump = i32::from(self.jump > 0);
            }
            if self.hook != 0 {
                input.hook = i32::from(self.hook > 0);
            }
        }
        self.reset();
    }

    /// Peeks buffered direction for mid-tick fast-input checks without clearing.
    pub fn peek_direction(&self, enabled: bool, current_dir: i32) -> i32 {
        if enabled && current_dir == 0 && self.direction != 0 {
            self.direction
        } else {
            current_dir
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebounceAction {
    Left,
    Right,
    Jump,
    Hook,
}

/// Resolves simultaneous Left/Right holds by favoring the most recently pressed key.
#[derive(Clone, Copy, Debug, Default)]
pub struct SnapTapState {
    left_held: bool,
    right_held: bool,
    last_pressed: i32,
    switch_time_ms: Option<i64>,
    pending_dir: i32,
}

impl SnapTapState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update_key(&mut self, dir: i32, pressed: bool, now_ms: i64) {
        if dir < 0 {
            if pressed && !self.left_held {
                self.last_pressed = -1;
                self.switch_time_ms = Some(now_ms);
                self.pending_dir = -1;
            }
            self.left_held = pressed;
        } else if dir > 0 {
            if pressed && !self.right_held {
                self.last_pressed = 1;
                self.switch_time_ms = Some(now_ms);
                self.pending_dir = 1;
            }
            self.right_held = pressed;
        }
        if !self.left_held && !self.right_held {
            self.last_pressed = 0;
            self.switch_time_ms = None;
            self.pending_dir = 0;
        }
    }

    pub fn resolve_direction(
        &mut self,
        enabled: bool,
        delay_ms: i32,
        left_pressed: bool,
        right_pressed: bool,
        now_ms: i64,
    ) -> i32 {
        if !enabled {
            return match (left_pressed, right_pressed) {
                (true, false) => -1,
                (false, true) => 1,
                _ => 0,
            };
        }
        if left_pressed && !right_pressed {
            return -1;
        }
        if right_pressed && !left_pressed {
            return 1;
        }
        if !left_pressed && !right_pressed {
            return 0;
        }
        // Both held: honor optional switch delay before flipping to the newest key.
        let delay = delay_ms.clamp(0, 200) as i64;
        if delay > 0
            && let Some(start) = self.switch_time_ms
            && now_ms.saturating_sub(start) < delay
        {
            return -self.pending_dir;
        }
        self.last_pressed
    }
}

/// Guarantees a minimum short movement burst (`1..=5` ticks) on brief Left/Right
/// taps without interrupting continuous walking while a movement key is held.
#[derive(Clone, Copy, Debug)]
pub struct MicroTapState {
    held_left: bool,
    held_right: bool,
    pending_press: bool,
    prev_raw_dir: i32,
    active_dir: i32,
    remaining_ticks: i32,
    last_consumed_tick: i32,
}

impl Default for MicroTapState {
    fn default() -> Self {
        Self {
            held_left: false,
            held_right: false,
            pending_press: false,
            prev_raw_dir: 0,
            active_dir: 0,
            remaining_ticks: 0,
            last_consumed_tick: i32::MIN,
        }
    }
}

fn micro_tap_matches_condition(condition: i32, is_grounded: bool) -> bool {
    match condition.clamp(MICRO_TAP_ALWAYS, MICRO_TAP_AIR_ONLY) {
        MICRO_TAP_GROUND_ONLY => is_grounded,
        MICRO_TAP_AIR_ONLY => !is_grounded,
        _ => true,
    }
}

impl MicroTapState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Records raw `+left`/`+right` key transitions so even `<1 tick` taps are captured.
    pub fn on_key(&mut self, dir: i32, pressed: bool) {
        let was_held = if dir < 0 {
            let prev = self.held_left;
            self.held_left = pressed;
            prev
        } else if dir > 0 {
            let prev = self.held_right;
            self.held_right = pressed;
            prev
        } else {
            return;
        };
        if pressed && !was_held {
            self.active_dir = dir.signum();
            self.pending_press = true;
            self.remaining_ticks = 0;
            self.last_consumed_tick = i32::MIN;
        }
    }

    /// Peeks the effective movement direction for mid-tick visual prediction without mutating ticks.
    pub fn peek_direction(
        &self,
        enabled: bool,
        condition: i32,
        is_grounded: bool,
        raw_dir: i32,
    ) -> i32 {
        if raw_dir != 0 || !enabled || !micro_tap_matches_condition(condition, is_grounded) {
            return raw_dir;
        }
        if self.pending_press || self.remaining_ticks > 0 {
            return self.active_dir;
        }
        0
    }

    pub fn resolve_direction(
        &mut self,
        enabled: bool,
        condition: i32,
        tap_ticks: i32,
        is_grounded: bool,
        pred_tick: i32,
        raw_dir: i32,
    ) -> i32 {
        if !enabled || !micro_tap_matches_condition(condition, is_grounded) {
            self.active_dir = 0;
            self.pending_press = false;
            self.remaining_ticks = 0;
            self.last_consumed_tick = i32::MIN;
            self.prev_raw_dir = raw_dir;
            return raw_dir;
        }

        let duration = tap_ticks.clamp(1, 5);
        if self.pending_press {
            self.remaining_ticks = duration;
            self.pending_press = false;
        } else if raw_dir != 0 && raw_dir != self.prev_raw_dir {
            self.active_dir = raw_dir.signum();
            self.remaining_ticks = duration;
            self.last_consumed_tick = i32::MIN;
        }
        self.prev_raw_dir = raw_dir;

        if raw_dir != 0 {
            if raw_dir.signum() != self.active_dir {
                self.active_dir = raw_dir.signum();
                self.remaining_ticks = duration;
                self.last_consumed_tick = i32::MIN;
            }
            if self.remaining_ticks > 0 && pred_tick != self.last_consumed_tick {
                self.last_consumed_tick = pred_tick;
                self.remaining_ticks -= 1;
            }
            return raw_dir;
        }

        if self.active_dir != 0 && (self.remaining_ticks > 0 || pred_tick == self.last_consumed_tick)
        {
            if pred_tick != self.last_consumed_tick {
                self.last_consumed_tick = pred_tick;
                self.remaining_ticks = (self.remaining_ticks - 1).max(0);
            }
            return self.active_dir;
        }

        self.active_dir = 0;
        self.last_consumed_tick = i32::MIN;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounce_preserves_subtick_tap_once() {
        let mut deb = InputDebounceState::default();
        let last = NetObjPlayerInput::default();
        deb.record_release(true, false, &last, DebounceAction::Left);
        deb.record_release(true, false, &last, DebounceAction::Jump);

        let mut next = NetObjPlayerInput::default();
        deb.apply_and_clear(true, &mut next);
        assert_eq!(next.direction, -1);
        assert_eq!(next.jump, 1);

        let mut following = NetObjPlayerInput::default();
        deb.apply_and_clear(true, &mut following);
        assert_eq!(following.direction, 0);
        assert_eq!(following.jump, 0);
    }

    #[test]
    fn snap_tap_prioritizes_latest_press_and_respects_delay() {
        let mut st = SnapTapState::default();
        st.update_key(-1, true, 100);
        st.update_key(1, true, 120);
        assert_eq!(st.resolve_direction(true, 0, true, true, 125), 1);
        assert_eq!(st.resolve_direction(true, 20, true, true, 125), -1);
        assert_eq!(st.resolve_direction(true, 20, true, true, 145), 1);
    }

    #[test]
    fn micro_tap_walks_brief_taps_and_never_blocks_holds() {
        let mut mt = MicroTapState::default();
        // Sub-tick press+release before SnapInput still executes a 2-tick short tap on ground.
        mt.on_key(-1, true);
        mt.on_key(-1, false);
        assert_eq!(
            mt.peek_direction(true, MICRO_TAP_GROUND_ONLY, true, 0),
            -1
        );
        assert_eq!(
            mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 2, true, 10, 0),
            -1
        );
        assert_eq!(
            mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 2, true, 10, 0),
            -1
        );
        assert_eq!(
            mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 2, true, 11, 0),
            -1
        );
        assert_eq!(
            mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 2, true, 12, 0),
            0
        );

        // Holding Right longer than tap_ticks keeps walking uninterrupted and stops on release.
        mt.on_key(1, true);
        for tick in 20..26 {
            assert_eq!(
                mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 1, true, tick, 1),
                1
            );
        }
        mt.on_key(1, false);
        assert_eq!(
            mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 1, true, 26, 0),
            0
        );

        // Airborne tap is ignored when configured for Ground only.
        mt.on_key(-1, true);
        mt.on_key(-1, false);
        assert_eq!(
            mt.resolve_direction(true, MICRO_TAP_GROUND_ONLY, 2, false, 30, 0),
            0
        );
    }
}
