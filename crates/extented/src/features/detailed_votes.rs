//! Detailed HUD vote bar and voter-count breakdown (`re_detailed_votes_*`).

use renet_graphics::{ColorRgba, Corners};
use renet_text::{DEFAULT_TEXT_COLOR, TEXTALIGN_MC, TEXTALIGN_ML, TEXTALIGN_MR};
use renet_ui::{UiCtx, UiRect};

pub const VOTE_YES_COLOR: ColorRgba = ColorRgba::new(0.2, 0.9, 0.2, 0.85);
pub const VOTE_NO_COLOR: ColorRgba = ColorRgba::new(0.9, 0.2, 0.2, 0.85);
pub const VOTE_ENHANCED_BG_COLOR: ColorRgba = ColorRgba::new(0.18, 0.20, 0.24, 0.82);
pub const VOTE_PANEL_BG_COLOR: ColorRgba = ColorRgba::new(0.0, 0.0, 0.0, 0.4);

pub const VOTE_BAR_BASE_HEIGHT: f32 = 4.0;
pub const VOTE_BAR_ENHANCED_HEIGHT: f32 = 9.0;
pub const VOTE_COUNTS_PANEL_GAP: f32 = 2.5;
pub const VOTE_COUNTS_PANEL_HEIGHT: f32 = 12.0;
const VOTE_BAR_FONT_SIZE: f32 = 5.5;
const VOTE_BAR_LABEL_PAD: f32 = 3.0;

/// Normalized counts, percentages, and bar fractions for the HUD vote widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailedVoteBreakdown {
    pub yes: i32,
    pub no: i32,
    pub pass: i32,
    pub total: i32,
    pub yes_pct: i32,
    pub no_pct: i32,
    pub yes_ratio: f32,
    pub no_ratio: f32,
}

impl DetailedVoteBreakdown {
    pub fn from_counts(yes: i32, no: i32, pass: i32, total: i32) -> Self {
        let yes = yes.max(0);
        let no = no.max(0);
        let pass = pass.max(0);
        let total = total.max(0);
        if total == 0 {
            return Self {
                yes,
                no,
                pass,
                total,
                yes_pct: 0,
                no_pct: 0,
                yes_ratio: 0.0,
                no_ratio: 0.0,
            };
        }

        let t = total as f32;
        let yes_ratio = (yes as f32 / t).clamp(0.0, 1.0);
        let no_ratio = (no as f32 / t).clamp(0.0, (1.0 - yes_ratio).max(0.0));
        let yes_pct = ((yes as f32 * 100.0) / t).round() as i32;
        let no_pct = ((no as f32 * 100.0) / t).round() as i32;

        Self {
            yes,
            no,
            pass,
            total,
            yes_pct,
            no_pct,
            yes_ratio,
            no_ratio,
        }
    }
}

/// Computes the main HUD vote panel height for the active bar mode.
pub fn vote_panel_height(enhanced_bar: bool) -> f32 {
    let mut h = 38.0;
    if enhanced_bar {
        h += VOTE_BAR_ENHANCED_HEIGHT - VOTE_BAR_BASE_HEIGHT;
    }
    h
}

/// Computes the standalone single-row voter counts card below `vote_panel`.
pub fn vote_counts_panel_rect(vote_panel: UiRect) -> UiRect {
    UiRect::new(
        vote_panel.x,
        vote_panel.y + vote_panel.h + VOTE_COUNTS_PANEL_GAP,
        vote_panel.w,
        VOTE_COUNTS_PANEL_HEIGHT,
    )
}

fn bar_segment_label(
    ui: &mut UiCtx<'_>,
    rect: UiRect,
    text: &str,
    color: ColorRgba,
) {
    let w = ui
        .text
        .text_width(ui.gfx, VOTE_BAR_FONT_SIZE, text, None, -1.0, 0);
    if rect.w >= w + VOTE_BAR_LABEL_PAD {
        ui.text.set_text_color(color);
        ui.label(&rect, text, VOTE_BAR_FONT_SIZE, TEXTALIGN_MC);
    }
}

