//! Pure trackers for coordinate-change triggers (unpause, chat close, desktop move) and hook alerts.

const MOVE_DISTANCE_SQ_THRESHOLD: f32 = 1.5 * 1.5;

/// Detects server coordinate changes relative to a baseline and enforces an anti-spam cooldown.
#[derive(Clone, Debug)]
pub struct PositionChangeTracker {
    baseline: Option<[f32; 2]>,
    cooldown_s: f32,
    cooldown_duration_s: f32,
}

impl PositionChangeTracker {
    pub fn with_cooldown(cooldown_duration_s: f32) -> Self {
        Self {
            baseline: None,
            cooldown_s: 0.0,
            cooldown_duration_s: cooldown_duration_s.max(0.0),
        }
    }

    pub fn reset(&mut self) {
        self.baseline = None;
        self.cooldown_s = 0.0;
    }

    /// Updates baseline position and returns true when moved beyond jitter after cooldown.
    pub fn update(&mut self, dt_s: f32, active: bool, pos: Option<[f32; 2]>) -> bool {
        let dt = dt_s.clamp(0.0, 0.25);
        self.cooldown_s = (self.cooldown_s - dt).max(0.0);
        if !active {
            self.baseline = None;
            return false;
        }
        let Some(cur) = pos else {
            self.baseline = None;
            return false;
        };
        let Some(prev) = self.baseline else {
            self.baseline = Some(cur);
            return false;
        };
        let dx = cur[0] - prev[0];
        let dy = cur[1] - prev[1];
        if dx * dx + dy * dy <= MOVE_DISTANCE_SQ_THRESHOLD {
            return false;
        }
        self.baseline = Some(cur);
        if self.cooldown_s <= 0.0 {
            self.cooldown_s = self.cooldown_duration_s;
            return true;
        }
        false
    }
}

/// Detects edge transitions when another player attaches their hook to the local tee.
#[derive(Clone, Debug, Default)]
pub struct HookedByPlayerTracker {
    prev_hooker: Option<usize>,
    cooldown_s: f32,
}

impl HookedByPlayerTracker {
    pub fn reset(&mut self) {
        self.prev_hooker = None;
        self.cooldown_s = 0.0;
    }

    /// Returns `Some(hooker_cid)` when a new grab attaches to the local tee.
    pub fn update(&mut self, dt_s: f32, current_hooker: Option<usize>) -> Option<usize> {
        let dt = dt_s.clamp(0.0, 0.25);
        self.cooldown_s = (self.cooldown_s - dt).max(0.0);

        let triggered = match (self.prev_hooker, current_hooker) {
            (None, Some(cid)) if self.cooldown_s <= 0.0 => {
                self.cooldown_s = 2.0;
                Some(cid)
            }
            (Some(old), Some(cid)) if old != cid && self.cooldown_s <= 0.0 => {
                self.cooldown_s = 2.0;
                Some(cid)
            }
            _ => None,
        };
        self.prev_hooker = current_hooker;
        triggered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_change_tracker_triggers_on_shift_and_respects_cooldown() {
        let mut t = PositionChangeTracker::with_cooldown(1.5);
        assert!(!t.update(0.1, true, Some([100.0, 100.0])));
        assert!(!t.update(0.1, true, Some([101.0, 100.0])));
        assert!(t.update(0.1, true, Some([120.0, 100.0])));
        assert!(!t.update(0.25, true, Some([150.0, 100.0])));
        for _ in 0..6 {
            assert!(!t.update(0.25, true, Some([150.0, 100.0])));
        }
        assert!(t.update(0.1, true, Some([180.0, 100.0])));
    }

    #[test]
    fn hooked_tracker_fires_once_per_grab_edge() {
        let mut t = HookedByPlayerTracker::default();
        assert_eq!(t.update(0.1, Some(4)), Some(4));
        assert_eq!(t.update(0.1, Some(4)), None);
        assert_eq!(t.update(0.1, None), None);
        assert_eq!(t.update(0.1, Some(4)), None);
        for _ in 0..8 {
            t.update(0.25, None);
        }
        assert_eq!(t.update(0.1, Some(5)), Some(5));
    }
}
