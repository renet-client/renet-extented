//! Domain state, animations, morphing, and stacking logic for world-space floating chat bubbles.

use renet_graphics::ColorRgba;
use renet_protocol::system::MAX_CLIENTS;

pub const DEFAULT_FLOATING_CHAT_BG_COLOR: u32 = 0;
pub const FLOATING_CHAT_DEFAULT_DURATION_S: i32 = 4;

pub const FLOATING_CHAT_ANIM_SLIDE_FADE: i32 = 0;
pub const FLOATING_CHAT_ANIM_FADE: i32 = 1;
pub const FLOATING_CHAT_ANIM_POP_SLIDE: i32 = 2;
pub const FLOATING_CHAT_ANIM_OFF: i32 = 3;

const ENTER_DURATION_S: f32 = 0.20;
const EXIT_DURATION_S: f32 = 0.45;
const MORPH_DURATION_S: f32 = 0.22;
const STATUS_FADE_SPEED: f32 = 10.0;
const REMOTE_SUPPRESS_AFTER_SEND_S: f32 = 0.35;
const MAX_STORED_PER_CLIENT: usize = 8;

/// Single sent chat bubble tracked for a specific player.
#[derive(Clone, Debug)]
pub struct FloatingChatMessage {
    pub id: u64,
    pub client_id: usize,
    pub text: String,
    pub color: ColorRgba,
    pub repeat_count: i32,
    pub age_s: f32,
    pub lifetime_s: f32,
    pub fading_out: bool,
    pub anim_y: f32,
    pub anim_y_init: bool,
    pub morph_from: Option<(f32, f32)>,
    pub morph_t: f32,
}

impl FloatingChatMessage {
    /// Returns formatted message text including repeat suffix when repeated.
    pub fn display_text(&self) -> String {
        if self.repeat_count > 1 {
            format!("{} ({})", self.text, self.repeat_count)
        } else {
            self.text.clone()
        }
    }

    /// Returns `(enter_progress, box_alpha, text_alpha, scale)` for the current frame.
    pub fn animation_factors(&self, anim_mode: i32) -> (f32, f32, f32, f32) {
        if anim_mode == FLOATING_CHAT_ANIM_OFF {
            let alive = f32::from(self.age_s < self.lifetime_s && !self.fading_out);
            return (1.0, alive, alive, 1.0);
        }

        let enter_raw = (self.age_s / ENTER_DURATION_S).clamp(0.0, 1.0);
        let enter = 1.0 - (1.0 - enter_raw).powi(3);
        let exit_dur = EXIT_DURATION_S.min(self.lifetime_s.max(0.1));
        let remaining = (self.lifetime_s - self.age_s).max(0.0);
        let exit_raw = (remaining / exit_dur).clamp(0.0, 1.0);
        let exit = exit_raw * exit_raw * (3.0 - 2.0 * exit_raw);

        if self.morph_from.is_some() {
            // keep background solid while morphing from status/typing box; fade text smoothly in
            return (enter, exit, (enter * exit).clamp(0.0, 1.0), 1.0);
        }

        let alpha = (enter * exit).clamp(0.0, 1.0);
        let scale = if anim_mode == FLOATING_CHAT_ANIM_POP_SLIDE {
            0.88 + 0.12 * enter
        } else {
            1.0
        };
        (enter, alpha, alpha, scale)
    }

    /// Interpolates current box `(width, height)` when morphing from a prior status/typing bubble.
    pub fn morphed_size(&self, target_w: f32, target_h: f32, anim_mode: i32) -> (f32, f32) {
        if anim_mode == FLOATING_CHAT_ANIM_OFF {
            return (target_w, target_h);
        }
        let Some((mw, mh)) = self.morph_from else {
            return (target_w, target_h);
        };
        let t = self.morph_t.clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        (mw + (target_w - mw) * ease, mh + (target_h - mh) * ease)
    }

    pub fn is_expired(&self) -> bool {
        self.age_s >= self.lifetime_s
    }
}

/// Mode of the single bottom status/composing bubble shown below sent messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingStatusKind {
    #[default]
    None,
    LocalTyping,
    RemoteTypingDots,
}

