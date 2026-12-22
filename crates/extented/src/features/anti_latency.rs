//! Anti-latency freeze prediction damping and dynamic freeze prediction margin.

use renet_game::vmath::{Vec2, mix, mix_f32};
use renet_net::time::time_freq;

use crate::config::ExtentedConfig;
use crate::features::fast_input::fast_input_subtick;

/// Returns effective prediction margin in milliseconds, honoring freeze override.
pub fn effective_prediction_margin(
    base_margin: i32,
    cfg: &ExtentedConfig,
    is_local_frozen: bool,
) -> i32 {
    if cfg.pred_margin_in_freeze != 0 && is_local_frozen {
        cfg.pred_margin_in_freeze_amount
    } else {
        base_margin
    }
}

/// Pure tick calculation equivalent to `CClient::GetSmoothFreezeTick`.
pub fn smooth_freeze_tick_at_freq(
    game_time: i64,
    pred_time: i64,
    unfreeze_lag_ticks: i32,
    mix_amount: f32,
    freq: i64,
) -> (i32, f32) {
    let clamped_game_time = game_time.min(pred_time);
    let tick_len = freq / 50;
    let upper_pred_time = (pred_time - tick_len * unfreeze_lag_ticks as i64)
        .clamp(clamped_game_time, pred_time);
    let lowest_pred_time = pred_time.clamp(clamped_game_time, upper_pred_time);
    let mixed = lowest_pred_time + (mix_amount * (pred_time - lowest_pred_time) as f32) as i64;
    let smooth_time = mixed.clamp(lowest_pred_time, pred_time);

    let tick = (smooth_time * 50 / freq) as i32 + 1;
    let intra = (smooth_time - (tick as i64 - 1) * tick_len) as f32 / tick_len as f32;
    (tick, intra)
}

/// Computes `GetSmoothFreezeTick` using the system timer frequency.
pub fn smooth_freeze_tick(
    game_time: i64,
    pred_time: i64,
    unfreeze_lag_ticks: i32,
    mix_amount: f32,
) -> (i32, f32) {
    smooth_freeze_tick_at_freq(game_time, pred_time, unfreeze_lag_ticks, mix_amount, time_freq())
}

/// Computes freeze transition mix amount in `[0.0, 1.0]`.
pub fn freeze_mix_amount(
    remove_anti: bool,
    freeze_accumulation: i32,
    extra_alive_accumulation: i32,
    freeze_time: i32,
    delay_ticks: i32,
) -> f32 {
    if !remove_anti || freeze_time <= 0 {
        return 1.0;
    }
    let mut adjust_ticks = freeze_accumulation;
    if extra_alive_accumulation > 0 {
        adjust_ticks -= extra_alive_accumulation;
    }
    adjust_ticks = adjust_ticks.max(0).min(freeze_time);
    if adjust_ticks > 0 {
        let denom = delay_ticks.max(1) as f32;
        mix_f32(0.0, 1.0, (1.0 - adjust_ticks as f32 / denom).clamp(0.0, 1.0))
    } else {
        1.0
    }
}

/// Samples rendered position during freeze anti-prediction damping (`GetFreezePos`).
#[allow(clippy::too_many_arguments)]
pub fn compute_freeze_pos(
    cfg: &ExtentedConfig,
    is_local_or_dummy: bool,
    game_time: i64,
    pred_time: i64,
    freeze_accumulation: i32,
    extra_alive_accumulation: i32,
    freeze_time: i32,
    pred_pos: &[Vec2; 200],
    pred_tick: &[i32; 200],
    prev_pred_pos: Vec2,
    cur_pred_pos: Vec2,
    pred_intra_tick: f32,
    prev_game_tick: i32,
    pred_game_tick: i32,
) -> (Vec2, i32, f32) {
    let mut pos = mix(prev_pred_pos, cur_pred_pos, pred_intra_tick);
    let mix_amount = freeze_mix_amount(
        cfg.remove_anti != 0,
        freeze_accumulation,
        extra_alive_accumulation,
        freeze_time,
        cfg.remove_anti_delay_ticks,
    );
    let (base_smooth_tick, base_smooth_intra) = smooth_freeze_tick(
        game_time,
        pred_time,
        cfg.remove_anti_ticks,
        mix_amount,
    );

    let (fast_ticks, final_intra) = fast_input_subtick(cfg.fast_input_amount, base_smooth_intra);
    let apply_fast = (is_local_or_dummy && cfg.fast_input != 0)
        || (!is_local_or_dummy && cfg.fast_input != 0 && cfg.fast_input_others != 0);

    let mut sample_tick = base_smooth_tick;
    let mut sample_intra = base_smooth_intra;
    if apply_fast {
        sample_tick += fast_ticks;
        sample_intra = final_intra;
    }

    if sample_tick > 0
        && pred_tick[(sample_tick - 1).rem_euclid(200) as usize] >= prev_game_tick
        && pred_tick[sample_tick.rem_euclid(200) as usize] <= pred_game_tick + fast_ticks
    {
        pos = mix(
            pred_pos[(sample_tick - 1).rem_euclid(200) as usize],
            pred_pos[sample_tick.rem_euclid(200) as usize],
            sample_intra,
        );
    }

    (pos, base_smooth_tick, base_smooth_intra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freeze_mix_amount_smoothly_drops_and_recovers() {
        let m_frozen = freeze_mix_amount(true, 25, 0, 50, 25);
        assert!((m_frozen - 0.0).abs() < 1e-6);

        let m_unfreezing = freeze_mix_amount(true, 25, 15, 50, 25);
        assert!((m_unfreezing - 0.6).abs() < 1e-6);

        let m_disabled = freeze_mix_amount(false, 25, 0, 50, 25);
        assert!((m_disabled - 1.0).abs() < 1e-6);
    }

    #[test]
    fn effective_margin_overrides_only_when_enabled_and_frozen() {
        let mut cfg = ExtentedConfig::default();
        cfg.pred_margin_in_freeze = 1;
        cfg.pred_margin_in_freeze_amount = 42;
        assert_eq!(effective_prediction_margin(10, &cfg, false), 10);
        assert_eq!(effective_prediction_margin(10, &cfg, true), 42);
    }
}
