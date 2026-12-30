//! Emote selector wheel opening, closing, and hover animations.

pub const EMOTE_WHEEL_NUM_EMOTICONS: usize = 16;
pub const EMOTE_WHEEL_NUM_EYES: usize = 6;
pub const EMOTE_WHEEL_ANIM_STANDARD: i32 = 0;
pub const EMOTE_WHEEL_ANIM_ONE_BY_ONE: i32 = 1;

/// Animation state for the emote selector wheel.
#[derive(Clone, Debug, Default)]
pub struct EmoteWheelAnimator {
    open_time: f32,
    emote_times: [f32; EMOTE_WHEEL_NUM_EMOTICONS],
    eye_times: [f32; EMOTE_WHEEL_NUM_EYES],
}

/// Output scale/alpha factors for the emote wheel frame.
#[derive(Clone, Copy, Debug)]
pub struct EmoteWheelFrame {
    pub phases: [f32; 5],
    pub emote_phases: [f32; EMOTE_WHEEL_NUM_EMOTICONS],
    pub emote_scales: [f32; EMOTE_WHEEL_NUM_EMOTICONS],
    pub eye_scales: [f32; EMOTE_WHEEL_NUM_EYES],
}

fn quad_ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

impl EmoteWheelAnimator {
    pub fn reset(&mut self) {
        self.open_time = 0.0;
        self.emote_times.fill(0.0);
        self.eye_times.fill(0.0);
    }