/// Per-client bottom status/typing bubble state (either live local typing or remote `Typing...`).
#[derive(Clone, Debug, Default)]
pub struct FloatingClientStatus {
    pub kind: FloatingStatusKind,
    pub active: bool,
    pub text: String,
    pub color: ColorRgba,
    pub alpha_factor: f32,
    pub dot_phase_s: f32,
    pub last_box_size: Option<(f32, f32)>,
    pub morph_size: Option<(f32, f32)>,
    suppress_remote_s: f32,
}

impl FloatingClientStatus {
    fn clear_immediate(&mut self) {
        self.kind = FloatingStatusKind::None;
        self.active = false;
        self.text.clear();
        self.alpha_factor = 0.0;
        self.last_box_size = None;
        self.morph_size = None;
    }
}

/// Per-client floating chat queues and bottom status/typing slots.
#[derive(Clone, Debug)]
pub struct FloatingChatTracker {
    next_id: u64,
    per_client: Vec<Vec<FloatingChatMessage>>,
    statuses: Vec<FloatingClientStatus>,
}

impl Default for FloatingChatTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl FloatingChatTracker {
    pub fn new() -> Self {
        let count = MAX_CLIENTS as usize;
        Self {
            next_id: 1,
            per_client: vec![Vec::new(); count],
            statuses: vec![FloatingClientStatus::default(); count],
        }
    }

    pub fn reset(&mut self) {
        for queue in &mut self.per_client {
            queue.clear();
        }
        for st in &mut self.statuses {
            *st = FloatingClientStatus::default();
        }
    }

