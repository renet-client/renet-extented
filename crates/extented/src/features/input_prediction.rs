//! Unified multi-client input prediction, trajectory interpolation, adaptive jitter,
//! boundary safety filters, and safe hook sampling.

use renet_game::gamecore::{HOOK_GRABBED, HOOK_IDLE, HOOK_RETRACTED};
use renet_game::vmath::{Vec2, distance, mix, mix_f32};

use crate::config::ExtentedConfig;

pub const INPUT_PRED_OFF: i32 = 0;
pub const INPUT_PRED_TCLIENT: i32 = 1;
pub const INPUT_PRED_BEST: i32 = 2;
pub const INPUT_PRED_SAIKO: i32 = 3;
pub const INPUT_PRED_DELTA: i32 = 4;
pub const INPUT_PRED_F: i32 = 5;
pub const INPUT_PRED_CLOUD: i32 = 6;
pub const INPUT_PRED_MEOW: i32 = 7;
pub const INPUT_PRED_SNOW: i32 = 8;
pub const INPUT_PRED_NEXT: i32 = 9;
pub const INPUT_PRED_ACLIENT: i32 = 10;
pub const INPUT_PRED_AX30: i32 = 11;
pub const INPUT_PRED_AXV2: i32 = 12;
pub const INPUT_PRED_AXV3: i32 = 13;

pub const INTERP_AUTO: i32 = 0;
pub const INTERP_LINEAR: i32 = 1;
pub const INTERP_CUBIC: i32 = 2;
pub const INTERP_SMOOTH: i32 = 3;
pub const INTERP_CATMULL_ROM: i32 = 4;
pub const INTERP_MONOTONE_HERMITE: i32 = 5;
pub const INTERP_HARMONIC_PCHIP: i32 = 6;

pub const JITTER_OFF: i32 = 0;
pub const JITTER_AUTO: i32 = 1;
pub const JITTER_PING_VAR: i32 = 2;
pub const JITTER_RTT_SNAP: i32 = 3;
pub const JITTER_EWMA_LOSS: i32 = 4;

pub const BOUNDARY_OFF: i32 = 0;
pub const BOUNDARY_AUTO: i32 = 1;
pub const BOUNDARY_LINE: i32 = 2;
pub const BOUNDARY_BINARY: i32 = 3;
pub const BOUNDARY_AXIS_SLIDE: i32 = 4;

pub const OTHERS_IMMEDIATE_AUTO: i32 = 0;
pub const OTHERS_IMMEDIATE_ALWAYS: i32 = 1;
pub const OTHERS_IMMEDIATE_NEVER: i32 = 2;

const RING_LEN: usize = 200;

/// Per-client prediction ring buffer sampled across predicted ticks.
#[derive(Clone, Debug)]
pub struct ClientPredRing {
    pub vel: Box<[Vec2; RING_LEN]>,
    pub hook_pos: Box<[Vec2; RING_LEN]>,
    pub hook_state: Box<[i32; RING_LEN]>,
    pub hooked_player: Box<[i32; RING_LEN]>,
    pub frozen: Box<[u8; RING_LEN]>,
    pub max_pred_tick: i32,
    pub first_pred_freeze_tick: i32,
}

impl Default for ClientPredRing {
    fn default() -> Self {
        Self {
            vel: Box::new([Vec2::default(); RING_LEN]),
            hook_pos: Box::new([Vec2::default(); RING_LEN]),
            hook_state: Box::new([0; RING_LEN]),
            hooked_player: Box::new([-1; RING_LEN]),
            frozen: Box::new([0; RING_LEN]),
            max_pred_tick: -1,
            first_pred_freeze_tick: -1,
        }
    }
}

impl ClientPredRing {
    pub fn reset(&mut self) {
        self.vel.fill(Vec2::default());
        self.hook_pos.fill(Vec2::default());
        self.hook_state.fill(0);
        self.hooked_player.fill(-1);
        self.frozen.fill(0);
        self.max_pred_tick = -1;
        self.first_pred_freeze_tick = -1;
    }

    pub fn record(
        &mut self,
        tick: i32,
        vel: Vec2,
        hook_pos: Vec2,
        hook_state: i32,
        hooked_player: i32,
        frozen: bool,
    ) {
        let slot = tick.rem_euclid(RING_LEN as i32) as usize;
        self.vel[slot] = vel;
        self.hook_pos[slot] = hook_pos;
        self.hook_state[slot] = hook_state;
        self.hooked_player[slot] = hooked_player;
        self.frozen[slot] = u8::from(frozen);
        if tick > self.max_pred_tick {
            self.max_pred_tick = tick;
        }
        if frozen && (self.first_pred_freeze_tick < 0 || tick < self.first_pred_freeze_tick) {
            self.first_pred_freeze_tick = tick;
        }
    }
}

/// Passive network timing tracker driving adaptive jitter compensation (`aX30`/`aXv2`/`aXv3`).
#[derive(Clone, Debug)]
pub struct NetworkTimingTracker {
    ping_ring: [i32; 16],
    ping_idx: usize,
    ping_count: usize,
    ping_sum: i64,
    ping_sq_sum: i64,
    last_ping_sample: i32,

    rtt_ring: [f32; 64],
    timing_idx: usize,
    timing_count: usize,
    rtt_sum: f64,
    rtt_sq_sum: f64,
    tight_margin_count: usize,

    snap_jitter_ring: [f32; 64],
    snap_idx: usize,
    snap_count: usize,
    snap_jitter_sq_sum: f64,
    last_snap_ticks: i64,
    last_snap_dummy: i32,

    srtt_ms: f32,
    rtt_var_ms: f32,
    late_pressure_ema: f32,
    ewma_timing_samples: usize,
    snap_jitter_ema_ms: f32,
    ewma_snap_samples: usize,
    ping_mean_ms: f32,
    ping_var_ms: f32,
    ewma_ping_samples: usize,
    packet_loss_ema: f32,
    loss_deltas: [u8; 64],
    loss_idx: usize,
    loss_count: usize,
    loss_delta_sum: i32,
    loss_odd_count: i32,

    target_v2_ticks: f32,
    smoothed_v2_ticks: f32,
    target_v3_local_ticks: f32,
    smoothed_v3_local_ticks: f32,
    target_v3_others_ticks: f32,
    smoothed_v3_others_ticks: f32,
    initialized: bool,
}

