//! HUD rendering and card layout for the top-right notification stack.

use renet_graphics::{ColorRgba, Corners, Graphics, Vec2};
use renet_text::{DEFAULT_TEXT_COLOR, DEFAULT_TEXT_OUTLINE_COLOR, FontPreset, TextRender};

use super::domain::{
    NOTIFY_ANIM_FADE, NOTIFY_ANIM_OFF, NOTIFY_ANIM_POP_SLIDE, NOTIFY_ANIM_SLIDE_FADE,
    NotificationCenter, NotificationIcon, NotificationItem, NotificationOccupiedRect,
    NotificationVisual,
};
use crate::config::ExtentedConfig;
use crate::features::info_panel::unpack_hsla_color;

const RIGHT_MARGIN: f32 = 6.0;
const PAD_X: f32 = 5.0;
const PAD_Y: f32 = 3.8;
const ACCENT_W: f32 = 2.2;
const PROGRESS_H: f32 = 1.2;
const MAX_BODY_LINES: usize = 2;

/// Host callbacks implemented by `gameclient` to draw game sprites and tee skins.
pub trait NotificationRenderHost<T> {
    #[allow(clippy::too_many_arguments)]
    fn render_tee(
        &mut self,
        gfx: &mut Graphics,
        tee: &T,
        pos: Vec2,
        size: f32,
        emote: i32,
        dir: Vec2,
        alpha: f32,
    );
    fn render_race_flag(&mut self, gfx: &mut Graphics, x: f32, y: f32, size: f32, alpha: f32);
    fn render_weapon(
        &mut self,
        gfx: &mut Graphics,
        weapon: i32,
        x: f32,
        y: f32,
        size: f32,
        alpha: f32,
    );
}

struct CardMeasure {
    width: f32,
    height: f32,
    title_text: String,
    body_lines: Vec<String>,
    visual_w: f32,
    title_size: f32,
    body_size: f32,
    has_accent: bool,
    accent_right: bool,
    has_progress: bool,
    progress_top: bool,
}

/// Renders active notifications in the top-right corner of the 300-unit HUD screen.
#[allow(clippy::too_many_arguments)]
pub fn render_notifications<T>(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    center: &mut NotificationCenter<T>,
    host: &mut dyn NotificationRenderHost<T>,
    hud_width: f32,
    base_top_y: f32,
    dt_s: f32,
) {
    center.clear_occupied_rects();
    if cfg.notify_center == 0 || center.items().is_empty() {
        return;
    }

    let max_visible = cfg.notify_max_visible.clamp(1, 8) as usize;
    let gap = cfg.notify_gap.clamp(0, 10) as f32;
    let mut target_y = (base_top_y + cfg.notify_offset_y as f32).max(2.0);
    let smooth_y = if cfg.notify_anim == NOTIFY_ANIM_OFF {
        1.0
    } else {
        1.0 - (-18.0 * dt_s.clamp(0.0, 0.05)).exp()
    };

    let mut rects = Vec::with_capacity(max_visible);
    {
        let items = center.items_mut();
        let start_idx = items.len().saturating_sub(max_visible);
        // newest notification sits at the top of the stack
        for item in items[start_idx..].iter_mut().rev() {
            let m = measure_card(gfx, text, cfg, item);
            if !item.anim_y_init {
                item.anim_y = target_y;
                item.anim_y_init = true;
            } else {
                item.anim_y += (target_y - item.anim_y) * smooth_y;
            }
            render_single_card(gfx, text, cfg, item, &m, host, hud_width, item.anim_y);
            rects.push(NotificationOccupiedRect {
                x: hud_width - RIGHT_MARGIN - m.width,
                y: item.anim_y,
                w: m.width,
                h: m.height,
            });
            target_y += m.height + gap;
        }
    }
    for rect in rects {
        center.push_occupied_rect(rect);
    }

    text.set_font_preset(FontPreset::DefaultFont);
    text.set_text_color(DEFAULT_TEXT_COLOR);
    text.set_text_outline_color(DEFAULT_TEXT_OUTLINE_COLOR);
}

