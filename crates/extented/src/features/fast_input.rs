//! Sub-tick fast input tracking, dummy input synthesis, and future-tick sampling.

use renet_game::vmath::{Vec2, mix};
use renet_protocol::game::NetObjPlayerInput;

use crate::config::ExtentedConfig;

/// Tracks fast-input state between regular input snapshots.
#[derive(Clone, Debug, Default)]
pub struct FastInputState {
    pub inputs: [NetObjPlayerInput; 2],
    pub hook_action: bool,
    pub fire_action: bool,
}

impl FastInputState {
    /// Clears first-tick action locks once regular `snap_input` runs.
    pub fn reset_actions(&mut self) {
        self.hook_action = false;
        self.fire_action = false;
    }

    /// Detects mid-tick input changes and updates buffered `inputs`.
    #[allow(clippy::too_many_arguments)]
    pub fn check_new_input(
        &mut self,
        cl_dummy: usize,
        input_data: &[NetObjPlayerInput; 2],
        dir_left: &[i32; 2],
        dir_right: &[i32; 2],
        mouse_pos: &[Vec2; 2],
        last_data: &[NetObjPlayerInput; 2],
        repredict_hook: bool,
        sub_tick_aiming: bool,
    ) -> bool {
        let mut new_input = [false; 2];
        for dummy in 0..2 {
            let mut test = input_data[dummy];
            if dummy == cl_dummy {
                test.direction = 0;
                if dir_left[dummy] != 0 && dir_right[dummy] == 0 {
                    test.direction = -1;
                }
                if dir_left[dummy] == 0 && dir_right[dummy] != 0 {
                    test.direction = 1;
                }
            }

            if input_discrete_changed(&self.inputs[dummy], &test) {
                new_input[dummy] = true;
            }

            let refresh_hook_aim = repredict_hook
                && !sub_tick_aiming
                && dummy == cl_dummy
                && test.hook != 0
                && last_data[dummy].hook == 0;
            let set_mouse_pos = self.update_action_aim_lock(
                dummy,
                cl_dummy,
                &test,
                refresh_hook_aim,
            );

            if set_mouse_pos {
                test.target_x = mouse_pos[dummy].x as i32;
                test.target_y = mouse_pos[dummy].y as i32;
                if refresh_hook_aim
                    && (test.target_x != self.inputs[dummy].target_x
                        || test.target_y != self.inputs[dummy].target_y)
                {
                    new_input[dummy] = true;
                }
            } else {
                test.target_x = self.inputs[dummy].target_x;
                test.target_y = self.inputs[dummy].target_y;
            }

            self.inputs[dummy] = test;
        }
        new_input[0] || new_input[1]
    }

    fn update_action_aim_lock(
        &mut self,
        dummy: usize,
        cl_dummy: usize,
        test: &NetObjPlayerInput,
        refresh_hook_aim: bool,
    ) -> bool {
        if dummy != cl_dummy {
            return refresh_hook_aim;
        }
        let mut set_mouse_pos = refresh_hook_aim;
        if self.inputs[dummy].hook == 0 && test.hook == 1 {
            self.hook_action = true;
            set_mouse_pos = true;
        }
        if self.inputs[dummy].fire != test.fire && test.fire % 2 == 1 {
            self.fire_action = true;
            set_mouse_pos = true;
        }
        if !self.hook_action && !self.fire_action {
            set_mouse_pos = true;
        }
        set_mouse_pos
    }
}

fn input_discrete_changed(prev: &NetObjPlayerInput, next: &NetObjPlayerInput) -> bool {
    prev.direction != next.direction
        || prev.hook != next.hook
        || prev.fire != next.fire
        || prev.jump != next.jump
        || prev.next_weapon != next.next_weapon
        || prev.prev_weapon != next.prev_weapon
        || prev.wanted_weapon != next.wanted_weapon
}

/// Returns extra whole ticks to predict ahead when `fast_input` is enabled.
pub fn fast_input_ticks_ceil(cfg: &ExtentedConfig) -> i32 {
    if cfg.fast_input != 0 {
        (cfg.fast_input_amount.clamp(1, 100) + 19) / 20
    } else {
        0
    }
}

/// Advances `(tick_offset, intra)` by `fast_input_amount` milliseconds.
pub fn fast_input_subtick(amount_ms: i32, base_intra: f32) -> (i32, f32) {
    let clamped = amount_ms.clamp(1, 100);
    let fast_intra = (clamped % 20) as f32 / 20.0;
    let base_ticks = clamped / 20;
    let combined = base_intra + fast_intra;
    let carry = combined.trunc() as i32;
    (base_ticks + carry, combined.fract())
}