impl Default for NetworkTimingTracker {
    fn default() -> Self {
        Self {
            ping_ring: [0; 16],
            ping_idx: 0,
            ping_count: 0,
            ping_sum: 0,
            ping_sq_sum: 0,
            last_ping_sample: -1,
            rtt_ring: [0.0; 64],
            timing_idx: 0,
            timing_count: 0,
            rtt_sum: 0.0,
            rtt_sq_sum: 0.0,
            tight_margin_count: 0,
            snap_jitter_ring: [0.0; 64],
            snap_idx: 0,
            snap_count: 0,
            snap_jitter_sq_sum: 0.0,
            last_snap_ticks: 0,
            last_snap_dummy: -1,
            srtt_ms: 0.0,
            rtt_var_ms: 0.0,
            late_pressure_ema: 0.0,
            ewma_timing_samples: 0,
            snap_jitter_ema_ms: 0.0,
            ewma_snap_samples: 0,
            ping_mean_ms: 0.0,
            ping_var_ms: 0.0,
            ewma_ping_samples: 0,
            packet_loss_ema: 0.0,
            loss_deltas: [0; 64],
            loss_idx: 0,
            loss_count: 0,
            loss_delta_sum: 0,
            loss_odd_count: 0,
            target_v2_ticks: 0.0,
            smoothed_v2_ticks: 0.0,
            target_v3_local_ticks: 0.0,
            smoothed_v3_local_ticks: 0.0,
            target_v3_others_ticks: 0.0,
            smoothed_v3_others_ticks: 0.0,
            initialized: false,
        }
    }
}

