//! Pure vote queue and failed-vote reason preservation domain state.

const FAILED_VOTE_TIMEOUT_S: f32 = 1.6;
const DISPATCH_DELAY_AFTER_END_S: f32 = 0.20;

/// Kind of queued player vote call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoteCallKind {
    Option,
    Kick,
    Spectate,
}

/// Queued vote waiting for the active vote to conclude.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedVote {
    pub kind: VoteCallKind,
    pub value: String,
    pub reason: String,
    pub display_label: String,
}

#[derive(Clone, Debug, PartialEq)]
struct PendingVoteAttempt {
    reason: String,
    elapsed_s: f32,
}

/// Tracks queued votes and recovers rejected vote reasons when the server declines a vote.
#[derive(Clone, Debug, Default)]
pub struct VoteExtTracker {
    pub queued: Option<QueuedVote>,
    dispatch_cooldown_s: f32,
    pending_attempt: Option<PendingVoteAttempt>,
    pub restored_reason: Option<String>,
}

impl VoteExtTracker {
    pub fn reset(&mut self) {
        self.queued = None;
        self.dispatch_cooldown_s = 0.0;
        self.pending_attempt = None;
        self.restored_reason = None;
    }

    /// Replaces any pending queued vote with `vote` and sets a short post-vote dispatch delay.
    pub fn enqueue(&mut self, vote: QueuedVote) {
        self.queued = Some(vote);
        self.dispatch_cooldown_s = DISPATCH_DELAY_AFTER_END_S;
    }

    /// Cancels the queued vote and returns true when one was active.
    pub fn cancel(&mut self) -> bool {
        self.queued.take().is_some()
    }

    /// Starts tracking a vote call with a non-empty reason in case the server rejects it.
    pub fn record_call_attempt(&mut self, reason: &str) {
        if reason.is_empty() {
            self.pending_attempt = None;
            return;
        }
        self.pending_attempt = Some(PendingVoteAttempt {
            reason: reason.to_owned(),
            elapsed_s: 0.0,
        });
    }

    /// Confirms the last vote call succeeded once `SvVoteSet` announces it.
    pub fn on_vote_started(&mut self) {
        self.pending_attempt = None;
        self.restored_reason = None;
    }

    /// Immediately restores the pending reason when the server sends a rejection system message.
    pub fn on_server_message(&mut self, msg: &str, keep_failed_reason: bool) {
        if !keep_failed_reason {
            return;
        }
        if let Some(pending) = &self.pending_attempt
            && looks_like_vote_rejection(msg)
        {
            self.restored_reason = Some(pending.reason.clone());
            self.pending_attempt = None;
        }
    }

    /// Advances failure timeout and returns a due queued vote once the current vote ends.
    pub fn update(
        &mut self,
        dt_s: f32,
        voting_active: bool,
        keep_failed_reason: bool,
        queue_enabled: bool,
    ) -> Option<QueuedVote> {
        let dt = dt_s.clamp(0.0, 0.25);

        if let Some(pending) = &mut self.pending_attempt {
            pending.elapsed_s += dt;
            if pending.elapsed_s >= FAILED_VOTE_TIMEOUT_S {
                if keep_failed_reason {
                    self.restored_reason = Some(pending.reason.clone());
                }
                self.pending_attempt = None;
            }
        } else if !keep_failed_reason {
            self.restored_reason = None;
        }

        if !queue_enabled {
            self.queued = None;
            self.dispatch_cooldown_s = DISPATCH_DELAY_AFTER_END_S;
            return None;
        }

        if voting_active {
            self.dispatch_cooldown_s = DISPATCH_DELAY_AFTER_END_S;
            return None;
        }

        if self.queued.is_some() {
            self.dispatch_cooldown_s = (self.dispatch_cooldown_s - dt).max(0.0);
            if self.dispatch_cooldown_s <= 0.0 {
                return self.queued.take();
            }
        }
        None
    }
}

fn looks_like_vote_rejection(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("vote")
        && (lower.contains("wait")
            || lower.contains("already")
            || lower.contains("allowed")
            || lower.contains("cannot")
            || lower.contains("can't")
            || lower.contains("fail")
            || lower.contains("disabled")
            || lower.contains("spectator"))
        || msg.contains("голосован")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_waits_for_active_vote_then_dispatches_after_delay() {
        let mut tracker = VoteExtTracker::default();
        tracker.enqueue(QueuedVote {
            kind: VoteCallKind::Option,
            value: "Restart".to_owned(),
            reason: "stuck".to_owned(),
            display_label: "Restart".to_owned(),
        });

        assert_eq!(tracker.update(0.25, true, true, true), None);
        assert!(tracker.queued.is_some());

        // still cooling down briefly right after vote closes
        assert_eq!(tracker.update(0.1, false, true, true), None);
        let due = tracker.update(0.15, false, true, true);
        assert!(due.is_some());
        assert_eq!(due.unwrap().value, "Restart");
        assert!(tracker.queued.is_none());
    }

    #[test]
    fn restores_reason_on_rejection_or_timeout_and_clears_on_success() {
        let mut tracker = VoteExtTracker::default();
        tracker.record_call_attempt("griefing");
        tracker.on_server_message("There's already a vote in progress", true);
        assert_eq!(tracker.restored_reason.as_deref(), Some("griefing"));

        tracker.record_call_attempt("afk");
        tracker.on_vote_started();
        assert_eq!(tracker.restored_reason, None);
        for _ in 0..8 {
            tracker.update(0.25, false, true, true);
        }
        assert_eq!(tracker.restored_reason, None);

        tracker.record_call_attempt("lag");
        for _ in 0..8 {
            tracker.update(0.25, false, true, true);
        }
        assert_eq!(tracker.restored_reason.as_deref(), Some("lag"));
    }
}
