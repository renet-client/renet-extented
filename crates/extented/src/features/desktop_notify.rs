//! Pure trackers for coordinate-change triggers (unpause, chat close, desktop move) and hook alerts.

use renet_protocol::system::MAX_CLIENTS;

const MOVE_DISTANCE_SQ_THRESHOLD: f32 = 1.5 * 1.5;

/// Per-player loaded-area and freeze snapshot for `FreezeAloneTracker`.
#[derive(Clone, Copy, Debug)]
pub struct LoadedTeeFreezeState {
    pub client_id: usize,
    pub is_local: bool,
    pub frozen: bool,
}

/// Detects when a tee in the local team's loaded area freezes and the local player is the last unfrozen tee.
#[derive(Clone, Debug)]
pub struct FreezeAloneTracker {
    prev_frozen: Vec<Option<bool>>,
    cooldown_s: f32,
}

impl Default for FreezeAloneTracker {
    fn default() -> Self {
        Self {
            prev_frozen: vec![None; MAX_CLIENTS as usize],
            cooldown_s: 0.0,
        }
    }
}

impl FreezeAloneTracker {
    pub fn reset(&mut self) {
        self.prev_frozen.fill(None);
        self.cooldown_s = 0.0;
    }

    /// Returns `Some(client_id)` when a teammate in the loaded area freezes and the local tee is the sole unfrozen tee left.
    pub fn update(
        &mut self,
        dt_s: f32,
        active: bool,
        players: &[LoadedTeeFreezeState],
    ) -> Option<usize> {
        let dt = dt_s.clamp(0.0, 0.25);
        self.cooldown_s = (self.cooldown_s - dt).max(0.0);
        if !active {
            self.reset();
            return None;
        }

        let mut present = [false; MAX_CLIENTS as usize];
        let mut newly_frozen_other: Option<usize> = None;
        let mut local_unfrozen = false;
        let mut other_unfrozen = false;

        for p in players {
            if p.client_id >= self.prev_frozen.len() {
                continue;
            }
            present[p.client_id] = true;
            if p.is_local {
                if !p.frozen {
                    local_unfrozen = true;
                }
            } else {
                if !p.frozen {
                    other_unfrozen = true;
                }
                if let Some(was_frozen) = self.prev_frozen[p.client_id]
                    && !was_frozen
                    && p.frozen
                    && newly_frozen_other.is_none()
                {
                    newly_frozen_other = Some(p.client_id);
                }
            }
            self.prev_frozen[p.client_id] = Some(p.frozen);
        }

        for (cid, slot) in self.prev_frozen.iter_mut().enumerate() {
            if !present[cid] {
                *slot = None;
            }
        }

        let frozen_cid = newly_frozen_other?;
        if !local_unfrozen || other_unfrozen || self.cooldown_s > 0.0 {
            return None;
        }
        self.cooldown_s = 2.0;
        Some(frozen_cid)
    }
}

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

    fn tee(client_id: usize, is_local: bool, frozen: bool) -> LoadedTeeFreezeState {
        LoadedTeeFreezeState {
            client_id,
            is_local,
            frozen,
        }
    }

    #[test]
    fn freeze_alone_tracker_triggers_only_when_local_is_last_unfrozen_in_loaded_area() {
        let mut t = FreezeAloneTracker::default();
        // Initial observation never triggers even if already frozen.
        assert_eq!(
            t.update(0.1, true, &[tee(0, true, false), tee(1, false, true)]),
            None
        );
        // Entering loaded area already frozen does not trigger.
        assert_eq!(
            t.update(
                0.1,
                true,
                &[tee(0, true, false), tee(1, false, true), tee(2, false, true)]
            ),
            None
        );
        // Seed two alive teammates alongside local player.
        assert_eq!(
            t.update(
                0.1,
                true,
                &[tee(0, true, false), tee(1, false, false), tee(2, false, false)]
            ),
            None
        );
        // One teammate freezes while another teammate is still unfrozen -> no notification.
        assert_eq!(
            t.update(
                0.1,
                true,
                &[tee(0, true, false), tee(1, false, true), tee(2, false, false)]
            ),
            None
        );
        // Second teammate freezes -> local player is now last unfrozen -> triggers for tee 2.
        assert_eq!(
            t.update(
                0.1,
                true,
                &[tee(0, true, false), tee(1, false, true), tee(2, false, true)]
            ),
            Some(2)
        );
        // Cooldown prevents immediate re-trigger.
        assert_eq!(
            t.update(0.1, true, &[tee(0, true, false), tee(1, false, false)]),
            None
        );
        assert_eq!(
            t.update(0.1, true, &[tee(0, true, false), tee(1, false, true)]),
            None
        );
        for _ in 0..8 {
            t.update(0.25, true, &[tee(0, true, false), tee(1, false, false)]);
        }
        // Does not trigger when local player is frozen too.
        assert_eq!(
            t.update(0.1, true, &[tee(0, true, true), tee(1, false, false)]),
            None
        );
        assert_eq!(
            t.update(0.1, true, &[tee(0, true, true), tee(1, false, true)]),
            None
        );
        // Does not trigger when local player is not present in loaded area.
        assert_eq!(t.update(0.1, true, &[tee(1, false, false)]), None);
        assert_eq!(t.update(0.1, true, &[tee(1, false, true)]), None);
    }
}