impl NetworkTimingTracker {
    pub fn jitter_ms(&self) -> f32 {
        self.snap_jitter_ema_ms
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update_ping_sample(&mut self, ping_ms: i32) {
        if !(1..=2000).contains(&ping_ms) {
            return;
        }
        if ping_ms == self.last_ping_sample && self.ewma_ping_samples >= 4 {
            return;
        }
        self.last_ping_sample = ping_ms;

        if self.ping_count == self.ping_ring.len() {
            let old = i64::from(self.ping_ring[self.ping_idx]);
            self.ping_sum -= old;
            self.ping_sq_sum -= old * old;
        } else {
            self.ping_count += 1;
        }
        self.ping_ring[self.ping_idx] = ping_ms;
        self.ping_idx = (self.ping_idx + 1) % self.ping_ring.len();
        self.ping_sum += i64::from(ping_ms);
        self.ping_sq_sum += i64::from(ping_ms) * i64::from(ping_ms);

        let pf = ping_ms as f32;
        if self.ewma_ping_samples == 0 {
            self.ping_mean_ms = pf;
            self.ping_var_ms = 0.0;
        } else {
            let diff = (pf - self.ping_mean_ms).clamp(-120.0, 120.0);
            self.ping_var_ms = 0.85 * self.ping_var_ms + 0.15 * diff.abs();
            self.ping_mean_ms += 0.15 * diff;
        }
        if self.ewma_ping_samples < 32 {
            self.ewma_ping_samples += 1;
        }
        self.recompute_targets();
    }

    pub fn update_input_timing(&mut self, rtt_ms: f32, input_margin_ms: f32) {
        if !rtt_ms.is_finite() || rtt_ms <= 0.0 || rtt_ms > 2000.0 {
            return;
        }
        let margin = if input_margin_ms.is_finite() {
            input_margin_ms
        } else {
            0.0
        };

        if self.timing_count == self.rtt_ring.len() {
            let old = f64::from(self.rtt_ring[self.timing_idx]);
            self.rtt_sum -= old;
            self.rtt_sq_sum -= old * old;
            if self.tight_margin_count > 0 && self.rtt_ring[self.timing_idx] < 0.0 {
                self.tight_margin_count -= 1;
            }
        } else {
            self.timing_count += 1;
        }
        self.rtt_ring[self.timing_idx] = rtt_ms;
        self.timing_idx = (self.timing_idx + 1) % self.rtt_ring.len();
        self.rtt_sum += f64::from(rtt_ms);
        self.rtt_sq_sum += f64::from(rtt_ms) * f64::from(rtt_ms);

        let is_tight = if margin < 4.0 { 1.0 } else { 0.0 };
        if self.ewma_timing_samples == 0 {
            self.srtt_ms = rtt_ms;
            self.rtt_var_ms = 0.0;
            self.late_pressure_ema = is_tight;
        } else {
            let raw_diff = rtt_ms - self.srtt_ms;
            let max_spike = if self.ewma_timing_samples >= 6 {
                (3.0 * self.rtt_var_ms).max(25.0)
            } else {
                250.0
            };
            let clamped = raw_diff.clamp(-max_spike, max_spike);
            self.rtt_var_ms = 0.875 * self.rtt_var_ms + 0.125 * clamped.abs();
            self.srtt_ms += 0.125 * clamped;
            self.late_pressure_ema = 0.9375 * self.late_pressure_ema + 0.0625 * is_tight;
        }
        if margin < 4.0 {
            self.tight_margin_count = (self.tight_margin_count + 1).min(self.timing_count);
        }
        if self.ewma_timing_samples < 64 {
            self.ewma_timing_samples += 1;
        }
        self.recompute_targets();
    }

    pub fn update_snapshot_arrival(
        &mut self,
        now_ticks: i64,
        freq: i64,
        tick_delta: i32,
        tick_speed: i32,
        dummy: i32,
    ) {
        if freq <= 0 || tick_speed <= 0 || now_ticks <= 0 {
            return;
        }
        if dummy != self.last_snap_dummy {
            self.last_snap_dummy = dummy;
            if self.last_snap_ticks > 0 && tick_delta > 0 {
            let capped = tick_delta.min(self.loss_deltas.len() as i32) as u8;
            if self.loss_count == self.loss_deltas.len() {
                let old = self.loss_deltas[self.loss_idx];
                self.loss_delta_sum -= i32::from(old);
                if (old & 1) != 0 {
                    self.loss_odd_count -= 1;
                }
            } else {
                self.loss_count += 1;
            }
            self.loss_deltas[self.loss_idx] = capped;
            self.loss_delta_sum += i32::from(capped);
            if (capped & 1) != 0 {
                self.loss_odd_count += 1;
            }
            self.loss_idx = (self.loss_idx + 1) % self.loss_deltas.len();

            if self.loss_count >= 4 {
                let snap_interval = if self.loss_odd_count == 0 { 2 } else { 1 };
                let expected = (self.loss_delta_sum / snap_interval).max(1);
                let received = self.loss_count as i32;
                let loss_pct = ((expected - received).max(0) as f32 / expected as f32) * 100.0;
                self.packet_loss_ema = 0.90 * self.packet_loss_ema + 0.10 * loss_pct.clamp(0.0, 100.0);
                self.recompute_targets();
            }
        }
        self.last_snap_ticks = now_ticks;
            return;
        }
        if self.last_snap_ticks > 0 && (1..=10).contains(&tick_delta) {
            let dt_ms = ((now_ticks - self.last_snap_ticks) as f64 * 1000.0 / freq as f64) as f32;
            let expected_ms = (1000.0 * tick_delta as f32) / tick_speed as f32;
            let abs_jitter = (dt_ms - expected_ms).abs();
            if abs_jitter.is_finite() && abs_jitter < 250.0 {
                if self.snap_count == self.snap_jitter_ring.len() {
                    let old = f64::from(self.snap_jitter_ring[self.snap_idx]);
                    self.snap_jitter_sq_sum -= old * old;
                } else {
                    self.snap_count += 1;
                }
                self.snap_jitter_ring[self.snap_idx] = abs_jitter;
                self.snap_idx = (self.snap_idx + 1) % self.snap_jitter_ring.len();
                self.snap_jitter_sq_sum += f64::from(abs_jitter) * f64::from(abs_jitter);

                let clamped = if self.ewma_snap_samples >= 6 {
                    abs_jitter.min((3.0 * self.snap_jitter_ema_ms).max(25.0))
                } else {
                    abs_jitter.min(120.0)
                };
                self.snap_jitter_ema_ms = if self.ewma_snap_samples == 0 {
                    clamped
                } else {
                    0.875 * self.snap_jitter_ema_ms + 0.125 * clamped
                };
                if self.ewma_snap_samples < 64 {
                    self.ewma_snap_samples += 1;
                }
                self.recompute_targets();
            }
        }
        if self.last_snap_ticks > 0 && tick_delta > 0 {
            let capped = tick_delta.min(self.loss_deltas.len() as i32) as u8;
            if self.loss_count == self.loss_deltas.len() {
                let old = self.loss_deltas[self.loss_idx];
                self.loss_delta_sum -= i32::from(old);
                if (old & 1) != 0 {
                    self.loss_odd_count -= 1;
                }
            } else {
                self.loss_count += 1;
            }
            self.loss_deltas[self.loss_idx] = capped;
            self.loss_delta_sum += i32::from(capped);
            if (capped & 1) != 0 {
                self.loss_odd_count += 1;
            }
            self.loss_idx = (self.loss_idx + 1) % self.loss_deltas.len();

            if self.loss_count >= 4 {
                let snap_interval = if self.loss_odd_count == 0 { 2 } else { 1 };
                let expected = (self.loss_delta_sum / snap_interval).max(1);
                let received = self.loss_count as i32;
                let loss_pct = ((expected - received).max(0) as f32 / expected as f32) * 100.0;
                self.packet_loss_ema = 0.90 * self.packet_loss_ema + 0.10 * loss_pct.clamp(0.0, 100.0);
                self.recompute_targets();
            }
        }
        self.last_snap_ticks = now_ticks;
    }

    pub fn update_packet_loss(&mut self, loss_percent: f32) {
        if !loss_percent.is_finite() {
            return;
        }
        let clamped = loss_percent.clamp(0.0, 100.0);
        self.packet_loss_ema = 0.90 * self.packet_loss_ema + 0.10 * clamped;
        self.recompute_targets();
    }

    pub fn advance_frame(&mut self, frame_dt: f32) {
        if !frame_dt.is_finite() || frame_dt <= 0.0 {
            return;
        }
        let dt = frame_dt.min(0.1);
        if !self.initialized {
            self.smoothed_v2_ticks = self.target_v2_ticks;
            self.smoothed_v3_local_ticks = self.target_v3_local_ticks;
            self.smoothed_v3_others_ticks = self.target_v3_others_ticks;
            self.initialized = true;
            return;
        }
        let alpha = 1.0 - (-dt / 0.25).exp();
        let max_step = 0.08 * dt;
        let step = |cur: f32, target: f32, cap: f32| -> f32 {
            let delta = ((target - cur) * alpha).clamp(-max_step, max_step);
            (cur + delta).clamp(0.0, cap)
        };
        self.smoothed_v2_ticks = step(self.smoothed_v2_ticks, self.target_v2_ticks, 0.35);
        self.smoothed_v3_local_ticks =
            step(self.smoothed_v3_local_ticks, self.target_v3_local_ticks, 0.35);
        self.smoothed_v3_others_ticks =
            step(self.smoothed_v3_others_ticks, self.target_v3_others_ticks, 0.25);
    }

    pub fn ping_variance_offset(&self) -> f32 {
        if self.ping_count < 4 {
            return 0.0;
        }
        let inv = 1.0 / self.ping_count as f64;
        let avg = self.ping_sum as f64 * inv;
        let var = (self.ping_sq_sum as f64 * inv) - avg * avg;
        let delta = var.max(0.0).sqrt() as f32;
        if delta.is_finite() {
            (delta * 0.05).clamp(0.0, 0.35)
        } else {
            0.0
        }
    }

    pub fn rtt_snap_offset(&self) -> f32 {
        if self.initialized {
            self.smoothed_v2_ticks
        } else {
            self.target_v2_ticks
        }
    }

    pub fn ewma_loss_offset(&self, for_others: bool) -> f32 {
        if for_others {
            if self.initialized {
                self.smoothed_v3_others_ticks
            } else {
                self.target_v3_others_ticks
            }
        } else if self.initialized {
            self.smoothed_v3_local_ticks
        } else {
            self.target_v3_local_ticks
        }
    }

    pub fn adaptive_offset(&self, mode: i32, for_others: bool) -> f32 {
        match mode {
            JITTER_PING_VAR => self.ping_variance_offset(),
            JITTER_RTT_SNAP => self.rtt_snap_offset(),
            JITTER_EWMA_LOSS => self.ewma_loss_offset(for_others),
            _ => 0.0,
        }
    }

    fn recompute_targets(&mut self) {
        self.target_v2_ticks = self.compute_v2_target();
        let (local, others) = self.compute_v3_targets();
        self.target_v3_local_ticks = local;
        self.target_v3_others_ticks = others;
    }

    fn compute_v2_target(&self) -> f32 {
        let mut rtt_std = 0.0f32;
        let mut late_pressure = 0.0f32;
        let has_timing = self.timing_count >= 6;
        if has_timing {
            let inv = 1.0 / self.timing_count as f64;
            let mean = self.rtt_sum * inv;
            let var = (self.rtt_sq_sum * inv) - mean * mean;
            rtt_std = var.max(0.0).sqrt() as f32;
            late_pressure = self.tight_margin_count as f32 / self.timing_count as f32;
        }
        let snap_std = if self.snap_count >= 6 {
            (self.snap_jitter_sq_sum / self.snap_count as f64).max(0.0).sqrt() as f32
        } else {
            0.0
        };
        if has_timing || self.snap_count >= 6 {
            let combined = if has_timing {
                0.70 * rtt_std + 0.30 * snap_std
            } else {
                snap_std
            };
            let target = (combined / 20.0) * 0.65 + late_pressure * 0.18;
            return if target.is_finite() {
                target.clamp(0.0, 0.35)
            } else {
                0.0
            };
        }
        if self.ping_count < 4 {
            return 0.0;
        }
        let inv = 1.0 / self.ping_count as f64;
        let avg = self.ping_sum as f64 * inv;
        let delta = ((self.ping_sq_sum as f64 * inv) - avg * avg).max(0.0).sqrt() as f32;
        if delta.is_finite() {
            ((delta / 20.0) * 0.65).clamp(0.0, 0.35)
        } else {
            0.0
        }
    }

    fn compute_v3_targets(&self) -> (f32, f32) {
        let has_timing = self.ewma_timing_samples >= 6;
        let has_snap = self.ewma_snap_samples >= 6;
        let loss_ticks = (self.packet_loss_ema * 0.005).clamp(0.0, 0.10);

        let local = if has_timing || has_snap {
            let combined = if has_timing {
                0.70 * self.rtt_var_ms + 0.30 * self.snap_jitter_ema_ms
            } else {
                self.snap_jitter_ema_ms
            };
            let margin_ticks = if has_timing {
                self.late_pressure_ema * 0.18
            } else {
                0.0
            };
            (combined / 20.0) * 0.65 + margin_ticks + loss_ticks
        } else if self.ewma_ping_samples >= 4 {
            (self.ping_var_ms / 20.0) * 0.65 + loss_ticks
        } else {
            0.0
        };

        let others = if has_snap {
            (self.snap_jitter_ema_ms / 20.0) * 0.65 + loss_ticks
        } else if self.ewma_ping_samples >= 4 {
            (self.ping_var_ms / 20.0) * 0.45 + loss_ticks
        } else {
            0.0
        };

        (
            if local.is_finite() { local.clamp(0.0, 0.35) } else { 0.0 },
            if others.is_finite() { others.clamp(0.0, 0.25) } else { 0.0 },
        )
    }
}

/// Resolves the effective trajectory interpolation profile for the active config.
pub fn resolve_interp(cfg: &ExtentedConfig) -> i32 {
    let manual = cfg.input_pred_interp.clamp(INTERP_AUTO, INTERP_HARMONIC_PCHIP);
    if manual != INTERP_AUTO {
        return manual;
    }
    match cfg.active_input_pred_mode() {
        INPUT_PRED_BEST | INPUT_PRED_ACLIENT => cfg.input_pred_interp_curve.clamp(1, 3),
        INPUT_PRED_AX30 => INTERP_CATMULL_ROM,
        INPUT_PRED_AXV2 => INTERP_MONOTONE_HERMITE,
        INPUT_PRED_AXV3 => INTERP_HARMONIC_PCHIP,
        _ => INTERP_LINEAR,
    }
}

/// Resolves the effective adaptive jitter mode for the active config.
pub fn resolve_jitter_mode(cfg: &ExtentedConfig) -> i32 {
    let manual = cfg.input_adaptive_jitter.clamp(JITTER_OFF, JITTER_EWMA_LOSS);
    if manual != JITTER_AUTO {
        return manual;
    }
    match cfg.active_input_pred_mode() {
        INPUT_PRED_AX30 => JITTER_PING_VAR,
        INPUT_PRED_AXV2 => JITTER_RTT_SNAP,
        INPUT_PRED_AXV3 => JITTER_EWMA_LOSS,
        _ => JITTER_OFF,
    }
}

/// Resolves the effective boundary safety filter for the active config.
pub fn resolve_boundary_mode(cfg: &ExtentedConfig) -> i32 {
    let manual = cfg.input_boundary_filter.clamp(BOUNDARY_OFF, BOUNDARY_AXIS_SLIDE);
    if manual != BOUNDARY_AUTO {
        return manual;
    }
    match cfg.active_input_pred_mode() {
        INPUT_PRED_AX30 => BOUNDARY_LINE,
        INPUT_PRED_AXV2 => BOUNDARY_BINARY,
        INPUT_PRED_AXV3 => BOUNDARY_AXIS_SLIDE,
        _ => BOUNDARY_OFF,
    }
}

/// Whether remote players skip `SmoothTick` correction smoothing when predicted ahead.
pub fn immediate_others(cfg: &ExtentedConfig) -> bool {
    match cfg.input_others_immediate.clamp(OTHERS_IMMEDIATE_AUTO, OTHERS_IMMEDIATE_NEVER) {
        OTHERS_IMMEDIATE_ALWAYS => true,
        OTHERS_IMMEDIATE_NEVER => false,
        _ => matches!(
            cfg.active_input_pred_mode(),
            INPUT_PRED_BEST
                | INPUT_PRED_SAIKO
                | INPUT_PRED_DELTA
                | INPUT_PRED_CLOUD
                | INPUT_PRED_ACLIENT
                | INPUT_PRED_AX30
                | INPUT_PRED_AXV2
                | INPUT_PRED_AXV3
        ),
    }
}

/// Whether `dummy_fast_input` redirects dummy input during overrun ticks.
pub fn allows_dummy_fast_input(cfg: &ExtentedConfig) -> bool {
    !matches!(
        cfg.active_input_pred_mode(),
        INPUT_PRED_SAIKO | INPUT_PRED_NEXT
    )
}

/// Extra trajectory lookahead ticks beyond the target sample tick.
pub fn self_lookahead_ticks(cfg: &ExtentedConfig) -> i32 {
    match cfg.active_input_pred_mode() {
        INPUT_PRED_NEXT | INPUT_PRED_AX30 | INPUT_PRED_AXV2 | INPUT_PRED_AXV3 => 1,
        _ => 0,
    }
}

/// Computes the base movement prediction offset in ticks before adaptive jitter.
pub fn base_move_offset_ticks(
    cfg: &ExtentedConfig,
    for_others: bool,
    received_preinput: bool,
) -> f32 {
    let mode = cfg.active_input_pred_mode();
    if mode == INPUT_PRED_OFF {
        return 0.0;
    }
    if for_others {
        if cfg.input_others_enabled() == 0 {
            return 0.0;
        }
        if mode == INPUT_PRED_CLOUD && !received_preinput {
            return 0.0;
        }
        if cfg.input_others_separate != 0 {
            return offset_from_mode_units(
                mode,
                cfg.input_others_amount_ms,
                cfg.input_others_amount_ticks,
                cfg,
            );
        }
        if mode == INPUT_PRED_CLOUD {
            return 1.0;
        }
    }

    offset_from_mode_units(mode, cfg.fast_input_amount, cfg.input_pred_amount_ticks, cfg)
}

fn offset_from_mode_units(
    mode: i32,
    ms_val: i32,
    ticks_x100: i32,
    cfg: &ExtentedConfig,
) -> f32 {
    match mode {
        INPUT_PRED_OFF => 0.0,
        INPUT_PRED_TCLIENT => ms_val.clamp(1, 100) as f32 / 20.0,
        INPUT_PRED_F => cfg.input_f_amount.clamp(0, 5000) as f32 / 1000.0,
        INPUT_PRED_BEST => {
            let mut offset = ticks_x100.clamp(0, 1000) as f32 / 100.0;
            if cfg.input_best_smoothing > 0 {
                offset *= 1.0 - (cfg.input_best_smoothing.clamp(0, 100) as f32 / 200.0);
            }
            if cfg.input_latency_comp > 0 {
                offset *= 1.0 + (cfg.input_latency_comp.clamp(0, 50) as f32 / 100.0);
            }
            offset
        }
        INPUT_PRED_ACLIENT => {
            let mut offset = ticks_x100.clamp(0, 1000) as f32 / 100.0;
            if cfg.input_latency_comp > 0 {
                offset *= 1.0 + (cfg.input_latency_comp.clamp(0, 50) as f32 / 100.0);
            }
            offset
        }
        INPUT_PRED_SAIKO
        | INPUT_PRED_DELTA
        | INPUT_PRED_CLOUD
        | INPUT_PRED_MEOW
        | INPUT_PRED_SNOW
        | INPUT_PRED_NEXT => ticks_x100.clamp(0, 500) as f32 / 100.0,
        INPUT_PRED_AX30 | INPUT_PRED_AXV2 | INPUT_PRED_AXV3 => {
            ticks_x100.clamp(0, 1000) as f32 / 100.0
        }
        _ => 0.0,
    }
}

/// Computes full movement offset in ticks including adaptive jitter compensation.
pub fn effective_move_offset_ticks(
    cfg: &ExtentedConfig,
    timing: &NetworkTimingTracker,
    for_others: bool,
    received_preinput: bool,
) -> f32 {
    let base = base_move_offset_ticks(cfg, for_others, received_preinput);
    if base <= 0.0 {
        return 0.0;
    }
    let jitter_mode = resolve_jitter_mode(cfg);
    let adaptive = timing.adaptive_offset(jitter_mode, for_others);
    (base + adaptive).max(0.0)
}

/// Computes hook prediction offset in ticks (honoring split-hook settings).
pub fn effective_hook_offset_ticks(
    cfg: &ExtentedConfig,
    timing: &NetworkTimingTracker,
    for_others: bool,
    received_preinput: bool,
) -> f32 {
    let mode = cfg.active_input_pred_mode();
    if mode == INPUT_PRED_OFF {
        return 0.0;
    }
    if !for_others && cfg.input_split_hook != 0 {
        let base = if mode == INPUT_PRED_TCLIENT {
            cfg.input_hook_amount_ms.clamp(1, 100) as f32 / 20.0
        } else {
            cfg.input_hook_amount_ticks.clamp(0, 3000) as f32 / 100.0
        };
        if base <= 0.0 {
            return 0.0;
        }
        return (base + timing.adaptive_offset(resolve_jitter_mode(cfg), false)).max(0.0);
    }
    effective_move_offset_ticks(cfg, timing, for_others, received_preinput)
}

/// Ceil-rounded whole simulation ticks required for prediction horizon.
pub fn prediction_ticks_ceil(offset_ticks: f32) -> i32 {
    if !offset_ticks.is_finite() || offset_ticks <= 0.0 {
        return 0;
    }
    offset_ticks.ceil() as i32
}

/// Advances `(tick, intra)` by `offset_ticks` cleanly across tick boundaries.
pub fn apply_tick_offset(offset_ticks: f32, tick: &mut i32, intra: &mut f32) {
    if !offset_ticks.is_finite() || offset_ticks <= 0.0 || !intra.is_finite() {
        return;
    }
    let clamped_intra = intra.clamp(0.0, 0.9999);
    let shifted = clamped_intra + offset_ticks;
    let whole = shifted.floor() as i32;
    *tick += whole;
    *intra = (shifted - whole as f32).clamp(0.0, 0.9999);
}

/// Evaluates interpolated position along `(p_prev, p0, p1, p_next)` using `interp`.
#[allow(clippy::too_many_arguments)]
pub fn eval_trajectory(
    interp: i32,
    p_prev: Vec2,
    p0: Vec2,
    p1: Vec2,
    p_next: Vec2,
    vel0: Vec2,
    vel1: Vec2,
    fraction: f32,
) -> Vec2 {
    let t = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let seg_dist = distance(p0, p1);
    if seg_dist > 320.0 {
        return p1;
    }
    match interp {
        INTERP_CUBIC => {
            let cubic = 3.0 * t * t - 2.0 * t * t * t;
            mix(p0, p1, cubic)
        }
        INTERP_SMOOTH => {
            let cubic = 3.0 * t * t - 2.0 * t * t * t;
            let w = (seg_dist / 1000.0).clamp(0.0, 1.0);
            mix(p0, p1, mix_f32(t, cubic, w))
        }
        INTERP_CATMULL_ROM => eval_catmull_rom(p_prev, p0, p1, p_next, t),
        INTERP_MONOTONE_HERMITE => {
            if seg_dist > 256.0 {
                return mix(p0, p1, t);
            }
            Vec2::new(
                eval_monotone_hermite_1d(p_prev.x, p0.x, p1.x, p_next.x, vel0.x, vel1.x, t),
                eval_monotone_hermite_1d(p_prev.y, p0.y, p1.y, p_next.y, vel0.y, vel1.y, t),
            )
        }
        INTERP_HARMONIC_PCHIP => {
            if seg_dist > 256.0 {
                return mix(p0, p1, t);
            }
            Vec2::new(
                eval_harmonic_pchip_1d(p_prev.x, p0.x, p1.x, p_next.x, vel0.x, vel1.x, t),
                eval_harmonic_pchip_1d(p_prev.y, p0.y, p1.y, p_next.y, vel0.y, vel1.y, t),
            )
        }
        _ => mix(p0, p1, t),
    }
}

fn eval_catmull_rom(p_prev: Vec2, p0: Vec2, p1: Vec2, p_next: Vec2, t: f32) -> Vec2 {
    if distance(p0, p1) > 256.0 || distance(p_prev, p0) > 256.0 || distance(p1, p_next) > 256.0 {
        return mix(p0, p1, t);
    }
    let c3 = (p0 - p1) * 1.5 + (p_next - p_prev) * 0.5;
    let c2 = p_prev - p0 * 2.5 + p1 * 2.0 - p_next * 0.5;
    let c1 = (p1 - p_prev) * 0.5;
    ((c3 * t + c2) * t + c1) * t + p0
}

fn eval_monotone_hermite_1d(
    p_prev: f32,
    p0: f32,
    p1: f32,
    p_next: f32,
    v0: f32,
    v1: f32,
    t: f32,
) -> f32 {
    let delta = p1 - p0;
    if delta.abs() < 1e-4 {
        return p0;
    }
    let d_prev = p0 - p_prev;
    let d_next = p_next - p1;
    let mut m0 = if d_prev * delta > 0.0 {
        0.5 * (d_prev + delta)
    } else if d_prev * delta < 0.0 {
        0.0
    } else {
        delta
    };
    let mut m1 = if delta * d_next > 0.0 {
        0.5 * (delta + d_next)
    } else if delta * d_next < 0.0 {
        0.0
    } else {
        delta
    };
    if v0.is_finite() && v1.is_finite() {
        m0 = 0.65 * m0 + 0.35 * v0;
        m1 = 0.65 * m1 + 0.35 * v1;
    }
    eval_hermite_clamped(p0, p1, delta, m0, m1, t)
}

fn eval_harmonic_pchip_1d(
    p_prev: f32,
    p0: f32,
    p1: f32,
    p_next: f32,
    v0: f32,
    v1: f32,
    t: f32,
) -> f32 {
    let delta = p1 - p0;
    if delta.abs() < 1e-4 {
        return p0;
    }
    let d_prev = p0 - p_prev;
    let d_next = p_next - p1;
    let mut m0 = if d_prev * delta > 0.0 {
        (2.0 * d_prev * delta) / (d_prev + delta)
    } else {
        0.0
    };
    let mut m1 = if delta * d_next > 0.0 {
        (2.0 * delta * d_next) / (delta + d_next)
    } else {
        0.0
    };
    if v0.is_finite() && v1.is_finite() {
        if m0 != 0.0 && v0 * delta > 0.0 {
            let (lo, hi) = ((0.5 * m0).min(1.5 * m0), (0.5 * m0).max(1.5 * m0));
            m0 = 0.70 * m0 + 0.30 * v0.clamp(lo, hi);
        }
        if m1 != 0.0 && v1 * delta > 0.0 {
            let (lo, hi) = ((0.5 * m1).min(1.5 * m1), (0.5 * m1).max(1.5 * m1));
            m1 = 0.70 * m1 + 0.30 * v1.clamp(lo, hi);
        }
    }
    eval_hermite_clamped(p0, p1, delta, m0, m1, t)
}

fn eval_hermite_clamped(p0: f32, p1: f32, delta: f32, mut m0: f32, mut m1: f32, t: f32) -> f32 {
    if m0 * delta <= 0.0 {
        m0 = 0.0;
    }
    if m1 * delta <= 0.0 {
        m1 = 0.0;
    }
    let inv = 1.0 / delta;
    let alpha = m0 * inv;
    let beta = m1 * inv;
    let r_sq = alpha * alpha + beta * beta;
    if r_sq > 9.0 {
        let tau = 3.0 / r_sq.sqrt();
        m0 = tau * alpha * delta;
        m1 = tau * beta * delta;
    }
    let c3 = 2.0 * (p0 - p1) + m0 + m1;
    let c2 = 3.0 * (p1 - p0) - 2.0 * m0 - m1;
    ((c3 * t + c2) * t + m0) * t + p0
}

/// Evaluates `F` mode smoothed velocity residual extrapolation.
#[derive(Clone, Debug, Default)]
pub struct FModeSmoother {
    offset: Vec2,
    init: bool,
    last_tick: i32,
    last_time: f32,
}

impl FModeSmoother {
    pub fn sample(
        &mut self,
        pred_pos: &[Vec2; RING_LEN],
        pred_tick: &[i32; RING_LEN],
        fallback_pos: Vec2,
        pred_game_tick: i32,
        prev_game_tick: i32,
        game_tick: i32,
        pred_intra: f32,
        local_time: f32,
        amount_ticks: f32,
    ) -> Vec2 {
        let whole_ticks = amount_ticks.trunc() as i32;
        let safe_horizon = whole_ticks.min(2);
        let safe_tick = pred_game_tick + safe_horizon;
        let extra_time = amount_ticks - safe_horizon as f32;
        let max_valid = pred_game_tick + amount_ticks.ceil() as i32;

        if safe_tick <= 0
            || pred_tick[(safe_tick - 1).rem_euclid(RING_LEN as i32) as usize] < prev_game_tick
            || pred_tick[safe_tick.rem_euclid(RING_LEN as i32) as usize] > max_valid
        {
            self.init = false;
            return fallback_pos;
        }

        let p0 = pred_pos[(safe_tick - 1).rem_euclid(RING_LEN as i32) as usize];
        let p1 = pred_pos[safe_tick.rem_euclid(RING_LEN as i32) as usize];
        let mut extrap_vel = p1 - p0;
        if safe_horizon >= 2 && extra_time > 0.0 {
            let prev_prev = safe_tick - 2;
            if pred_tick[prev_prev.rem_euclid(RING_LEN as i32) as usize] >= prev_game_tick {
                extrap_vel = (p1 - pred_pos[prev_prev.rem_euclid(RING_LEN as i32) as usize]) * 0.5;
            }
        }
        let base_pos = mix(p0, p1, pred_intra);
        if extra_time <= 0.0 {
            self.init = false;
            return base_pos;
        }

        let raw_offset = extrap_vel * extra_time;
        let valid_prev = self.init && self.last_tick >= game_tick - 3;
        let smoothed = if valid_prev {
            let alpha_ref = 1.0 / (1.0 + extra_time * 0.5);
            let ref_dt = 1.0 / 144.0;
            let tau = -ref_dt / (1.0 - alpha_ref).max(0.0001).ln();
            let dt = (local_time - self.last_time).clamp(0.0, 0.1);
            let alpha = 1.0 - (-dt / tau).exp();
            mix(self.offset, raw_offset, alpha)
        } else {
            raw_offset
        };

        self.offset = smoothed;
        self.init = true;
        self.last_tick = game_tick;
        self.last_time = local_time;
        base_pos + smoothed
    }
}

/// Filters extrapolated target position so tees do not visually enter walls or freeze.
pub fn filter_boundary(
    mode: i32,
    p0: Vec2,
    target: Vec2,
    is_solid: impl Fn(Vec2) -> bool,
    is_freeze: impl Fn(Vec2) -> bool,
    intersect_line: impl Fn(Vec2, Vec2) -> Vec2,
) -> Vec2 {
    if mode == BOUNDARY_OFF {
        return target;
    }
    if !p0.x.is_finite() || !p0.y.is_finite() || !target.x.is_finite() || !target.y.is_finite() {
        return p0;
    }
    let dist = distance(p0, target);
    if dist < 0.25 || dist > 300.0 {
        return target;
    }
    if mode == BOUNDARY_LINE {
        let clamped = if dist >= 1.0 {
            intersect_line(p0, target)
        } else {
            target
        };
        return if is_freeze(clamped) { p0 } else { clamped };
    }

    let p0_solid = is_solid(p0);
    let p0_frozen = is_freeze(p0);
    let is_unsafe = |pos: Vec2| (!p0_solid && is_solid(pos)) || (!p0_frozen && is_freeze(pos));

    if mode == BOUNDARY_BINARY {
        let candidate = if !p0_solid {
            intersect_line(p0, target)
        } else {
            target
        };
        if !is_unsafe(candidate) {
            return candidate;
        }
        return binary_safe_probe(p0, candidate, is_unsafe);
    }

    // Axis-separated wall slide (aXv3)
    if !is_unsafe(target) && (p0_solid || distance(intersect_line(p0, target), target) < 0.05) {
        return target;
    }
    let resolve_segment = |start: Vec2, end: Vec2| -> Vec2 {
        if distance(start, end) < 0.05 {
            return start;
        }
        let candidate = if !p0_solid {
            intersect_line(start, end)
        } else {
            end
        };
        if !is_unsafe(candidate) {
            return candidate;
        }
        binary_safe_probe(start, candidate, is_unsafe)
    };
    let after_x = resolve_segment(p0, Vec2::new(target.x, p0.y));
    resolve_segment(after_x, Vec2::new(after_x.x, target.y))
}

fn binary_safe_probe(start: Vec2, end: Vec2, is_unsafe: impl Fn(Vec2) -> bool) -> Vec2 {
    let mut low = 0.0f32;
    let mut high = 1.0f32;
    let mut safe = start;
    for _ in 0..6 {
        let mid = 0.5 * (low + high);
        let probe = mix(start, end, mid);
        if is_unsafe(probe) {
            high = mid;
        } else {
            safe = probe;
            low = mid;
        }
    }
    safe
}

/// Output of safe fast-input hook sampling (`GetFastInputHookPos`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FastHookSample {
    pub active: bool,
    pub grabbed: bool,
    pub hook_pos: Vec2,
    pub grabbed_hook_pos: Vec2,
    pub hooked_player: i32,
}

