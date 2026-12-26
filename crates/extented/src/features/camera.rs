//! Pure camera math ported from QmClient: camera drift, dynamic FOV, freeview smoothing, and zoom guards.

use renet_game::vmath::Vec2;

const VELOCITY_EPSILON: f32 = 0.0001;
const MIN_FOV: f32 = 1.0;
const MAX_FOV: f32 = 5.0;

fn exponential_smooth_factor(smoothness: i32) -> f32 {
    ((1.0 - smoothness.clamp(0, 100) as f32 / 100.0) * 10.0).max(0.1)
}

/// Horizontal velocity-based camera lead offset kept separate from dyncam cursor offset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraDriftState {
    pub target_offset: Vec2,
    pub current_offset: Vec2,
}

impl CameraDriftState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        enabled: bool,
        amount: i32,
        smoothness: i32,
        reverse: bool,
        can_apply: bool,
        vel_x: f32,
    ) {
        self.target_offset = Vec2::default();
        if can_apply && enabled {
            let speed = vel_x.abs();
            if speed > VELOCITY_EPSILON {
                let mut dir = if vel_x >= 0.0 { 1.0 } else { -1.0 };
                if reverse {
                    dir = -dir;
                }
                let mult = 1.0 + speed / 10.0;
                let drift = speed * (amount.clamp(0, 200) as f32 / 50.0) * mult;
                self.target_offset = Vec2::new(dir * drift, 0.0);
            }
        }

        if smoothness > 0 {
            let factor = exponential_smooth_factor(smoothness);
            let step = (dt.max(0.0) * factor).min(1.0);
            self.current_offset += (self.target_offset - self.current_offset) * step;
        } else {
            self.current_offset = self.target_offset;
        }
    }
}

/// Dynamic speed-based zoom multiplier keeping base zoom separate for network/demo/checksum consumers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicFovZoom {
    pub target: f32,
    pub current: f32,
    applied_factor: f32,
    clipped_base: Option<f32>,
}

impl Default for DynamicFovZoom {
    fn default() -> Self {
        Self {
            target: 1.0,
            current: 1.0,
            applied_factor: 1.0,
            clipped_base: None,
        }
    }
}

impl DynamicFovZoom {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn active(&self) -> bool {
        (self.applied_factor - 1.0).abs() > f32::EPSILON || self.clipped_base.is_some()
    }

    /// Recovers the underlying user/spec zoom without dynamic FOV.
    pub fn base_zoom(&self, effective_zoom: f32) -> f32 {
        if let Some(base) = self.clipped_base {
            base
        } else if self.applied_factor > 0.0 {
            effective_zoom / self.applied_factor
        } else {
            effective_zoom
        }
    }

    /// Strips the last frame's dynamic FOV factor before updating base zoom curves.
    pub fn remove(&mut self, effective_zoom: f32) -> f32 {
        let base = if self.active() {
            self.base_zoom(effective_zoom)
        } else {
            effective_zoom
        };
        self.applied_factor = 1.0;
        self.clipped_base = None;
        base
    }

    /// Updates dynamic FOV smoothing from velocity and returns the resulting effective zoom.
    #[allow(clippy::too_many_arguments)]
    pub fn update_and_apply(
        &mut self,
        dt: f32,
        base_zoom: f32,
        enabled: bool,
        amount: i32,
        smoothness: i32,
        can_apply: bool,
        vel: Vec2,
    ) -> f32 {
        self.target = if can_apply && enabled {
            let speed = (vel.x * vel.x + vel.y * vel.y).sqrt();
            let mult = 1.0 + speed / 10.0;
            let fov_amount = speed * (amount.clamp(0, 200) as f32 / 50.0) * mult;
            (1.0 + fov_amount / 500.0).clamp(MIN_FOV, MAX_FOV)
        } else {
            1.0
        };

        if smoothness > 0 {
            let factor = exponential_smooth_factor(smoothness);
            let step = (dt.max(0.0) * factor).min(1.0);
            self.current += (self.target - self.current) * step;
        } else {
            self.current = self.target;
        }
        self.current = self.current.max(MIN_FOV);

        self.applied_factor = 1.0;
        self.clipped_base = None;
        if base_zoom.is_finite() && base_zoom > 0.0 && self.current.is_finite() && self.current > 1.0
        {
            let scaled = base_zoom as f64 * self.current as f64;
            if scaled > f32::MAX as f64 {
                self.clipped_base = Some(base_zoom);
                return f32::MAX;
            }
            self.applied_factor = self.current;
            return scaled as f32;
        }
        base_zoom
    }
}