    pub fn client_messages(&self, client_id: usize) -> &[FloatingChatMessage] {
        self.per_client
            .get(client_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn client_messages_mut(&mut self, client_id: usize) -> &mut [FloatingChatMessage] {
        self.per_client
            .get_mut(client_id)
            .map(Vec::as_mut_slice)
            .unwrap_or(&mut [])
    }

    pub fn client_status(&self, client_id: usize) -> Option<&FloatingClientStatus> {
        self.statuses.get(client_id)
    }

    pub fn client_status_mut(&mut self, client_id: usize) -> Option<&mut FloatingClientStatus> {
        self.statuses.get_mut(client_id)
    }

    /// Pushes a sent chat message, replacing any active status/typing bubble cleanly via size morph.
    pub fn push_message(
        &mut self,
        client_id: usize,
        text: String,
        color: ColorRgba,
        duration_s: i32,
        max_active: i32,
        anim_mode: i32,
    ) {
        if text.is_empty() || client_id >= self.per_client.len() {
            return;
        }
        let lifetime_s = duration_s.clamp(1, 30) as f32;
        let cap = max_active.clamp(1, 6) as usize;
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);

        // capture outgoing status/typing box size before clearing so the sent message morphs in slot 1
        let morph_from = self
            .statuses
            .get_mut(client_id)
            .and_then(|st| {
                let prev = if st.alpha_factor > 0.05 {
                    st.last_box_size
                } else {
                    None
                };
                st.clear_immediate();
                st.suppress_remote_s = REMOTE_SUPPRESS_AFTER_SEND_S;
                prev
            })
            .filter(|_| anim_mode != FLOATING_CHAT_ANIM_OFF);

        let queue = &mut self.per_client[client_id];
        queue.push(FloatingChatMessage {
            id,
            client_id,
            text,
            color,
            repeat_count: 1,
            age_s: 0.0,
            lifetime_s,
            fading_out: false,
            anim_y: 0.0,
            anim_y_init: false,
            morph_from,
            morph_t: if morph_from.is_some() { 0.0 } else { 1.0 },
        });

        let mut active_count = queue.iter().filter(|m| !m.fading_out).count();
        for msg in queue.iter_mut() {
            if active_count <= cap {
                break;
            }
            if !msg.fading_out {
                msg.fading_out = true;
                active_count -= 1;
                if anim_mode == FLOATING_CHAT_ANIM_OFF {
                    msg.age_s = msg.lifetime_s;
                } else {
                    let fade_start = (msg.lifetime_s - EXIT_DURATION_S).max(0.0);
                    msg.age_s = msg.age_s.max(fade_start);
                }
            }
        }
        queue.retain(|m| !m.is_expired());
        if queue.len() > MAX_STORED_PER_CLIENT {
            let excess = queue.len() - MAX_STORED_PER_CLIENT;
            queue.drain(..excess);
        }
    }

    /// Updates repeat count and refreshes lifetime when the player sends an identical consecutive line.
    pub fn bump_repeat(
        &mut self,
        client_id: usize,
        text: &str,
        repeat_count: i32,
        duration_s: i32,
    ) {
        let Some(queue) = self.per_client.get_mut(client_id) else {
            return;
        };
        if let Some(last) = queue.iter_mut().rev().find(|m| !m.fading_out && m.text == text) {
            last.repeat_count = repeat_count.max(1);
            last.age_s = 0.0;
            last.lifetime_s = duration_s.clamp(1, 30) as f32;
        }
    }

    /// Advances bubble timers, morph progress, and removes expired messages.
    pub fn update(&mut self, dt_s: f32, enabled: bool) {
        if !enabled {
            self.reset();
            return;
        }
        let dt = dt_s.clamp(0.0, 0.25);
        for queue in &mut self.per_client {
            for msg in queue.iter_mut() {
                msg.age_s += dt;
                if msg.morph_t < 1.0 {
                    msg.morph_t = (msg.morph_t + dt / MORPH_DURATION_S).min(1.0);
                }
            }
            queue.retain(|m| !m.is_expired());
        }
    }

    /// Synchronizes bottom status/typing bubble for client `cid` (live typing for self, `Typing...` for others).
    #[allow(clippy::too_many_arguments)]
    pub fn sync_client_status(
        &mut self,
        cid: usize,
        dt_s: f32,
        wanted: Option<(FloatingStatusKind, String, ColorRgba)>,
        remote_chatting_raw: bool,
        anim_mode: i32,
    ) {
        let Some(st) = self.statuses.get_mut(cid) else {
            return;
        };
        let dt = dt_s.clamp(0.0, 0.25);
        if !remote_chatting_raw {
            st.suppress_remote_s = 0.0;
        } else if st.suppress_remote_s > 0.0 {
            st.suppress_remote_s = (st.suppress_remote_s - dt).max(0.0);
        }

        let effective = match wanted {
            Some((FloatingStatusKind::RemoteTypingDots, _, _)) if st.suppress_remote_s > 0.0 => {
                None
            }
            other => other,
        };

        if let Some((kind, text, color)) = effective {
            if kind == FloatingStatusKind::LocalTyping {
                st.suppress_remote_s = 0.0;
            }
            st.active = true;
            st.kind = kind;
            st.text = text;
            st.color = color;
            st.dot_phase_s += dt;
        } else {
            st.active = false;
        }

        let target = if st.active { 1.0 } else { 0.0 };
        if anim_mode == FLOATING_CHAT_ANIM_OFF {
            st.alpha_factor = target;
        } else {
            let step = (dt * STATUS_FADE_SPEED).clamp(0.0, 1.0);
            st.alpha_factor += (target - st.alpha_factor) * step;
            if (target - st.alpha_factor).abs() < 0.01 {
                st.alpha_factor = target;
            }
        }
        if !st.active && st.alpha_factor <= 0.01 {
            st.kind = FloatingStatusKind::None;
            st.text.clear();
            st.last_box_size = None;
            st.morph_size = None;
            st.dot_phase_s = 0.0;
        }
    }
}

/// Formats local live typing bubble text: keeps `All: ` / `Team: ` while empty, removes prefix when typing.
pub fn format_typing_preview(
    raw_input: &str,
    is_team: bool,
    all_label: &str,
    team_label: &str,
) -> String {
    if raw_input.is_empty() {
        let prefix = if is_team { team_label } else { all_label };
        format!("{prefix}: ")
    } else {
        raw_input.to_owned()
    }
}

/// Caps corner rounding to at most 25% of the shorter box edge so bubbles stay rounded rectangles rather than pills.
pub fn clamp_floating_box_rounding(requested: f32, width: f32, height: f32) -> f32 {
    let max_rect_rounding = (width.min(height) * 0.25).max(0.0);
    requested.max(0.0).min(max_rect_rounding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_max_active_limit_with_fade_and_expires_after_duration() {
        let mut tracker = FloatingChatTracker::new();
        let white = ColorRgba::new(1.0, 1.0, 1.0, 1.0);
        tracker.push_message(3, "one".to_owned(), white, 4, 2, FLOATING_CHAT_ANIM_SLIDE_FADE);
        tracker.push_message(3, "two".to_owned(), white, 4, 2, FLOATING_CHAT_ANIM_SLIDE_FADE);
        tracker.push_message(3, "three".to_owned(), white, 4, 2, FLOATING_CHAT_ANIM_SLIDE_FADE);

        let msgs = tracker.client_messages(3);
        assert_eq!(msgs.len(), 3);
        assert!(msgs[0].fading_out);
        assert!(!msgs[1].fading_out);
        assert!(!msgs[2].fading_out);

        for _ in 0..4 {
            tracker.update(0.25, true);
        }
        let msgs = tracker.client_messages(3);
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].text, "two");
        assert_eq!(msgs[1].text, "three");

        for _ in 0..16 {
            tracker.update(0.25, true);
        }
        assert!(tracker.client_messages(3).is_empty());
    }