    /// Advances open/close and per-item hover timers; returns `None` when the
    /// wheel is completely closed and invisible.
    pub fn step(
        &mut self,
        active: bool,
        dt: f32,
        anim_ms: i32,
        anim_mode: i32,
        hover_scale: bool,
        hover_anim_ms: i32,
        selected_emote: i32,
        selected_eye: i32,
    ) -> Option<EmoteWheelFrame> {
        let dt = dt.max(0.0);
        let anim_time = anim_ms.max(0) as f32 / 1000.0;
        let item_anim_time = if hover_scale {
            hover_anim_ms.max(0) as f32 / 1000.0
        } else {
            0.0
        };

        if hover_scale && item_anim_time > 0.0 {
            for t in &mut self.emote_times {
                *t = (*t - dt).max(0.0);
            }
            for t in &mut self.eye_times {
                *t = (*t - dt).max(0.0);
            }
        } else {
            self.emote_times.fill(0.0);
            self.eye_times.fill(0.0);
        }

        if !active {
            if anim_time <= 0.0 {
                self.open_time = 0.0;
                return None;
            }
            // close animation runs 3x faster than opening
            self.open_time = (self.open_time - dt * 3.0).max(0.0);
            if self.open_time <= 0.0 {
                return None;
            }
        } else if anim_time > 0.0 {
            self.open_time = (self.open_time + dt).min(anim_time);
        }

        if hover_scale
            && item_anim_time > 0.0
            && let Ok(idx) = usize::try_from(selected_emote)
            && idx < EMOTE_WHEEL_NUM_EMOTICONS
        {
            self.emote_times[idx] = (self.emote_times[idx] + dt * 2.0).min(item_anim_time);
        }
        if hover_scale
            && item_anim_time > 0.0
            && let Ok(idx) = usize::try_from(selected_eye)
            && idx < EMOTE_WHEEL_NUM_EYES
        {
            self.eye_times[idx] = (self.eye_times[idx] + dt * 2.0).min(item_anim_time);
        }

        let phases = if anim_time <= 0.0 {
            [1.0; 5]
        } else {
            let p0 = quad_ease_in_out(self.open_time / anim_time);
            let p1 = p0 * p0;
            let p2 = p1 * p1;
            let p3 = p2 * p2;
            let p4 = p3 * p3;
            [p0, p1, p2, p3, p4]
        };

        let mut emote_phases = [phases[1]; EMOTE_WHEEL_NUM_EMOTICONS];
        if anim_time > 0.0 && anim_mode == EMOTE_WHEEL_ANIM_ONE_BY_ONE {
            let progress = (self.open_time / anim_time).clamp(0.0, 1.0);
            let span = 0.35;
            for (i, phase) in emote_phases.iter_mut().enumerate() {
                // start from 12 o'clock (slot 12) and reveal clockwise
                let order = (i + 4) % EMOTE_WHEEL_NUM_EMOTICONS;
                let start = (order as f32 / EMOTE_WHEEL_NUM_EMOTICONS as f32) * (1.0 - span);
                let local = ((progress - start) / span).clamp(0.0, 1.0);
                *phase = quad_ease_in_out(local);
            }
        }

        let mut emote_scales = [0.0f32; EMOTE_WHEEL_NUM_EMOTICONS];
        let mut eye_scales = [0.0f32; EMOTE_WHEEL_NUM_EYES];
        if hover_scale && item_anim_time > 0.0 {
            for (i, dst) in emote_scales.iter_mut().enumerate() {
                *dst = quad_ease_in_out(self.emote_times[i] / item_anim_time);
            }
            for (i, dst) in eye_scales.iter_mut().enumerate() {
                *dst = quad_ease_in_out(self.eye_times[i] / item_anim_time);
            }
        } else if hover_scale {
            if let Ok(idx) = usize::try_from(selected_emote)
                && idx < EMOTE_WHEEL_NUM_EMOTICONS
            {
                emote_scales[idx] = 1.0;
            }
            if let Ok(idx) = usize::try_from(selected_eye)
                && idx < EMOTE_WHEEL_NUM_EYES
            {
                eye_scales[idx] = 1.0;
            }
        }

        Some(EmoteWheelFrame {
            phases,
            emote_phases,
            emote_scales,
            eye_scales,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_animator_opens_and_closes_faster() {
        let mut anim = EmoteWheelAnimator::default();
        assert!(
            anim.step(false, 0.016, 100, EMOTE_WHEEL_ANIM_STANDARD, true, 50, -1, -1)
                .is_none()
        );

        let half = anim
            .step(true, 0.05, 100, EMOTE_WHEEL_ANIM_STANDARD, true, 50, 2, -1)
            .unwrap();
        assert!(half.phases[0] > 0.0 && half.phases[0] < 1.0);
        assert!(half.emote_scales[2] > 0.0);

        let full = anim
            .step(true, 0.1, 100, EMOTE_WHEEL_ANIM_STANDARD, true, 50, 2, -1)
            .unwrap();
        assert!((full.phases[0] - 1.0).abs() < 1e-5);

        // closing at 3x speed finishes within ~0.034s for 100ms open duration
        assert!(
            anim.step(false, 0.02, 100, EMOTE_WHEEL_ANIM_STANDARD, true, 50, -1, -1)
                .is_some()
        );
        assert!(
            anim.step(false, 0.02, 100, EMOTE_WHEEL_ANIM_STANDARD, true, 50, -1, -1)
                .is_none()
        );
    }

    #[test]
    fn wheel_animator_one_by_one_and_hover_toggle() {
        let mut anim = EmoteWheelAnimator::default();
        let mid = anim
            .step(true, 0.03, 100, EMOTE_WHEEL_ANIM_ONE_BY_ONE, false, 40, 12, 0)
            .unwrap();
        // top slot (12) starts revealing before bottom-left slot (8)
        assert!(mid.emote_phases[12] > mid.emote_phases[8]);
        assert_eq!(mid.emote_scales[12], 0.0);
        assert_eq!(mid.eye_scales[0], 0.0);
    }

    #[test]
    fn wheel_animator_independent_and_instant_hover_speed() {
        let mut slow = EmoteWheelAnimator::default();
        let slow_frame = slow
            .step(true, 0.04, 10, EMOTE_WHEEL_ANIM_STANDARD, true, 400, 3, 1)
            .unwrap();
        assert!(slow_frame.emote_scales[3] > 0.0 && slow_frame.emote_scales[3] < 0.1);
        assert!(slow_frame.eye_scales[1] > 0.0 && slow_frame.eye_scales[1] < 0.1);

        let mut instant = EmoteWheelAnimator::default();
        let instant_frame = instant
            .step(true, 0.01, 100, EMOTE_WHEEL_ANIM_STANDARD, true, 0, 3, 1)
            .unwrap();
        assert_eq!(instant_frame.emote_scales[3], 1.0);
        assert_eq!(instant_frame.emote_scales[0], 0.0);
        assert_eq!(instant_frame.eye_scales[1], 1.0);
        assert_eq!(instant_frame.eye_scales[0], 0.0);
    }
}