/// Renders the adapted taller vote bar with positive %, unvoted count, and negative %.
pub fn render_enhanced_vote_bar(
    ui: &mut UiCtx<'_>,
    bars: UiRect,
    breakdown: &DetailedVoteBreakdown,
) {
    bars.draw(ui.gfx, VOTE_ENHANCED_BG_COLOR, Corners::ALL, bars.h * 0.5);

    let yes_w = if breakdown.yes > 0 {
        bars.w * breakdown.yes_ratio
    } else {
        0.0
    };
    let no_w = if breakdown.no > 0 {
        bars.w * breakdown.no_ratio
    } else {
        0.0
    };

    if yes_w > 0.0 {
        let (yes_area, _) = bars.v_split_left(yes_w);
        let corners = if yes_w >= bars.w - 0.5 {
            Corners::ALL
        } else {
            Corners::L
        };
        let r = (bars.h * 0.5).min(yes_area.w * 0.5);
        yes_area.draw(ui.gfx, VOTE_YES_COLOR, corners, r);
    }

    if no_w > 0.0 {
        let (_, no_area) = bars.v_split_right(no_w);
        let corners = if no_w >= bars.w - 0.5 {
            Corners::ALL
        } else {
            Corners::R
        };
        let r = (bars.h * 0.5).min(no_area.w * 0.5);
        no_area.draw(ui.gfx, VOTE_NO_COLOR, corners, r);
    }

    if breakdown.total > 0 {
        if yes_w > 0.0 {
            let (yes_area, _) = bars.v_split_left(yes_w);
            let txt = format!("{}%", breakdown.yes_pct);
            bar_segment_label(ui, yes_area, &txt, DEFAULT_TEXT_COLOR);
        }
        if no_w > 0.0 {
            let (_, no_area) = bars.v_split_right(no_w);
            let txt = format!("{}%", breakdown.no_pct);
            bar_segment_label(ui, no_area, &txt, DEFAULT_TEXT_COLOR);
        }
    }
    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

/// Renders the standalone single-row card beneath `vote_panel`: yes left, unvoted/total centered, no right.
pub fn render_vote_counts_panel(
    ui: &mut UiCtx<'_>,
    vote_panel: UiRect,
    breakdown: &DetailedVoteBreakdown,
) {
    let panel = vote_counts_panel_rect(vote_panel);
    panel.draw(ui.gfx, VOTE_PANEL_BG_COLOR, Corners::R, 3.0);
    let row = panel.margin(3.0);

    let yes_txt = breakdown.yes.to_string();
    let center_txt = format!("{} / {}", breakdown.pass, breakdown.total);
    let no_txt = breakdown.no.to_string();

    ui.text.set_text_color(VOTE_YES_COLOR);
    ui.label(&row, &yes_txt, 6.0, TEXTALIGN_ML);

    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
    ui.label(&row, &center_txt, 6.0, TEXTALIGN_MC);

    ui.text.set_text_color(VOTE_NO_COLOR);
    ui.label(&row, &no_txt, 6.0, TEXTALIGN_MR);

    ui.text.set_text_color(DEFAULT_TEXT_COLOR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_height_and_counts_card_rect() {
        assert_eq!(vote_panel_height(false), 38.0);
        assert_eq!(vote_panel_height(true), 43.0);
        let main = UiRect::new(0.0, 60.0, 120.0, 43.0);
        let sub = vote_counts_panel_rect(main);
        assert_eq!(sub.x, 0.0);
        assert_eq!(sub.y, 60.0 + 43.0 + VOTE_COUNTS_PANEL_GAP);
        assert_eq!(sub.w, 120.0);
        assert_eq!(sub.h, VOTE_COUNTS_PANEL_HEIGHT);
    }

    #[test]
    fn breakdown_handles_zero_and_clamps_overflow() {
        let empty = DetailedVoteBreakdown::from_counts(0, 0, 0, 0);
        assert_eq!(empty.yes_pct, 0);
        assert_eq!(empty.no_pct, 0);
        assert_eq!(empty.yes_ratio, 0.0);
        assert_eq!(empty.no_ratio, 0.0);

        let normal = DetailedVoteBreakdown::from_counts(2, 1, 3, 6);
        assert_eq!(normal.yes_pct, 33);
        assert_eq!(normal.no_pct, 17);
        assert!((normal.yes_ratio - 2.0 / 6.0).abs() < 1e-6);
        assert!((normal.no_ratio - 1.0 / 6.0).abs() < 1e-6);

        let overflow = DetailedVoteBreakdown::from_counts(5, 4, 0, 6);
        assert!(overflow.yes_ratio + overflow.no_ratio <= 1.0 + 1e-6);
    }
}