fn measure_card<T>(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    item: &NotificationItem<T>,
) -> CardMeasure {
    let title_size = cfg.notify_font_size.clamp(45, 100) as f32 / 10.0;
    let body_size = title_size * 0.86;
    let show_icons = cfg.notify_icons != 0 && !matches!(item.visual, NotificationVisual::None);
    let visual_w = if !show_icons {
        0.0
    } else {
        match &item.visual {
            NotificationVisual::None => 0.0,
            NotificationVisual::Icon(_) | NotificationVisual::Tee { .. } => title_size * 2.15,
            NotificationVisual::TeePair { .. } => title_size * 3.85,
        }
    };
    let has_accent = cfg.notify_accent != 0;
    let accent_right = cfg.notify_accent_side != 0;
    let has_progress = cfg.notify_progress != 0;
    let progress_top = cfg.notify_progress_pos == 0;
    let accent_pad = if has_accent { ACCENT_W + 1.5 } else { 0.0 };
    let left_pad = PAD_X + if !accent_right { accent_pad } else { 0.0 };
    let right_pad = PAD_X + if accent_right { accent_pad } else { 0.0 };
    let visual_gap = if visual_w > 0.0 { 4.0 } else { 0.0 };
    let base_w = cfg.notify_width.clamp(80, 180) as f32;
    let width = if matches!(item.visual, NotificationVisual::TeePair { .. }) && show_icons {
        base_w.max(visual_w + 86.0)
    } else {
        base_w
    };
    let text_max_w = (width - left_pad - right_pad - visual_w - visual_gap).max(24.0);
    let title_text = truncate_to_width(gfx, text, title_size, &item.title, text_max_w);
    let body_lines = if item.body.is_empty() {
        Vec::new()
    } else {
        wrap_text_lines(gfx, text, body_size, &item.body, text_max_w, MAX_BODY_LINES)
    };
    let title_h = title_size * 1.15;
    let body_h = if body_lines.is_empty() {
        0.0
    } else {
        1.2 + body_lines.len() as f32 * (body_size * 1.18)
    };
    let text_block_h = title_h + body_h;
    let min_icon_h = if visual_w > 0.0 { title_size * 1.9 } else { 0.0 };
    let progress_pad = if has_progress { PROGRESS_H + 1.5 } else { 0.0 };
    let height = PAD_Y * 2.0 + text_block_h.max(min_icon_h) + progress_pad;

    CardMeasure {
        width,
        height,
        title_text,
        body_lines,
        visual_w,
        title_size,
        body_size,
        has_accent,
        accent_right,
        has_progress,
        progress_top,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_single_card<T>(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    item: &NotificationItem<T>,
    m: &CardMeasure,
    host: &mut dyn NotificationRenderHost<T>,
    hud_width: f32,
    slot_y: f32,
) {
    let (enter, exit, pulse) = item.animation_factors(cfg.notify_anim);
    let alpha_mul = (enter * exit).clamp(0.0, 1.0);
    if alpha_mul <= 0.005 {
        return;
    }

    let (slide_x, slide_y) = compute_anim_offset(cfg.notify_anim, enter, exit, pulse);
    let card_x = hud_width - RIGHT_MARGIN - m.width + slide_x;
    let card_y = slot_y + slide_y;
    let rounding = (cfg.notify_rounding.clamp(0, 12) as f32).min(m.height * 0.45);

    let bg_alpha = (cfg.notify_bg_alpha.clamp(0, 100) as f32 / 100.0) * alpha_mul;
    let bg_color = unpack_hsla_color(cfg.notify_bg_color, bg_alpha);
    gfx.draw_rect(card_x, card_y, m.width, m.height, bg_color, Corners::ALL, rounding);

    if pulse > 0.01 && cfg.notify_anim == NOTIFY_ANIM_POP_SLIDE {
        let glow = ColorRgba::new(
            item.accent.r,
            item.accent.g,
            item.accent.b,
            0.16 * pulse * alpha_mul,
        );
        gfx.draw_rect(card_x, card_y, m.width, m.height, glow, Corners::ALL, rounding);
    }

    if m.has_accent {
        let accent_color = ColorRgba::new(
            item.accent.r,
            item.accent.g,
            item.accent.b,
            (0.92 + 0.08 * pulse) * alpha_mul,
        );
        let bar_h = (m.height - 5.0).max(4.0);
        let accent_x = if m.accent_right {
            card_x + m.width - 2.5 - ACCENT_W
        } else {
            card_x + 2.5
        };
        gfx.draw_rect(
            accent_x,
            card_y + 2.5,
            ACCENT_W,
            bar_h,
            accent_color,
            Corners::ALL,
            ACCENT_W * 0.5,
        );
    }

    if m.has_progress {
        let ratio = item.remaining_ratio();
        let track_left = card_x + if m.has_accent && !m.accent_right { 6.0 } else { 3.0 };
        let track_right = card_x + m.width - if m.has_accent && m.accent_right { 6.0 } else { 3.0 };
        let track_w = (track_right - track_left).max(4.0);
        let bar_y = if m.progress_top {
            card_y + 1.5
        } else {
            card_y + m.height - PROGRESS_H - 1.5
        };
        let prog_color = ColorRgba::new(item.accent.r, item.accent.g, item.accent.b, 0.78 * alpha_mul);
        gfx.draw_rect(
            track_left,
            bar_y,
            track_w * ratio,
            PROGRESS_H,
            prog_color,
            Corners::ALL,
            PROGRESS_H * 0.5,
        );
    }

    let left_pad = PAD_X + if m.has_accent && !m.accent_right { ACCENT_W + 1.5 } else { 0.0 };
    let top_prog_pad = if m.has_progress && m.progress_top { PROGRESS_H + 1.5 } else { 0.0 };
    let bot_prog_pad = if m.has_progress && !m.progress_top { PROGRESS_H + 1.5 } else { 0.0 };
    let content_top = card_y + PAD_Y + top_prog_pad;
    let content_h = (m.height - PAD_Y * 2.0 - top_prog_pad - bot_prog_pad).max(8.0);
    if m.visual_w > 0.0 {
        render_visual(
            gfx,
            text,
            item,
            host,
            card_x + left_pad,
            content_top,
            m.visual_w,
            content_h,
            m.title_size,
            alpha_mul,
        );
    }

    let text_x = card_x + left_pad + if m.visual_w > 0.0 { m.visual_w + 4.0 } else { 0.0 };
    let text_alpha = (cfg.notify_text_alpha.clamp(0, 100) as f32 / 100.0) * alpha_mul;
    let title_color = unpack_hsla_color(cfg.notify_text_color, text_alpha);
    let body_color = unpack_hsla_color(cfg.notify_text_color, text_alpha * 0.80);
    let outline = ColorRgba::new(0.0, 0.0, 0.0, 0.55 * text_alpha);

    text.set_font_preset(FontPreset::DefaultFont);
    text.set_text_outline_color(outline);
    text.set_text_color(title_color);
    text.text(gfx, text_x, content_top, m.title_size, &m.title_text, -1.0);

    let mut body_y = content_top + m.title_size * 1.15 + 1.2;
    text.set_text_color(body_color);
    for line in &m.body_lines {
        text.text(gfx, text_x, body_y, m.body_size, line, -1.0);
        body_y += m.body_size * 1.18;
    }
}

fn compute_anim_offset(anim_style: i32, enter: f32, exit: f32, pulse: f32) -> (f32, f32) {
    match anim_style {
        NOTIFY_ANIM_SLIDE_FADE => ((1.0 - enter) * 26.0 + (1.0 - exit) * 14.0, 0.0),
        NOTIFY_ANIM_POP_SLIDE => {
            let x = (1.0 - enter) * 22.0 + (1.0 - exit) * 12.0;
            let y = (1.0 - enter) * 3.0 - pulse * 1.2;
            (x, y)
        }
        NOTIFY_ANIM_FADE | NOTIFY_ANIM_OFF | _ => (0.0, 0.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_visual<T>(
    gfx: &mut Graphics,
    text: &mut TextRender,
    item: &NotificationItem<T>,
    host: &mut dyn NotificationRenderHost<T>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title_size: f32,
    alpha: f32,
) {
    let cy = y + h * 0.5;
    match &item.visual {
        NotificationVisual::None => {}
        NotificationVisual::Icon(icon) => {
            let pill_size = w.min(h).max(title_size * 1.7);
            let pill_x = x + (w - pill_size) * 0.5;
            let pill_y = cy - pill_size * 0.5;
            let pill_bg = ColorRgba::new(item.accent.r, item.accent.g, item.accent.b, 0.18 * alpha);
            gfx.draw_rect(
                pill_x,
                pill_y,
                pill_size,
                pill_size,
                pill_bg,
                Corners::ALL,
                pill_size * 0.28,
            );
            render_icon_glyph(
                gfx,
                text,
                host,
                *icon,
                pill_x + pill_size * 0.5,
                cy,
                pill_size * 0.58,
                ColorRgba::new(item.accent.r, item.accent.g, item.accent.b, alpha),
                alpha,
            );
        }
        NotificationVisual::Tee { tee, badge } => {
            let tee_size = (title_size * 1.9).clamp(8.0, 22.0);
            host.render_tee(
                gfx,
                &tee.payload,
                Vec2::new(x + w * 0.5, cy + tee_size * 0.06),
                tee_size,
                tee.emote,
                Vec2::new(tee.facing_x, 0.0),
                alpha,
            );
            if let Some(badge) = badge {
                let bsize = title_size * 0.85;
                render_icon_glyph(
                    gfx,
                    text,
                    host,
                    *badge,
                    x + w - bsize * 0.45,
                    y + h - bsize * 0.45,
                    bsize,
                    ColorRgba::new(item.accent.r, item.accent.g, item.accent.b, alpha),
                    alpha,
                );
            }
        }
        NotificationVisual::TeePair { left, right, icon } => {
            let tee_size = (title_size * 1.65).clamp(7.0, 19.0);
            host.render_tee(
                gfx,
                &left.payload,
                Vec2::new(x + tee_size * 0.5, cy + tee_size * 0.06),
                tee_size,
                left.emote,
                Vec2::new(left.facing_x, 0.0),
                alpha,
            );
            if let Some(icon) = icon {
                render_icon_glyph(
                    gfx,
                    text,
                    host,
                    *icon,
                    x + w * 0.5,
                    cy,
                    title_size * 0.95,
                    ColorRgba::new(1.0, 1.0, 1.0, alpha),
                    alpha,
                );
            }
            host.render_tee(
                gfx,
                &right.payload,
                Vec2::new(x + w - tee_size * 0.5, cy + tee_size * 0.06),
                tee_size,
                right.emote,
                Vec2::new(right.facing_x, 0.0),
                alpha,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_icon_glyph<T>(
    gfx: &mut Graphics,
    text: &mut TextRender,
    host: &mut dyn NotificationRenderHost<T>,
    icon: NotificationIcon,
    cx: f32,
    cy: f32,
    size: f32,
    color: ColorRgba,
    alpha: f32,
) {
    match icon {
        NotificationIcon::Font(glyph) => {
            text.set_font_preset(FontPreset::IconFont);
            text.set_text_color(color);
            text.set_text_outline_color(ColorRgba::new(0.0, 0.0, 0.0, 0.45 * alpha));
            let gw = text.text_width(gfx, size, glyph, None, -1.0, 0);
            text.text(gfx, cx - gw * 0.5, cy - size * 0.54, size, glyph, -1.0);
            text.set_font_preset(FontPreset::DefaultFont);
        }
        NotificationIcon::RaceFlag => {
            host.render_race_flag(gfx, cx - size * 0.5, cy - size * 0.5, size, alpha);
        }
        NotificationIcon::Weapon(weapon) => {
            host.render_weapon(gfx, weapon, cx, cy, size, alpha);
        }
    }
}

fn truncate_to_width(
    gfx: &mut Graphics,
    text: &mut TextRender,
    font_size: f32,
    input: &str,
    max_width: f32,
) -> String {
    text.set_font_preset(FontPreset::DefaultFont);
    if text.text_width(gfx, font_size, input, None, -1.0, 0) <= max_width {
        return input.to_owned();
    }
    let ellipsis = "...";
    let ellipsis_w = text.text_width(gfx, font_size, ellipsis, None, -1.0, 0);
    let mut out = String::new();
    for ch in input.chars() {
        out.push(ch);
        if text.text_width(gfx, font_size, &out, None, -1.0, 0) + ellipsis_w > max_width {
            out.pop();
            break;
        }
    }
    out.push_str(ellipsis);
    out
}

fn wrap_text_lines(
    gfx: &mut Graphics,
    text: &mut TextRender,
    font_size: f32,
    input: &str,
    max_width: f32,
    max_lines: usize,
) -> Vec<String> {
    text.set_font_preset(FontPreset::DefaultFont);
    if text.text_width(gfx, font_size, input, None, -1.0, 0) <= max_width {
        return vec![input.to_owned()];
    }

    let mut lines = Vec::with_capacity(max_lines);
    let mut current = String::new();
    for word in input.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if text.text_width(gfx, font_size, &candidate, None, -1.0, 0) <= max_width {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(current);
            current = String::new();
            if lines.len() + 1 == max_lines {
                let rest = collect_remaining(input, lines.join(" ").len());
                lines.push(truncate_to_width(gfx, text, font_size, &rest, max_width));
                return lines;
            }
        }
        if text.text_width(gfx, font_size, word, None, -1.0, 0) <= max_width {
            current = word.to_owned();
        } else {
            lines.push(truncate_to_width(gfx, text, font_size, word, max_width));
            if lines.len() == max_lines {
                return lines;
            }
        }
    }
    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    lines
}

fn collect_remaining(input: &str, approx_consumed: usize) -> String {
    let mut out = String::new();
    let mut seen = 0usize;
    for word in input.split_whitespace() {
        let step = word.len() + usize::from(seen > 0);
        if seen < approx_consumed {
            seen += step;
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}