/// Snapshot metadata used to detect seeks, pauses, and state switches in freeview camera smoothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FreeviewSnapshot {
    pub valid_state: bool,
    pub spectating: bool,
    pub use_position: bool,
    pub freeview: bool,
    pub client_state: i32,
    pub dummy: usize,
    pub is_demo: bool,
    pub demo_paused: bool,
    pub demo_speed: f32,
    pub demo_tick: i32,
    pub tick_speed: i32,
}

impl FreeviewSnapshot {
    pub fn is_mouse_freeview(&self) -> bool {
        self.valid_state && self.spectating && !self.use_position && self.freeview
    }
}

/// Exponential freeview smoothing for mouse-driven free spectate and demo playback.
#[derive(Clone, Copy, Debug, Default)]
pub struct FreeviewCameraSmoothing {
    pub active: bool,
    pub position: Vec2,
    previous: FreeviewSnapshot,
}

impl FreeviewCameraSmoothing {
    pub fn reset(&mut self) {
        self.active = false;
        self.position = Vec2::default();
        self.previous = FreeviewSnapshot::default();
    }

    pub fn update(
        &mut self,
        enabled: bool,
        smoothness: i32,
        input: FreeviewSnapshot,
        current: Vec2,
        target: Vec2,
        dt: f32,
    ) -> Vec2 {
        if !enabled || !input.is_mouse_freeview() || smoothness <= 0 {
            self.reset();
            return target;
        }

        let delta = dt.clamp(0.0, 0.25);
        let mut restart = !self.active
            || self.previous.client_state != input.client_state
            || self.previous.dummy != input.dummy
            || self.previous.is_demo != input.is_demo;

        if !restart && input.is_demo {
            let tick_delta = input.demo_tick - self.previous.demo_tick;
            let expected_ticks =
                (delta * input.demo_speed.max(0.0) * input.tick_speed.max(1) as f32).ceil() + 2.0;
            if self.previous.demo_paused != input.demo_paused
                || (self.previous.demo_speed - input.demo_speed).abs() > f32::EPSILON
                || tick_delta < 0
                || (input.demo_paused && tick_delta != 0)
                || tick_delta as f32 > expected_ticks
            {
                restart = true;
            }
        }

        if restart || !self.position.x.is_finite() || !self.position.y.is_finite() {
            self.position = if current.x.is_finite() && current.y.is_finite() {
                current
            } else {
                target
            };
        }

        self.active = true;
        self.previous = input;

        let half_life = 0.0012 * smoothness.clamp(1, 100) as f32;
        if half_life > 0.0 && delta > 0.0 {
            let step = (1.0 - (-delta / half_life).exp2()).clamp(0.0, 1.0);
            self.position += (target - self.position) * step;
        }
        self.position
    }
}

/// Computes normalized transition progress, returning `1.0` when `end <= start` to avoid `0/0 = NaN`.
pub fn transition_progress(now: f32, start: f32, end: f32) -> f32 {
    if end > start {
        (now - start) / (end - start)
    } else {
        1.0
    }
}

/// Returns starting base target for `scale_zoom`, reversing immediately from `current_zoom` if requested.
pub fn zoom_target_base_on_retarget(
    current_zoom: f32,
    smoothing_target: f32,
    factor: f32,
    zooming: bool,
    instant_reverse: bool,
    is_reset: bool,
) -> f32 {
    if zooming
        && instant_reverse
        && !is_reset
        && (factor - 1.0) * (smoothing_target - current_zoom) < 0.0
    {
        current_zoom
    } else if zooming {
        smoothing_target
    } else {
        current_zoom
    }
}