/// Samples hook position with `AClient`'s air-hook O(1) safety guard.
#[allow(clippy::too_many_arguments)]
pub fn sample_fast_input_hook(
    ring: &ClientPredRing,
    pred_pos: &[Vec2; RING_LEN],
    pred_tick: &[i32; RING_LEN],
    render_pos: Vec2,
    base_tick: i32,
    base_intra: f32,
    move_offset_ticks: f32,
    hook_offset_ticks: f32,
) -> Option<FastHookSample> {
    let hook_ticks = prediction_ticks_ceil(hook_offset_ticks);
    if hook_ticks <= 0 {
        return None;
    }

    let mut pred_t = base_tick;
    let mut pred_intra = base_intra.clamp(0.0, 1.0);
    apply_tick_offset(hook_offset_ticks, &mut pred_t, &mut pred_intra);
    let max_tick = base_tick + hook_ticks;
    if pred_t > max_tick {
        pred_t = max_tick;
        pred_intra = 1.0;
    }

    let has_tick = |t: i32| -> bool {
        t > 0
            && pred_tick[(t - 1).rem_euclid(RING_LEN as i32) as usize] == t - 1
            && pred_tick[t.rem_euclid(RING_LEN as i32) as usize] == t
    };
    if !has_tick(pred_t) {
        return None;
    }

    let mut eff_tick = pred_t;
    let mut eff_intra = pred_intra.clamp(0.0, 1.0);
    let first_freeze = ring.first_pred_freeze_tick;
    let unfrozen_at_base = base_tick >= 0
        && pred_tick[base_tick.rem_euclid(RING_LEN as i32) as usize] == base_tick
        && ring.frozen[base_tick.rem_euclid(RING_LEN as i32) as usize] == 0;
    if unfrozen_at_base
        && first_freeze > base_tick
        && eff_tick > first_freeze
        && has_tick(first_freeze)
    {
        eff_tick = first_freeze;
        eff_intra = 1.0;
    }

    let mut sample_tick = eff_tick;
    let mut sample_intra = eff_intra;
    let slot = |t: i32| t.rem_euclid(RING_LEN as i32) as usize;
    let mut state0 = ring.hook_state[slot(sample_tick - 1)];
    let mut state1 = ring.hook_state[slot(sample_tick)];
    if state1 == HOOK_IDLE {
        return Some(FastHookSample {
            active: false,
            grabbed: false,
            hook_pos: render_pos,
            grabbed_hook_pos: render_pos,
            hooked_player: -1,
        });
    }

    if state1 != HOOK_GRABBED && eff_tick > base_tick {
        let recovery_offset = move_offset_ticks.clamp(1.0, 3.0);
        if recovery_offset < hook_offset_ticks {
            let mut rec_tick = base_tick;
            let mut rec_intra = base_intra.clamp(0.0, 1.0);
            apply_tick_offset(recovery_offset, &mut rec_tick, &mut rec_intra);
            if rec_tick >= eff_tick {
                rec_tick = eff_tick - 1;
                rec_intra = 1.0;
            }
            if has_tick(rec_tick) {
                sample_tick = rec_tick;
                sample_intra = rec_intra.clamp(0.0, 1.0);
                state0 = ring.hook_state[slot(sample_tick - 1)];
                state1 = ring.hook_state[slot(sample_tick)];
            }
        }
    }

    if state1 <= HOOK_IDLE || state1 == HOOK_RETRACTED {
        return Some(FastHookSample {
            active: false,
            grabbed: false,
            hook_pos: render_pos,
            grabbed_hook_pos: render_pos,
            hooked_player: -1,
        });
    }

    let h1 = ring.hook_pos[slot(sample_tick)];
    let h0 = if state0 > HOOK_IDLE {
        ring.hook_pos[slot(sample_tick - 1)]
    } else if distance(render_pos, h1) <= 350.0 {
        render_pos
    } else {
        pred_pos[slot(sample_tick - 1)]
    };
    let hooked_player = if state1 == HOOK_GRABBED {
        ring.hooked_player[slot(sample_tick)]
    } else {
        -1
    };
    let grabbed = state1 == HOOK_GRABBED && hooked_player < 0;
    let hook_pos = if (state0 == HOOK_GRABBED && grabbed) || distance(h0, h1) > 350.0 {
        h1
    } else {
        mix(h0, h1, sample_intra)
    };

    Some(FastHookSample {
        active: true,
        grabbed,
        hook_pos,
        grabbed_hook_pos: h1,
        hooked_player,
    })
}

