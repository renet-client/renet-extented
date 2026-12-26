//! Auto-reply message formatting and anti-spam cooldown tracking (`re_auto_reply_*`).

use renet_protocol::system::MAX_CLIENTS;

pub const DEFAULT_AUTO_REPLY_TABBED_TEXT: &str = "Im tabbed out now";
pub const DEFAULT_AUTO_REPLY_MUTED_TEXT: &str = "Iv been muted u";

const PER_PLAYER_COOLDOWN_S: f64 = 15.0;
const GLOBAL_COOLDOWN_S: f64 = 1.0;

const TEAM_GLOBAL: i32 = 0;
const TEAM_TEAM: i32 = 1;
const TEAM_WHISPER_RECV: i32 = 3;

/// Selects and formats an auto-reply `(target_team, line)` for a tagged incoming message.
#[allow(clippy::too_many_arguments)]
pub fn build_auto_reply(
    sender_name: &str,
    incoming_team: i32,
    is_muted: bool,
    window_active: bool,
    muted_enabled: bool,
    muted_text: &str,
    tabbed_enabled: bool,
    tabbed_text: &str,
) -> Option<(i32, String)> {
    let raw_reply = if is_muted {
        if !muted_enabled {
            return None;
        }
        resolve_reply_text(muted_text, DEFAULT_AUTO_REPLY_MUTED_TEXT)
    } else if !window_active && tabbed_enabled {
        resolve_reply_text(tabbed_text, DEFAULT_AUTO_REPLY_TABBED_TEXT)
    } else {
        return None;
    };

    if sender_name.trim().is_empty() {
        return None;
    }

    let formatted = match incoming_team {
        TEAM_TEAM => (TEAM_TEAM, format!("{sender_name}: {raw_reply}")),
        TEAM_WHISPER_RECV => {
            let escaped = sender_name.replace('\\', "\\\\").replace('"', "\\\"");
            (TEAM_GLOBAL, format!("/w \"{escaped}\" {raw_reply}"))
        }
        _ => (TEAM_GLOBAL, format!("{sender_name}: {raw_reply}")),
    };
    Some(formatted)
}

fn resolve_reply_text<'a>(configured: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = configured.trim();
    if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    }
}

/// Enforces per-player (15s) and global (1s) anti-spam cooldowns for outgoing auto-replies.
#[derive(Clone, Debug)]
pub struct AutoReplyTracker {
    last_player_reply_s: Vec<Option<f64>>,
    last_global_reply_s: Option<f64>,
}

impl Default for AutoReplyTracker {
    fn default() -> Self {
        Self {
            last_player_reply_s: vec![None; MAX_CLIENTS as usize],
            last_global_reply_s: None,
        }
    }
}

impl AutoReplyTracker {
    pub fn reset(&mut self) {
        self.last_player_reply_s.fill(None);
        self.last_global_reply_s = None;
    }

    /// Returns `true` and records timestamps when `client_id` is outside cooldowns.
    pub fn try_acquire(&mut self, now_s: f64, client_id: usize) -> bool {
        if client_id >= self.last_player_reply_s.len() {
            return false;
        }
        if let Some(last_global) = self.last_global_reply_s
            && now_s - last_global < GLOBAL_COOLDOWN_S
        {
            return false;
        }
        if let Some(last_player) = self.last_player_reply_s[client_id]
            && now_s - last_player < PER_PLAYER_COOLDOWN_S
        {
            return false;
        }
        self.last_global_reply_s = Some(now_s);
        self.last_player_reply_s[client_id] = Some(now_s);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_auto_reply_respects_priority_channels_and_defaults() {
        // Muted takes priority over tabbed-out and does not fall back to tabbed-out when disabled.
        assert_eq!(
            build_auto_reply("ppl", 0, true, false, true, "", true, "away"),
            Some((0, "ppl: Iv been muted u".to_owned()))
        );
        assert_eq!(
            build_auto_reply("ppl", 0, true, false, false, "muted", true, "away"),
            None
        );
        // Team chat replies in team channel; incoming whisper uses /w.
        assert_eq!(
            build_auto_reply("ppl", 1, false, false, false, "", true, ""),
            Some((1, "ppl: Im tabbed out now".to_owned()))
        );
        assert_eq!(
            build_auto_reply("p \"q\"", 3, false, false, false, "", true, "afk"),
            Some((0, "/w \"p \\\"q\\\"\" afk".to_owned()))
        );
        // Active window with unmuted sender never triggers tabbed-out reply.
        assert_eq!(
            build_auto_reply("ppl", 0, false, true, true, "m", true, "away"),
            None
        );
    }

    #[test]
    fn tracker_enforces_per_player_and_global_cooldowns() {
        let mut t = AutoReplyTracker::default();
        assert!(t.try_acquire(10.0, 1));
        assert!(!t.try_acquire(10.5, 2));
        assert!(t.try_acquire(11.1, 2));
        assert!(!t.try_acquire(24.9, 1));
        assert!(t.try_acquire(25.1, 1));
        t.reset();
        assert!(t.try_acquire(25.2, 1));
    }
}