/// Frame-rate-independent exponential zoom damping in log-zoom space.
pub fn smooth_log_zoom_step(current: f32, target: f32, dt: f32, smoothness: i32) -> f32 {
    if !current.is_finite() || current <= 0.0 || !target.is_finite() || target <= 0.0 {
        return target;
    }
    if smoothness <= 0 {
        return target;
    }
    let s = smoothness.clamp(1, 100) as f32 / 100.0;
    let half_life = 0.015 + 0.145 * s * s;
    let ln_cur = current.ln();
    let ln_tgt = target.ln();
    if (ln_tgt - ln_cur).abs() <= 0.0002 {
        return target;
    }
    if !dt.is_finite() || dt <= 0.0 {
        return current;
    }
    let step = 1.0 - (-dt / half_life).exp2();
    (ln_cur + (ln_tgt - ln_cur) * step).exp()
}

/// Zeroes curve derivative when reversing zoom direction with instant reverse enabled.
pub fn zoom_derivative_on_retarget(
    current: f32,
    derivative: f32,
    target: f32,
    instant_reverse: bool,
) -> f32 {
    if instant_reverse && (target - current) * derivative < 0.0 {
        0.0
    } else {
        derivative
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_fov_preserves_base_zoom_and_clamps() {
        let mut fov = DynamicFovZoom::default();
        let effective = fov.update_and_apply(0.5, 1.0, true, 50, 0, true, Vec2::new(30.0, 0.0));
        assert!(effective > 1.0 && effective <= 5.0);
        assert!((fov.base_zoom(effective) - 1.0).abs() < 1e-5);
        assert!((fov.remove(effective) - 1.0).abs() < 1e-5);
        assert!(!fov.active());
    }

    #[test]
    fn camera_drift_respects_reverse_and_disables_when_spec() {
        let mut drift = CameraDriftState::default();
        drift.update(0.1, true, 50, 0, false, true, 20.0);
        assert!(drift.current_offset.x > 0.0);
        drift.update(0.1, true, 50, 0, true, true, 20.0);
        assert!(drift.current_offset.x < 0.0);
        drift.update(0.1, true, 50, 0, false, false, 20.0);
        assert_eq!(drift.current_offset.x, 0.0);
    }

    #[test]
    fn freeview_smoothing_smooths_and_snaps_on_demo_seek() {
        let mut smooth = FreeviewCameraSmoothing::default();
        let snap = FreeviewSnapshot {
            valid_state: true,
            spectating: true,
            use_position: false,
            freeview: true,
            is_demo: true,
            demo_speed: 1.0,
            demo_tick: 100,
            tick_speed: 50,
            ..Default::default()
        };
        let p0 = smooth.update(true, 80, snap, Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), 0.016);
        assert!(p0.x > 0.0 && p0.x < 100.0);
        let seek_snap = FreeviewSnapshot {
            demo_tick: 500,
            ..snap
        };
        let p1 = smooth.update(
            true,
            80,
            seek_snap,
            Vec2::new(400.0, 0.0),
            Vec2::new(500.0, 0.0),
            0.016,
        );
        assert!(p1.x >= 400.0 && p1.x <= 500.0);
    }

    #[test]
    fn instant_reverse_and_zero_duration_progress_behave_cleanly() {
        assert_eq!(transition_progress(5.0, 5.0, 5.0), 1.0);
        assert_eq!(zoom_target_base_on_retarget(1.5, 2.0, 0.8, true, true, false), 1.5);
        assert_eq!(zoom_derivative_on_retarget(1.5, 4.0, 1.0, true), 0.0);
    }

    #[test]
    fn smooth_log_zoom_eases_toward_target_without_changing_target() {
        assert_eq!(smooth_log_zoom_step(1.0, 2.0, 0.016, 0), 2.0);
        let mid = smooth_log_zoom_step(1.0, 2.0, 0.016, 80);
        assert!(mid > 1.0 && mid < 2.0);
        let back = smooth_log_zoom_step(mid, 0.5, 0.016, 80);
        assert!(back < mid && back > 0.5);
        let snapped = smooth_log_zoom_step(1.9999, 2.0, 0.016, 80);
        assert_eq!(snapped, 2.0);
    }
}