/// Samples a tick-shifted position from `pred_pos`/`pred_vel` using configured interpolation and boundary filter.
#[allow(clippy::too_many_arguments)]
pub fn sample_predicted_pos(
    cfg: &ExtentedConfig,
    ring: &ClientPredRing,
    pred_pos: &[Vec2; RING_LEN],
    pred_tick: &[i32; RING_LEN],
    fallback_pos: Vec2,
    base_tick: i32,
    offset_ticks: f32,
    mut sample_tick: i32,
    mut sample_intra: f32,
    is_solid: impl Fn(Vec2) -> bool,
    is_freeze: impl Fn(Vec2) -> bool,
    intersect_line: impl Fn(Vec2, Vec2) -> Vec2,
) -> Vec2 {
    let pred_ticks = prediction_ticks_ceil(offset_ticks);
    apply_tick_offset(offset_ticks, &mut sample_tick, &mut sample_intra);

    let max_tick = base_tick + pred_ticks;
    if ring.max_pred_tick >= base_tick && sample_tick > ring.max_pred_tick {
        sample_tick = ring.max_pred_tick;
        sample_intra = 1.0;
    }

    let slot = |t: i32| t.rem_euclid(RING_LEN as i32) as usize;
    if sample_tick <= 0
        || sample_tick > max_tick
        || pred_tick[slot(sample_tick - 1)] != sample_tick - 1
        || pred_tick[slot(sample_tick)] != sample_tick
    {
        return fallback_pos;
    }

    let max_lookahead = max_tick + self_lookahead_ticks(cfg);
    let p0 = pred_pos[slot(sample_tick - 1)];
    let p1 = pred_pos[slot(sample_tick)];
    let p_prev = if sample_tick >= 2 && pred_tick[slot(sample_tick - 2)] == sample_tick - 2 {
        pred_pos[slot(sample_tick - 2)]
    } else {
        p0
    };
    let p_next = if sample_tick + 1 <= max_lookahead
        && pred_tick[slot(sample_tick + 1)] == sample_tick + 1
    {
        pred_pos[slot(sample_tick + 1)]
    } else {
        p1
    };
    let vel0 = ring.vel[slot(sample_tick - 1)];
    let vel1 = ring.vel[slot(sample_tick)];

    let interp = resolve_interp(cfg);
    let pos = eval_trajectory(interp, p_prev, p0, p1, p_next, vel0, vel1, sample_intra);
    let boundary = resolve_boundary_mode(cfg);
    filter_boundary(boundary, p0, pos, is_solid, is_freeze, intersect_line)
}

