//! World and effect prediction settings & death-effect tracking (`kaizo-client` style).

use renet_protocol::system::MAX_CLIENTS;

/// Tracks predicted death tile triggers so each client spawns death particles at most once per death.
#[derive(Clone, Debug)]
pub struct PredictedDeathTracker {
    triggered: [bool; MAX_CLIENTS as usize],
}

impl Default for PredictedDeathTracker {
    fn default() -> Self {
        Self {
            triggered: [false; MAX_CLIENTS as usize],
        }
    }
}

impl PredictedDeathTracker {
    pub fn reset(&mut self) {
        self.triggered.fill(false);
    }

    pub fn reset_client(&mut self, cid: i32) {
        if let Ok(idx) = usize::try_from(cid)
            && idx < self.triggered.len()
        {
            self.triggered[idx] = false;
        }
    }

    /// Returns `true` only on the rising edge when `in_death_tile` becomes true.
    pub fn update_client(&mut self, cid: i32, in_death_tile: bool) -> bool {
        let Ok(idx) = usize::try_from(cid) else {
            return false;
        };
        if idx >= self.triggered.len() {
            return false;
        }
        if !in_death_tile {
            self.triggered[idx] = false;
            return false;
        }
        if self.triggered[idx] {
            return false;
        }
        self.triggered[idx] = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn death_tracker_fires_once_per_entry() {
        let mut tracker = PredictedDeathTracker::default();
        assert!(tracker.update_client(0, true));
        assert!(!tracker.update_client(0, true));
        assert!(!tracker.update_client(0, false));
        assert!(tracker.update_client(0, true));
    }
}
