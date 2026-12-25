//! Automatic prediction margin tuner (`re_auto_margin`, inspired by BestClient).

const BASE_MARGIN: i32 = 9;
const MAX_MARGIN: i32 = 300;
const CHECK_INTERVAL_SECS: f32 = 0.5;
const PING_RISE_ALPHA: f32 = 0.45;
const PING_FALL_ALPHA: f32 = 0.20;
const JITTER_RISE_ALPHA: f32 = 0.35;
const JITTER_FALL_ALPHA: f32 = 0.15;
const HIGH_PING_ENTER_MS: f32 = 50.0;
const HIGH_PING_EXIT_MS: f32 = 42.0;
const JITTER_ENTER_MS: f32 = 4.0;
const JITTER_EXIT_MS: f32 = 2.0;
const MARGIN_DEADZONE: i32 = 1;
const MARGIN_STEP_DOWN: i32 = 5;

/// Tracks ping stability and computes dynamic `cl_prediction_margin` adjustments.
#[derive(Clone, Debug)]
pub struct AutoMarginTracker {
    check_timer: f32,
    latest_ping: f32,
    interval_sum: f32,
    interval_samples: i32,
    interval_min: f32,
    interval_peak: f32,
    smoothed_ping: f32,
    smoothed_jitter: f32,
    high_ping: bool,
    was_enabled: bool,
    saved_margin: Option<i32>,
}

impl Default for AutoMarginTracker {
    fn default() -> Self {
        Self {
            check_timer: 0.0,
            latest_ping: -1.0,
            interval_sum: 0.0,
            interval_samples: 0,
            interval_min: -1.0,
            interval_peak: -1.0,
            smoothed_ping: -1.0,
            smoothed_jitter: 0.0,
            high_ping: false,
            was_enabled: false,
            saved_margin: None,
        }
    }
}

impl AutoMarginTracker {
    pub fn reset_samples(&mut self) {
        self.check_timer = 0.0;
        self.latest_ping = -1.0;
        self.interval_sum = 0.0;
        self.interval_samples = 0;
        self.interval_min = -1.0;
        self.interval_peak = -1.0;
        self.smoothed_ping = -1.0;
        self.smoothed_jitter = 0.0;
        self.high_ping = false;
    }

    pub fn on_snapshot_ping(&mut self, ping_ms: Option<i32>) {
        let Some(raw) = ping_ms else {
            self.reset_samples();
            return;
        };
        let p = raw.max(0) as f32;
        self.latest_ping = p;
        self.interval_sum += p;
        self.interval_samples += 1;
        if self.interval_min < 0.0 || p < self.interval_min {
            self.interval_min = p;
        }
        if self.interval_peak < 0.0 || p > self.interval_peak {
            self.interval_peak = p;
        }
    }

    /// Updates the auto-margin state machine and returns a new margin when it should change.
    pub fn update(
        &mut self,
        enabled: bool,
        online: bool,
        latest_ping_ms: Option<i32>,
        dt_secs: f32,
        current_margin: i32,
    ) -> Option<i32> {
        if !enabled {
            if self.was_enabled {
                self.was_enabled = false;
                self.reset_samples();
                return self.saved_margin.take();
            }
            self.reset_samples();
            return None;
        }

        if !self.was_enabled {
            self.saved_margin = Some(current_margin);
            self.was_enabled = true;
        }

        if !online {
            self.reset_samples();
            return None;
        }
        let Some(fallback_ping) = latest_ping_ms else {
            self.reset_samples();
            return None;
        };

        self.check_timer -= dt_secs.max(0.0);
        if self.check_timer > 0.0 {
            return None;
        }
        self.check_timer = (self.check_timer + CHECK_INTERVAL_SECS).max(0.0);

        let cur_ping = if self.latest_ping >= 0.0 {
            self.latest_ping
        } else {
            fallback_ping.max(0) as f32
        };
        let avg_ping = if self.interval_samples > 0 {
            self.interval_sum / self.interval_samples as f32
        } else {
            cur_ping
        };
        let min_ping = if self.interval_min >= 0.0 {
            self.interval_min
        } else {
            cur_ping
        };
        let peak_ping = if self.interval_peak >= 0.0 {
            self.interval_peak
        } else {
            cur_ping
        };
        self.interval_sum = 0.0;
        self.interval_samples = 0;
        self.interval_min = -1.0;
        self.interval_peak = -1.0;
        let interval_jitter = (peak_ping - min_ping).max(0.0);

        if self.smoothed_ping < 0.0 {
            self.smoothed_ping = avg_ping;
        } else {
            let factor = if avg_ping > self.smoothed_ping {
                PING_RISE_ALPHA
            } else {
                PING_FALL_ALPHA
            };
            self.smoothed_ping += (avg_ping - self.smoothed_ping) * factor;
        }

        let jitter_factor = if interval_jitter > self.smoothed_jitter {
            JITTER_RISE_ALPHA
        } else {
            JITTER_FALL_ALPHA
        };
        self.smoothed_jitter += (interval_jitter - self.smoothed_jitter) * jitter_factor;

        let effective_ping = self
            .smoothed_ping
            .max(cur_ping)
            .max(avg_ping + self.smoothed_jitter * 0.25);
        let wants_dynamic = effective_ping >= HIGH_PING_ENTER_MS
            || peak_ping >= HIGH_PING_ENTER_MS
            || self.smoothed_jitter >= JITTER_ENTER_MS;

        if self.high_ping {
            if effective_ping < HIGH_PING_EXIT_MS && self.smoothed_jitter <= JITTER_EXIT_MS {
                self.high_ping = false;
            }
        } else if wants_dynamic {
            self.high_ping = true;
        }

        let target = if self.high_ping {
            let stable = (effective_ping * 0.25).max(BASE_MARGIN as f32);
            let jitter_add = (self.smoothed_jitter * 0.90).max(interval_jitter * 0.35);
            (stable + jitter_add).round().clamp(BASE_MARGIN as f32, MAX_MARGIN as f32) as i32
        } else {
            BASE_MARGIN
        };

        let clamped_cur = current_margin.clamp(BASE_MARGIN, MAX_MARGIN);
        let delta = target - clamped_cur;
        if delta.abs() <= MARGIN_DEADZONE {
            return None;
        }

        let next = if delta > 0 {
            target
        } else {
            clamped_cur - (-delta).min(MARGIN_STEP_DOWN)
        };
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_margin_raises_on_high_ping_and_restores_on_disable() {
        let mut tracker = AutoMarginTracker::default();
        let mut margin = 12;

        for _ in 0..4 {
            tracker.on_snapshot_ping(Some(120));
        }
        let raised = tracker
            .update(true, true, Some(120), 0.6, margin)
            .expect("should raise margin on 120ms ping");
        assert!(raised >= 25);
        margin = raised;

        // Low stable ping steps down gradually rather than snapping immediately.
        tracker.on_snapshot_ping(Some(15));
        let stepped = tracker
            .update(true, true, Some(15), 0.6, margin)
            .expect("should step down");
        assert!(stepped < margin);

        // Disabling restores the original user margin.
        let restored = tracker.update(false, true, Some(15), 0.6, stepped);
        assert_eq!(restored, Some(12));
    }
}