/// Samples a future predicted position shifted forward by `fast_input_amount`.
#[allow(clippy::too_many_arguments)]
pub fn compute_fast_input_pos(
    pred_pos: &[Vec2; 200],
    pred_tick: &[i32; 200],
    prev_pred_pos: Vec2,
    cur_pred_pos: Vec2,
    pred_intra_tick: f32,
    pred_game_tick: i32,
    prev_game_tick: i32,
    fast_input_amount: i32,
) -> Vec2 {
    let mut pos = mix(prev_pred_pos, cur_pred_pos, pred_intra_tick);
    let (fast_ticks, final_intra) = fast_input_subtick(fast_input_amount, pred_intra_tick);
    let final_tick = pred_game_tick + fast_ticks;
    if final_tick > 0
        && pred_tick[(final_tick - 1).rem_euclid(200) as usize] >= prev_game_tick
        && pred_tick[final_tick.rem_euclid(200) as usize] <= pred_game_tick + fast_ticks
    {
        pos = mix(
            pred_pos[(final_tick - 1).rem_euclid(200) as usize],
            pred_pos[final_tick.rem_euclid(200) as usize],
            final_intra,
        );
    }
    pos
}

/// Computes the dummy input override used during fast-input overrun ticks.
#[allow(clippy::too_many_arguments)]
pub fn dummy_fast_input(
    predict_dummy: bool,
    has_dummy_char: bool,
    cl_dummy_hammer: bool,
    cl_dummy_copy_moves: bool,
    cl_dummy_control: bool,
    hammer_input: &NetObjPlayerInput,
    dummy_input_data: Option<&NetObjPlayerInput>,
    fast_inputs: &[NetObjPlayerInput; 2],
    local_tee: usize,
    dummy_tee: usize,
) -> Option<NetObjPlayerInput> {
    if !predict_dummy || !has_dummy_char {
        return None;
    }
    if cl_dummy_hammer {
        return Some(*hammer_input);
    }
    if cl_dummy_copy_moves {
        let mut out = fast_inputs[local_tee];
        out.fire = fast_inputs[dummy_tee].fire;
        out.wanted_weapon = fast_inputs[dummy_tee].wanted_weapon;
        out.next_weapon = fast_inputs[dummy_tee].next_weapon;
        out.prev_weapon = fast_inputs[dummy_tee].prev_weapon;
        if cl_dummy_control {
            let base = dummy_input_data.copied().unwrap_or_default();
            out.jump = base.jump;
            out.fire = base.fire;
            out.hook = base.hook;
        }
        return Some(out);
    }
    if cl_dummy_control {
        let mut out = dummy_input_data.copied().unwrap_or_default();
        out.direction = fast_inputs[dummy_tee].direction;
        out.player_flags = fast_inputs[dummy_tee].player_flags;
        out.target_x = fast_inputs[dummy_tee].target_x;
        out.target_y = fast_inputs[dummy_tee].target_y;
        out.wanted_weapon = fast_inputs[dummy_tee].wanted_weapon;
        out.next_weapon = fast_inputs[dummy_tee].next_weapon;
        out.prev_weapon = fast_inputs[dummy_tee].prev_weapon;
        return Some(out);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_input_subtick_carries_across_tick_boundary() {
        assert_eq!(fast_input_subtick(20, 0.25), (1, 0.25));
        let (ticks, intra) = fast_input_subtick(30, 0.75);
        assert_eq!(ticks, 2);
        assert!((intra - 0.25).abs() < 1e-6);
    }

    #[test]
    fn check_new_input_detects_discrete_and_hook_aim_changes() {
        let mut st = FastInputState::default();
        let mut data = [NetObjPlayerInput::default(); 2];
        data[0].fire = 1;
        let last = [NetObjPlayerInput::default(); 2];
        let changed = st.check_new_input(
            0,
            &data,
            &[0, 0],
            &[0, 0],
            &[Vec2::new(100.0, 20.0), Vec2::default()],
            &last,
            true,
            false,
        );
        assert!(changed);
        assert!(st.fire_action);
        assert_eq!(st.inputs[0].target_x, 100);

        // Moving the mouse while fire action is locked does not shift fire aim.
        let mut hook_data = data;
        hook_data[0].hook = 1;
        let _ = st.check_new_input(
            0,
            &hook_data,
            &[0, 0],
            &[0, 0],
            &[Vec2::new(200.0, 50.0), Vec2::default()],
            &last,
            true,
            false,
        );
        assert!(st.hook_action);
        let aim_changed = st.check_new_input(
            0,
            &hook_data,
            &[0, 0],
            &[0, 0],
            &[Vec2::new(250.0, 60.0), Vec2::default()],
            &last,
            true,
            false,
        );
        assert!(aim_changed);
        assert_eq!(st.inputs[0].target_x, 250);
    }
}