    #[test]
    fn rounding_never_turns_short_bubble_into_pill() {
        let r = clamp_floating_box_rounding(14.0, 32.0, 28.0);
        assert!(r <= 7.0 + 1e-4);
        assert!(r < 14.0);
    }

    #[test]
    fn typing_preview_shows_channel_prefix_only_while_empty() {
        assert_eq!(format_typing_preview("", false, "All", "Team"), "All: ");
        assert_eq!(format_typing_preview("", true, "All", "Team"), "Team: ");
        assert_eq!(format_typing_preview("hello", true, "All", "Team"), "hello");
    }

    #[test]
    fn send_immediately_replaces_status_and_hands_off_morph_size() {
        let mut tracker = FloatingChatTracker::new();
        let white = ColorRgba::new(1.0, 1.0, 1.0, 1.0);
        tracker.sync_client_status(
            2,
            0.25,
            Some((FloatingStatusKind::RemoteTypingDots, "Typing".to_owned(), white)),
            true,
            FLOATING_CHAT_ANIM_SLIDE_FADE,
        );
        tracker.client_status_mut(2).unwrap().last_box_size = Some((90.0, 30.0));
        assert!(tracker.client_status(2).unwrap().alpha_factor > 0.5);

        tracker.push_message(2, "hello world!".to_owned(), white, 4, 2, FLOATING_CHAT_ANIM_SLIDE_FADE);
        let st = tracker.client_status(2).unwrap();
        assert_eq!(st.alpha_factor, 0.0);
        assert_eq!(st.kind, FloatingStatusKind::None);

        let msg = &tracker.client_messages(2)[0];
        assert_eq!(msg.morph_from, Some((90.0, 30.0)));
        assert_eq!(msg.morphed_size(180.0, 38.0, FLOATING_CHAT_ANIM_SLIDE_FADE), (90.0, 30.0));
        tracker.update(0.25, true);
        assert_eq!(
            tracker.client_messages(2)[0].morphed_size(180.0, 38.0, FLOATING_CHAT_ANIM_SLIDE_FADE),
            (180.0, 38.0)
        );
    }

    #[test]
    fn repeat_bump_updates_count_and_resets_age() {
        let mut tracker = FloatingChatTracker::new();
        let white = ColorRgba::new(1.0, 1.0, 1.0, 1.0);
        tracker.push_message(1, "lol".to_owned(), white, 4, 2, FLOATING_CHAT_ANIM_SLIDE_FADE);
        for _ in 0..8 {
            tracker.update(0.25, true);
        }
        assert!(tracker.client_messages(1)[0].age_s > 1.5);
        tracker.bump_repeat(1, "lol", 3, 4);
        let msg = &tracker.client_messages(1)[0];
        assert_eq!(msg.display_text(), "lol (3)");
        assert_eq!(msg.age_s, 0.0);
    }
}
