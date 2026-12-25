//! Detailed HUD vote bar and voter-count breakdown (`re_detailed_votes_*`).

use renet_graphics::{ColorRgba, Corners, FreeformItem, Graphics, QuadItem};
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

const CAP_ARC_STEPS: usize = 8;

fn pill_cap_theta(dist_from_edge: f32, r: f32) -> f32 {
    (1.0 - (dist_from_edge / r)).clamp(-1.0, 1.0).acos()
}

fn push_pill_cap_slices(
    freeform: &mut Vec<FreeformItem>,
    bars: UiRect,
    r: f32,
    range: (f32, f32),
    right_cap: bool,
) {
    let (a, b) = range;
    if b <= a {
        return;
    }
    let cy = bars.y + bars.h * 0.5;
    let (t_a, t_b) = if right_cap {
        (pill_cap_theta(bars.w - a, r), pill_cap_theta(bars.w - b, r))
    } else {
        (pill_cap_theta(a, r), pill_cap_theta(b, r))
    };

    for i in 0..CAP_ARC_STEPS {
        let f0 = i as f32 / CAP_ARC_STEPS as f32;
        let f1 = (i + 1) as f32 / CAP_ARC_STEPS as f32;
        let t0 = t_a + (t_b - t_a) * f0;
        let t1 = t_a + (t_b - t_a) * f1;
        let dx0 = if i == 0 {
            a
        } else if right_cap {
            bars.w - r * (1.0 - t0.cos())
        } else {
            r * (1.0 - t0.cos())
        };
        let dx1 = if i + 1 == CAP_ARC_STEPS {
            b
        } else if right_cap {
            bars.w - r * (1.0 - t1.cos())
        } else {
            r * (1.0 - t1.cos())
        };
        let dy0 = r * t0.sin();
        let dy1 = r * t1.sin();
        freeform.push(FreeformItem::new(
            bars.x + dx0,
            cy - dy0,
            bars.x + dx1,
            cy - dy1,
            bars.x + dx0,
            cy + dy0,
            bars.x + dx1,
            cy + dy1,
        ));
    }
}

fn build_pill_segment_geometry(
    bars: UiRect,
    x_start: f32,
    x_end: f32,
) -> (Vec<FreeformItem>, Option<QuadItem>) {
    let mut freeform = Vec::new();
    let r = (bars.h * 0.5).min(bars.w * 0.5);
    if r <= 0.0 || bars.w <= 0.0 {
        return (freeform, None);
    }
    let x0 = x_start.clamp(0.0, bars.w);
    let x1 = x_end.clamp(0.0, bars.w);
    if x1 <= x0 {
        return (freeform, None);
    }

    push_pill_cap_slices(&mut freeform, bars, r, (x0.max(0.0), x1.min(r)), false);

    let mid_a = x0.max(r);
    let mid_b = x1.min(bars.w - r);
    let mid_quad = (mid_b > mid_a).then(|| QuadItem::new(bars.x + mid_a, bars.y, mid_b - mid_a, bars.h));

    push_pill_cap_slices(
        &mut freeform,
        bars,
        r,
        (x0.max(bars.w - r), x1.min(bars.w)),
        true,
    );

    (freeform, mid_quad)
}

fn draw_pill_segment(
    gfx: &mut Graphics,
    bars: UiRect,
    x_start: f32,
    x_end: f32,
    color: ColorRgba,
) {
    let (freeform, mid_quad) = build_pill_segment_geometry(bars, x_start, x_end);
    if freeform.is_empty() && mid_quad.is_none() {
        return;
    }
    gfx.texture_clear();
    gfx.quads_begin();
    gfx.set_color(color);
    if !freeform.is_empty() {
        gfx.quads_draw_freeform(&freeform);
    }
    if let Some(quad) = mid_quad {
        gfx.quads_draw_tl(&[quad]);
    }
    gfx.quads_end();
}

/// Renders the adapted taller vote bar with positive %, unvoted count, and negative %.
pub fn render_enhanced_vote_bar(
    ui: &mut UiCtx<'_>,
    bars: UiRect,
    breakdown: &DetailedVoteBreakdown,
) {
    draw_pill_segment(ui.gfx, bars, 0.0, bars.w, VOTE_ENHANCED_BG_COLOR);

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
        draw_pill_segment(ui.gfx, bars, 0.0, yes_w, VOTE_YES_COLOR);
    }
    if no_w > 0.0 {
        draw_pill_segment(ui.gfx, bars, bars.w - no_w, bars.w, VOTE_NO_COLOR);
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

    #[test]
    fn pill_segment_geometry_stays_inside_pill_bounds() {
        let bars = UiRect::new(3.0, 81.0, 114.0, VOTE_BAR_ENHANCED_HEIGHT);
        let r = bars.h * 0.5;
        let cy = bars.y + r;

        for (x0, x1) in [
            (0.0, 2.0),
            (0.0, 6.9),
            (0.0, 114.0),
            (112.0, 114.0),
            (107.1, 114.0),
            (20.0, 80.0),
        ] {
            let (freeform, mid_quad) = build_pill_segment_geometry(bars, x0, x1);
            for item in freeform {
                for (px, py) in [
                    (item.x0, item.y0),
                    (item.x1, item.y1),
                    (item.x2, item.y2),
                    (item.x3, item.y3),
                ] {
                    assert!(px >= bars.x + x0 - 1e-4 && px <= bars.x + x1 + 1e-4);
                    assert!(py >= bars.y - 1e-4 && py <= bars.y + bars.h + 1e-4);
                    if px < bars.x + r {
                        let dx = (bars.x + r) - px;
                        let dy = py - cy;
                        assert!(dx * dx + dy * dy <= r * r + 1e-3);
                    } else if px > bars.x + bars.w - r {
                        let dx = px - (bars.x + bars.w - r);
                        let dy = py - cy;
                        assert!(dx * dx + dy * dy <= r * r + 1e-3);
                    }
                }
            }
            if let Some(q) = mid_quad {
                assert!(q.x >= bars.x + r - 1e-4);
                assert!(q.x + q.width <= bars.x + bars.w - r + 1e-4);
                assert!((q.height - bars.h).abs() < 1e-5);
            }
        }
    }
}
