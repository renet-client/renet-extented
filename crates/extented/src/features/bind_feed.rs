//! Held on-screen bind execution display (`re_bind_feed*`).

use std::collections::VecDeque;

use renet_console::binds::BindTriggerEvent;
use renet_graphics::{ColorRgba, Corners, Graphics};
use renet_text::{FontPreset, TEXTFLAG_RENDER, TextCursor, TextRender};
use renet_ui::UiRect;

use crate::config::ExtentedConfig;

const MAX_BIND_FEED_ENTRIES: usize = 24;
const SCREEN_MARGIN_PX: f32 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct BindFeedEntry {
    pub id: u64,
    pub key: i32,
    pub modifier_mask: i32,
    pub key_name: String,
    pub command: String,
}

impl BindFeedEntry {
    pub fn display_text(&self, show_keys: bool) -> String {
        if show_keys && !self.key_name.is_empty() {
            format!("[{}] {}", self.key_name, self.command)
        } else {
            self.command.clone()
        }
    }
}

/// Tracks active held binds for instant comma-separated display.
#[derive(Clone, Debug, Default)]
pub struct BindFeedTracker {
    entries: VecDeque<BindFeedEntry>,
    next_id: u64,
}

impl BindFeedTracker {
    pub fn reset(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn sync_held(&mut self, active: &[BindTriggerEvent]) {
        let mut next = VecDeque::with_capacity(active.len().min(MAX_BIND_FEED_ENTRIES));
        for ev in active {
            let cmd = ev.command.trim();
            if cmd.is_empty() {
                continue;
            }
            if let Some(existing) = self
                .entries
                .iter()
                .find(|e| e.key == ev.key && e.modifier_mask == ev.modifier_mask && e.command == cmd)
            {
                let mut updated = existing.clone();
                updated.key_name = ev.key_name.trim().to_owned();
                if next.len() >= MAX_BIND_FEED_ENTRIES {
                    next.pop_front();
                }
                next.push_back(updated);
            } else {
                if next.len() >= MAX_BIND_FEED_ENTRIES {
                    next.pop_front();
                }
                self.next_id = self.next_id.wrapping_add(1);
                next.push_back(BindFeedEntry {
                    id: self.next_id,
                    key: ev.key,
                    modifier_mask: ev.modifier_mask,
                    key_name: ev.key_name.trim().to_owned(),
                    command: cmd.to_owned(),
                });
            }
        }
        self.entries = next;
    }

    pub fn entries(&self) -> &VecDeque<BindFeedEntry> {
        &self.entries
    }
}

/// Formats active entries into a single comma-separated string.
pub fn format_comma_separated_binds<'a, I>(entries: I, show_keys: bool) -> String
where
    I: IntoIterator<Item = &'a BindFeedEntry>,
{
    let mut out = String::new();
    for entry in entries {
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(&entry.display_text(show_keys));
    }
    out
}

/// Wraps arbitrarily long commands across multiple lines without dropping characters.
pub fn wrap_bind_text<F>(text: &str, max_width: f32, mut measure: F) -> Vec<String>
where
    F: FnMut(&str) -> f32,
{
    let limit = max_width.max(24.0);
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for ch in raw_line.chars() {
            let mut candidate = current.clone();
            candidate.push(ch);
            if !current.is_empty() && measure(&candidate) > limit {
                if let Some(split_idx) = current.rfind([' ', ',', ';']).filter(|&idx| idx > 0) {
                    let sep = current.as_bytes()[split_idx];
                    let keep_end = if sep == b',' || sep == b';' {
                        split_idx + 1
                    } else {
                        split_idx
                    };
                    let head = current[..keep_end].trim_end().to_owned();
                    let tail = current[keep_end..].trim_start().to_owned();
                    if !head.is_empty() {
                        lines.push(head);
                        current = tail;
                        if !(current.is_empty() && ch == ' ') {
                            current.push(ch);
                        }
                        continue;
                    }
                }
                lines.push(current);
                current = String::new();
                if ch != ' ' {
                    current.push(ch);
                }
            } else {
                current.push(ch);
            }
        }
        if !current.is_empty() || lines.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Renders currently held binds comma-separated in place on the HUD.
pub fn render_bind_feed(
    gfx: &mut Graphics,
    text: &mut TextRender,
    tracker: &mut BindFeedTracker,
    cfg: &ExtentedConfig,
    screen_w: f32,
    screen_h: f32,
) {
    if cfg.bind_feed == 0 {
        if !tracker.is_empty() {
            tracker.reset();
        }
        return;
    }

    if tracker.is_empty() || screen_w <= 20.0 || screen_h <= 20.0 {
        return;
    }

    let show_keys = cfg.bind_feed_show_keys != 0;
    let combined = format_comma_separated_binds(tracker.entries(), show_keys);
    if combined.is_empty() {
        return;
    }

    let font_size = cfg.bind_feed_size.clamp(3, 12) as f32;
    let line_h = font_size * 1.24;
    let pad_x = (font_size * 0.60).clamp(2.5, 6.0);
    let pad_y = (font_size * 0.32).clamp(1.4, 3.5);
    let x_pct = cfg.bind_feed_x.clamp(0, 100);
    let y_pct = cfg.bind_feed_y.clamp(0, 100);
    let anchor_x = screen_w * (x_pct as f32 / 100.0);
    let anchor_y = screen_h * (y_pct as f32 / 100.0);
    let max_box_w = (screen_w - SCREEN_MARGIN_PX * 2.0).clamp(40.0, screen_w * 0.62);
    let max_text_w = (max_box_w - pad_x * 2.0).max(24.0);

    text.set_font_preset(FontPreset::DefaultFont);
    let lines = wrap_bind_text(&combined, max_text_w, |s| {
        text.text_width(gfx, font_size, s, None, -1.0, 0)
    });
    let mut widest = 0.0f32;
    for line in &lines {
        widest = widest.max(text.text_width(gfx, font_size, line, None, -1.0, 0));
    }

    let box_w = (widest + pad_x * 2.0).min(screen_w - SCREEN_MARGIN_PX * 2.0);
    let box_h = lines.len() as f32 * line_h + pad_y * 2.0;

    let raw_x = if x_pct <= 33 {
        anchor_x
    } else if x_pct >= 67 {
        anchor_x - box_w
    } else {
        anchor_x - box_w * 0.5
    };
    let box_x = raw_x.clamp(
        SCREEN_MARGIN_PX,
        (screen_w - SCREEN_MARGIN_PX - box_w).max(SCREEN_MARGIN_PX),
    );
    let box_y = anchor_y.clamp(
        SCREEN_MARGIN_PX,
        (screen_h - SCREEN_MARGIN_PX - box_h).max(SCREEN_MARGIN_PX),
    );

    UiRect::new(box_x, box_y, box_w, box_h).draw(
        gfx,
        ColorRgba::new(0.06, 0.08, 0.12, 0.68),
        Corners::ALL,
        2.4,
    );

    text.set_text_color(ColorRgba::new(0.96, 0.98, 1.0, 1.0));
    text.set_text_outline_color(ColorRgba::new(0.0, 0.0, 0.0, 0.72));
    for (li, line) in lines.iter().enumerate() {
        let line_x = box_x + pad_x;
        let line_y = box_y + pad_y + li as f32 * line_h;
        let mut cursor = TextCursor {
            font_size,
            line_width: -1.0,
            flags: TEXTFLAG_RENDER,
            start_x: line_x,
            start_y: line_y,
            x: line_x,
            y: line_y,
            ..TextCursor::default()
        };
        text.text_ex(gfx, &mut cursor, line, None);
    }

    text.set_text_color(renet_text::DEFAULT_TEXT_COLOR);
    text.set_text_outline_color(renet_text::DEFAULT_TEXT_OUTLINE_COLOR);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger(key: i32, key_name: &str, command: &str) -> BindTriggerEvent {
        BindTriggerEvent {
            key,
            modifier_mask: 0,
            key_name: key_name.to_owned(),
            command: command.to_owned(),
        }
    }

    #[test]
    fn bind_feed_wraps_huge_commands_without_loss() {
        let huge = "bind g \"say alpha;+fire;+hook;echo very_long_continuous_token_without_any_spaces_1234567890\"";
        let wrapped = wrap_bind_text(huge, 120.0, |s| s.chars().count() as f32 * 6.0);
        assert!(wrapped.len() >= 3);
        assert!(wrapped.iter().all(|l| l.chars().count() * 6 <= 126));
        assert!(wrapped.last().unwrap().contains("1234567890"));
    }

    #[test]
    fn bind_feed_stays_alive_while_held_and_joins_with_commas() {
        let mut tracker = BindFeedTracker::default();
        tracker.sync_held(&[trigger(1, "g", "+hook"), trigger(2, "f", "+fire")]);
        assert_eq!(tracker.len(), 2);
        assert_eq!(
            format_comma_separated_binds(tracker.entries(), false),
            "+hook, +fire"
        );
        assert_eq!(
            format_comma_separated_binds(tracker.entries(), true),
            "[g] +hook, [f] +fire"
        );

        // Release first bind: disappears immediately while second remains held.
        tracker.sync_held(&[trigger(2, "f", "+fire")]);
        assert_eq!(tracker.len(), 1);
        assert_eq!(
            format_comma_separated_binds(tracker.entries(), false),
            "+fire"
        );

        // Release all binds: clears immediately.
        tracker.sync_held(&[]);
        assert!(tracker.is_empty());
    }
}