/// Returns whether Snow hook-link logic is enabled for the active config.
pub fn snow_hook_link_enabled(cfg: &ExtentedConfig) -> bool {
    cfg.active_input_pred_mode() == INPUT_PRED_SNOW || cfg.input_snow_hook_link != 0
}

/// Returns true if `(pred_hook_state, pred_hooked_player, snap_hook_state, snap_hooked_player)`
/// shows an active hook for `client_id` or anyone hooking `client_id`.
pub fn is_client_hook_active(
    client_id: i32,
    hook_states: &[(i32, i32, i32, i32)],
) -> bool {
    let Ok(idx) = usize::try_from(client_id) else {
        return false;
    };
    let Some(&(ps, pp, ss, sp)) = hook_states.get(idx) else {
        return false;
    };
    let active_state = |s: i32| s != HOOK_IDLE && s != HOOK_RETRACTED;
    if active_state(ps) || active_state(ss) || pp >= 0 || sp >= 0 {
        return true;
    }
    hook_states
        .iter()
        .enumerate()
        .any(|(i, &(_, op, _, osp))| i != idx && (op == client_id || osp == client_id))
}

/// Returns true if `client_id` is hooked by or hooking any local/dummy id (`Snow` hook link).
pub fn is_hook_linked_client(
    client_id: i32,
    local_ids: &[i32],
    hook_states: &[(i32, i32, i32, i32)],
) -> bool {
    if local_ids.contains(&client_id) {
        return true;
    }
    let Ok(cidx) = usize::try_from(client_id) else {
        return false;
    };
    let Some(&(_, cpp, _, csp)) = hook_states.get(cidx) else {
        return false;
    };
    local_ids.iter().any(|&lid| {
        let Ok(lidx) = usize::try_from(lid) else {
            return false;
        };
        let Some(&(_, lpp, _, lsp)) = hook_states.get(lidx) else {
            return false;
        };
        lpp == client_id || lsp == client_id || cpp == lid || csp == lid
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_offsets_match_unit_scales_and_modifiers() {
        let mut cfg = ExtentedConfig::default();
        cfg.input_pred_mode = INPUT_PRED_TCLIENT;
        cfg.fast_input = 1;
        cfg.fast_input_amount = 30;
        assert!((base_move_offset_ticks(&cfg, false, false) - 1.5).abs() < 1e-6);

        cfg.input_pred_mode = INPUT_PRED_BEST;
        cfg.input_pred_amount_ticks = 200; // 2.0 ticks
        cfg.input_best_smoothing = 50; // * 0.75
        cfg.input_latency_comp = 20; // * 1.20
        assert!((base_move_offset_ticks(&cfg, false, false) - 1.8).abs() < 1e-5);

        cfg.input_pred_mode = INPUT_PRED_F;
        cfg.input_f_amount = 1250;
        assert!((base_move_offset_ticks(&cfg, false, false) - 1.25).abs() < 1e-6);

        cfg.input_pred_mode = INPUT_PRED_CLOUD;
        cfg.input_pred_amount_ticks = 150;
        cfg.fast_input_others = 1;
        assert_eq!(base_move_offset_ticks(&cfg, true, false), 0.0);
        assert_eq!(base_move_offset_ticks(&cfg, true, true), 1.0);
    }

    #[test]
    fn harmonic_pchip_and_monotone_hermite_do_not_overshoot() {
        let p_prev = Vec2::new(0.0, 0.0);
        let p0 = Vec2::new(10.0, 0.0);
        let p1 = Vec2::new(20.0, 10.0);
        let p_next = Vec2::new(20.0, 10.0);
        let vel0 = Vec2::new(10.0, 0.0);
        let vel1 = Vec2::new(0.0, 10.0);
        for interp in [INTERP_MONOTONE_HERMITE, INTERP_HARMONIC_PCHIP] {
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let p = eval_trajectory(interp, p_prev, p0, p1, p_next, vel0, vel1, t);
                assert!(p.x >= 10.0 - 1e-4 && p.x <= 20.0 + 1e-4);
                assert!(p.y >= 0.0 - 1e-4 && p.y <= 10.0 + 1e-4);
            }
        }
    }

    #[test]
    fn boundary_axis_slide_allows_y_slide_when_x_is_blocked() {
        let p0 = Vec2::new(0.0, 0.0);
        let target = Vec2::new(20.0, 15.0);
        let is_solid = |p: Vec2| p.x > 5.0;
        let is_freeze = |_: Vec2| false;
        let intersect = |a: Vec2, b: Vec2| {
            if b.x > 5.0 && a.x <= 5.0 {
                let t = (5.0 - a.x) / (b.x - a.x).max(1e-5);
                mix(a, b, t)
            } else {
                b
            }
        };
        let slid = filter_boundary(BOUNDARY_AXIS_SLIDE, p0, target, is_solid, is_freeze, intersect);
        assert!(slid.x <= 5.0 + 1e-3);
        assert!((slid.y - 15.0).abs() < 1e-3);
    }

    #[test]
    fn network_timing_tracker_converges_without_nans() {
        let mut t = NetworkTimingTracker::default();
        for i in 0..20 {
            t.update_ping_sample(40 + (i % 3) * 15);
            t.update_input_timing(45.0 + (i % 4) as f32 * 8.0, if i % 2 == 0 { 2.0 } else { 8.0 });
            t.update_snapshot_arrival(1000 + i as i64 * 22, 1000, 1, 50, 0);
        }
        t.update_packet_loss(4.0);
        t.advance_frame(0.016);
        assert!(t.ping_variance_offset() > 0.0);
        assert!(t.rtt_snap_offset() > 0.0);
        assert!(t.ewma_loss_offset(false) > 0.0);
        assert!(t.ewma_loss_offset(true) > 0.0);
    }

    #[test]
    fn air_hook_sampling_hides_retracted_and_clamps_freeze() {
        let mut ring = ClientPredRing::default();
        let mut pred_pos = [Vec2::default(); RING_LEN];
        let mut pred_tick = [0i32; RING_LEN];
        for tick in 10..=15 {
            let slot = tick as usize % RING_LEN;
            pred_pos[slot] = Vec2::new(tick as f32 * 10.0, 0.0);
            pred_tick[slot] = tick;
            let state = if tick < 13 { 4 } else { HOOK_RETRACTED };
            ring.record(
                tick,
                Vec2::new(10.0, 0.0),
                Vec2::new(tick as f32 * 12.0, 0.0),
                state,
                -1,
                false,
            );
        }
        // With high hook offset (4 ticks) and move offset 1 tick, recovery clamps to 1 tick (tick 11 -> HOOK_FLYING)
        let sample = sample_fast_input_hook(
            &ring,
            &pred_pos,
            &pred_tick,
            Vec2::new(100.0, 0.0),
            10,
            0.5,
            1.0,
            4.0,
        )
        .expect("hook sample");
        assert!(sample.active);

        // If even base/recovery is HOOK_RETRACTED, hook hides cleanly
        ring.hook_state[11] = HOOK_RETRACTED;
        ring.hook_state[12] = HOOK_RETRACTED;
        let hidden = sample_fast_input_hook(
            &ring,
            &pred_pos,
            &pred_tick,
            Vec2::new(100.0, 0.0),
            10,
            0.5,
            1.0,
            4.0,
        )
        .expect("hidden sample");
        assert!(!hidden.active);
    }
}
