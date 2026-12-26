//! Segmented radial bind wheel geometry, animations, and shared rendering (`re_bindwheel*`).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, FreeformItem, Graphics, LineItem};
use renet_text::{DEFAULT_TEXT_COLOR, FontPreset, TEXTFLAG_ELLIPSIS_AT_END, TEXTFLAG_RENDER, TextCursor, TextRender};

use super::info_panel::unpack_hsla_color;
use crate::config::{BindWheelEntry, ExtentedConfig, MAX_BINDWHEEL_BINDS};

pub const BINDWHEEL_MODE_HOLD: i32 = 0;
pub const BINDWHEEL_MODE_TOGGLE: i32 = 1;

pub const BINDWHEEL_ANIM_STANDARD: i32 = 0;
pub const BINDWHEEL_ANIM_ONE_BY_ONE: i32 = 1;
pub const BINDWHEEL_ANIM_EXPAND: i32 = 2;
pub const BINDWHEEL_ANIM_ELASTIC: i32 = 3;

pub const BINDWHEEL_COLOR_PRESET_OFF: i32 = 0;
pub const BINDWHEEL_COLOR_PRESET_RAINBOW: i32 = 1;
pub const BINDWHEEL_COLOR_PRESET_PASTEL: i32 = 2;
pub const BINDWHEEL_COLOR_PRESET_OCEAN: i32 = 3;
pub const BINDWHEEL_COLOR_PRESET_SUNSET: i32 = 4;
pub const BINDWHEEL_COLOR_PRESET_NEON: i32 = 5;

pub const BINDWHEEL_COLOR_FX_OFF: i32 = 0;
pub const BINDWHEEL_COLOR_FX_SHIFTING_RAINBOW: i32 = 1;
pub const BINDWHEEL_COLOR_FX_WAVE: i32 = 2;
pub const BINDWHEEL_COLOR_FX_PULSE: i32 = 3;

pub(super) fn hsl_to_rgb(h_deg: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let h = h_deg.rem_euclid(360.0) / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 0.0001 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue_to_rgb = |t: f32| -> f32 {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (
        hue_to_rgb(h + 1.0 / 3.0),
        hue_to_rgb(h),
        hue_to_rgb(h - 1.0 / 3.0),
    )
}

/// Computes automatic sector RGB color for a palette preset and dynamic color effect.
pub fn resolve_sector_auto_color(
    index: usize,
    count: usize,
    preset: i32,
    fx: i32,
    time_s: f32,
    speed_pct: i32,
) -> Option<ColorRgba> {
    let n = count.max(1) as f32;
    let frac = index as f32 / n;
    let speed = speed_pct.clamp(10, 300) as f32 / 100.0;
    let hue_shift = if fx == BINDWHEEL_COLOR_FX_SHIFTING_RAINBOW {
        time_s * speed * 65.0
    } else {
        0.0
    };

    let base_hsl = match preset {
        BINDWHEEL_COLOR_PRESET_RAINBOW => Some((frac * 360.0 + hue_shift, 0.78, 0.54)),
        BINDWHEEL_COLOR_PRESET_PASTEL => Some((frac * 360.0 + hue_shift, 0.55, 0.72)),
        BINDWHEEL_COLOR_PRESET_OCEAN => {
            let wave = (frac * PI).sin();
            Some((175.0 + 75.0 * wave + hue_shift * 0.4, 0.74, 0.54))
        }
        BINDWHEEL_COLOR_PRESET_SUNSET => {
            let wave = (frac * PI).sin();
            Some((332.0 + 78.0 * wave + hue_shift * 0.4, 0.80, 0.58))
        }
        BINDWHEEL_COLOR_PRESET_NEON => Some((frac * 360.0 + hue_shift, 0.96, 0.56)),
        _ => (fx == BINDWHEEL_COLOR_FX_SHIFTING_RAINBOW)
            .then_some((frac * 360.0 + hue_shift, 0.78, 0.56)),
    }?;

    let mut l = base_hsl.2;
    if fx == BINDWHEEL_COLOR_FX_WAVE {
        let phase = time_s * speed * 2.8 - frac * TAU;
        l = (l + 0.14 * phase.cos()).clamp(0.25, 0.82);
    } else if fx == BINDWHEEL_COLOR_FX_PULSE {
        let pulse = 0.5 + 0.5 * (time_s * speed * 3.2).sin();
        l = (l + 0.1 * pulse).clamp(0.25, 0.82);
    }

    let (r, g, b) = hsl_to_rgb(base_hsl.0, base_hsl.1, l);
    Some(ColorRgba::new(r, g, b, 1.0))
}

/// Returns the center angle (radians, 0 = right, -PI/2 = 12 o'clock) of sector `index`.
pub fn sector_center_angle(index: usize, count: usize) -> f32 {
    if count == 0 {
        return -FRAC_PI_2;
    }
    (index as f32 / count as f32) * TAU - FRAC_PI_2
}

/// Returns `(start_angle, end_angle)` for sector `index` with visual gap applied.
pub fn sector_angle_bounds(index: usize, count: usize, gap_px: f32, outer_r: f32) -> (f32, f32) {
    let n = count.max(1);
    let span = TAU / n as f32;
    let center = sector_center_angle(index, n);
    let gap_angle = if n > 1 {
        (gap_px.max(0.0) / outer_r.max(40.0)).min(span * 0.28)
    } else {
        0.0
    };
    (
        center - span * 0.5 + gap_angle * 0.5,
        center + span * 0.5 - gap_angle * 0.5,
    )
}

/// Maps a relative offset `(dx, dy)` from the wheel center to the hovered sector index.
pub fn hovered_sector_index(
    dx: f32,
    dy: f32,
    inner_r: f32,
    max_r: Option<f32>,
    count: usize,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let dist = (dx * dx + dy * dy).sqrt();
    if dist <= inner_r || max_r.is_some_and(|m| dist > m) {
        return None;
    }
    let rel = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU);
    let idx = ((rel / TAU) * count as f32).round() as usize % count;
    Some(idx)
}

fn quad_ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

fn back_ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn elastic_ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let c4 = TAU / 3.0;
    2.0f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
}

fn wrap_angle_delta(mut delta: f32) -> f32 {
    while delta > PI {
        delta -= TAU;
    }
    while delta < -PI {
        delta += TAU;
    }
    delta
}

fn angle_in_directed_arc(angle: f32, start: f32, delta: f32) -> bool {
    if delta >= 0.0 {
        (angle - start).rem_euclid(TAU) <= delta + 1e-4
    } else {
        (start - angle).rem_euclid(TAU) <= (-delta) + 1e-4
    }
}

fn cursor_guided_angle_delta(cur: f32, target: f32, cursor_angle: Option<f32>) -> f32 {
    let short = wrap_angle_delta(target - cur);
    let Some(ca) = cursor_angle else {
        return short;
    };
    let alt = if short >= 0.0 {
        short - TAU
    } else {
        short + TAU
    };
    if short.abs() >= PI * 0.65 && angle_in_directed_arc(ca, cur, alt) {
        alt
    } else {
        short
    }
}

/// Output animation parameters for a single bind wheel frame.
#[derive(Clone, Debug)]
pub struct BindWheelFrame {
    pub alpha: f32,
    pub radius_scale: f32,
    pub sector_phases: [f32; MAX_BINDWHEEL_BINDS],
    pub item_scales: [f32; MAX_BINDWHEEL_BINDS],
    pub highlight_angle: Option<f32>,
    pub highlight_alpha: f32,
}

/// Persistent open/close, hover-scale, and gliding highlight animator for the bind wheel.
#[derive(Clone, Debug)]
pub struct BindWheelAnimator {
    open_time: f32,
    item_times: [f32; MAX_BINDWHEEL_BINDS],
    highlight_angle: Option<f32>,
    highlight_alpha: f32,
}

impl Default for BindWheelAnimator {
    fn default() -> Self {
        Self {
            open_time: 0.0,
            item_times: [0.0; MAX_BINDWHEEL_BINDS],
            highlight_angle: None,
            highlight_alpha: 0.0,
        }
    }
}

impl BindWheelAnimator {
    pub fn reset(&mut self) {
        self.open_time = 0.0;
        self.item_times.fill(0.0);
        self.highlight_angle = None;
        self.highlight_alpha = 0.0;
    }

    /// Advances animation timers; returns `None` once closed and fully invisible.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        active: bool,
        dt: f32,
        cfg: &ExtentedConfig,
        count: usize,
        hovered: Option<usize>,
        cursor_delta: Option<(f32, f32)>,
    ) -> Option<BindWheelFrame> {
        let dt = dt.clamp(0.0, 0.1);
        let anim_time = cfg.bindwheel_anim_ms.clamp(0, 1000) as f32 / 1000.0;
        let hover_scale = cfg.bindwheel_hover_scale != 0;
        let hover_time = if hover_scale {
            cfg.bindwheel_hover_anim_ms.clamp(0, 1000) as f32 / 1000.0
        } else {
            0.0
        };

        if hover_scale && hover_time > 0.0 {
            for t in &mut self.item_times {
                *t = (*t - dt).max(0.0);
            }
        } else {
            self.item_times.fill(0.0);
        }

        if !active {
            if anim_time <= 0.0 {
                self.reset();
                return None;
            }
            self.open_time = (self.open_time - dt * 3.0).max(0.0);
            if self.open_time <= 0.0 {
                self.reset();
                return None;
            }
        } else if anim_time > 0.0 {
            self.open_time = (self.open_time + dt).min(anim_time);
        }

        if hover_scale
            && hover_time > 0.0
            && let Some(idx) = hovered
            && idx < MAX_BINDWHEEL_BINDS
        {
            self.item_times[idx] = (self.item_times[idx] + dt * 2.0).min(hover_time);
        }

        let raw_p = if anim_time <= 0.0 {
            1.0
        } else {
            (self.open_time / anim_time).clamp(0.0, 1.0)
        };
        let eased = quad_ease_in_out(raw_p);
        let (alpha, radius_scale) = match cfg.bindwheel_anim_mode.clamp(0, 3) {
            BINDWHEEL_ANIM_EXPAND => (eased, 0.35 + 0.65 * back_ease_out(raw_p)),
            BINDWHEEL_ANIM_ELASTIC => (eased, 0.4 + 0.6 * elastic_ease_out(raw_p)),
            _ => (eased, eased),
        };

        let mut sector_phases = [eased; MAX_BINDWHEEL_BINDS];
        if anim_time > 0.0 && cfg.bindwheel_anim_mode == BINDWHEEL_ANIM_ONE_BY_ONE {
            let n = count.clamp(1, MAX_BINDWHEEL_BINDS);
            let span = 0.35;
            for (i, phase) in sector_phases.iter_mut().take(n).enumerate() {
                let start = (i as f32 / n as f32) * (1.0 - span);
                let local = ((raw_p - start) / span).clamp(0.0, 1.0);
                *phase = quad_ease_in_out(local);
            }
        }

        let mut item_scales = [0.0f32; MAX_BINDWHEEL_BINDS];
        if hover_scale && hover_time > 0.0 {
            for (i, dst) in item_scales.iter_mut().enumerate() {
                *dst = quad_ease_in_out(self.item_times[i] / hover_time);
            }
        } else if hover_scale
            && let Some(idx) = hovered
            && idx < MAX_BINDWHEEL_BINDS
        {
            item_scales[idx] = 1.0;
        }

        let cursor_angle =
            cursor_delta.and_then(|(dx, dy)| (dx * dx + dy * dy > 16.0).then(|| dy.atan2(dx)));

        if cfg.bindwheel_smooth_highlight != 0 && count > 0 {
            let target_alpha = f32::from(hovered.is_some());
            let k = 1.0 - (-22.0 * dt).exp();
            self.highlight_alpha += (target_alpha - self.highlight_alpha) * k;
            if let Some(idx) = hovered {
                let target_angle = sector_center_angle(idx, count);
                match self.highlight_angle {
                    Some(cur) => {
                        let ak = 1.0 - (-24.0 * dt).exp();
                        let delta = cursor_guided_angle_delta(cur, target_angle, cursor_angle);
                        self.highlight_angle = Some(cur + delta * ak);
                    }
                    None => self.highlight_angle = Some(target_angle),
                }
            } else if let Some(ca) = cursor_angle {
                if self.highlight_alpha <= 0.01 {
                    self.highlight_angle = Some(ca);
                } else if let Some(cur) = self.highlight_angle {
                    let ak = 1.0 - (-18.0 * dt).exp();
                    self.highlight_angle = Some(cur + wrap_angle_delta(ca - cur) * ak);
                }
            } else if self.highlight_alpha <= 0.01 {
                self.highlight_angle = None;
            }
        } else {
            self.highlight_angle = hovered.map(|idx| sector_center_angle(idx, count));
            self.highlight_alpha = f32::from(hovered.is_some());
        }

        Some(BindWheelFrame {
            alpha,
            radius_scale,
            sector_phases,
            item_scales,
            highlight_angle: self.highlight_angle,
            highlight_alpha: self.highlight_alpha,
        })
    }
}

fn draw_ring_sector(
    gfx: &mut Graphics,
    center: Vec2,
    inner_r: f32,
    outer_r: f32,
    a0: f32,
    a1: f32,
    color: ColorRgba,
) {
    if outer_r <= inner_r || color.a <= 0.003 || a1 <= a0 {
        return;
    }
    let steps = (((a1 - a0) / TAU) * 64.0).ceil().clamp(3.0, 48.0) as usize;
    gfx.set_color(color);
    for s in 0..steps {
        let t0 = a0 + (a1 - a0) * (s as f32 / steps as f32);
        let t1 = a0 + (a1 - a0) * ((s + 1) as f32 / steps as f32);
        let (s0, c0) = t0.sin_cos();
        let (s1, c1) = t1.sin_cos();
        let i0 = Vec2::new(center.x + c0 * inner_r, center.y + s0 * inner_r);
        let i1 = Vec2::new(center.x + c1 * inner_r, center.y + s1 * inner_r);
        let o0 = Vec2::new(center.x + c0 * outer_r, center.y + s0 * outer_r);
        let o1 = Vec2::new(center.x + c1 * outer_r, center.y + s1 * outer_r);
        gfx.quads_draw_freeform(&[FreeformItem::new(
            o0.x, o0.y, o1.x, o1.y, i0.x, i0.y, i1.x, i1.y,
        )]);
    }
}

fn draw_circle_outline(gfx: &mut Graphics, center: Vec2, radius: f32, color: ColorRgba) {
    if radius <= 1.0 || color.a <= 0.003 {
        return;
    }
    const SEGMENTS: usize = 64;
    gfx.set_color(color);
    for i in 0..SEGMENTS {
        let a0 = (i as f32 / SEGMENTS as f32) * TAU;
        let a1 = ((i + 1) as f32 / SEGMENTS as f32) * TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        gfx.lines_draw(&[LineItem::new(
            center.x + c0 * radius,
            center.y + s0 * radius,
            center.x + c1 * radius,
            center.y + s1 * radius,
        )]);
    }
}

fn draw_centered_text(
    gfx: &mut Graphics,
    text: &mut TextRender,
    center: Vec2,
    font_size: f32,
    max_width: f32,
    content: &str,
    color: ColorRgba,
) {
    if content.is_empty() || color.a <= 0.01 {
        return;
    }
    let mut cursor = TextCursor {
        font_size,
        line_width: max_width,
        flags: TEXTFLAG_ELLIPSIS_AT_END,
        ..TextCursor::default()
    };
    text.text_ex(gfx, &mut cursor, content, None);
    let bb = cursor.bounding_box();
    let x = center.x - bb.w * 0.5;
    let y = center.y - font_size * 0.62;
    cursor = TextCursor {
        font_size,
        line_width: max_width,
        flags: TEXTFLAG_RENDER | TEXTFLAG_ELLIPSIS_AT_END,
        ..TextCursor::default()
    };
    cursor.set_position(renet_graphics::Vec2::new(x, y));
    text.set_text_color(color);
    text.text_ex(gfx, &mut cursor, content, None);
}

/// Shared segmented bind wheel renderer used for both in-game overlay and settings preview.
#[allow(clippy::too_many_arguments)]
pub fn render_bind_wheel_visual(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    binds: &[BindWheelEntry],
    center: Vec2,
    inner_r: f32,
    outer_r: f32,
    hovered: Option<usize>,
    selected: Option<usize>,
    frame: &BindWheelFrame,
    time_s: f32,
    base_font_size: f32,
    empty_label: &str,
    cancel_label: &str,
    unnamed_label: &str,
) {
    let alpha = frame.alpha;
    if alpha <= 0.005 {
        return;
    }
    let count = binds.len().min(MAX_BINDWHEEL_BINDS);
    let r_scale = frame.radius_scale.max(0.05);
    let sec_inner = inner_r * r_scale;
    let sec_outer = outer_r * r_scale;

    let bg_alpha = (cfg.bindwheel_bg_alpha.clamp(0, 100) as f32 / 100.0) * alpha;
    let bg_color = unpack_hsla_color(cfg.bindwheel_bg_color, bg_alpha);
    let accent_alpha = (cfg.bindwheel_accent_alpha.clamp(0, 100) as f32 / 100.0) * alpha;
    let accent_default = unpack_hsla_color(cfg.bindwheel_accent_color, accent_alpha);
    let border_alpha = (cfg.bindwheel_border_alpha.clamp(0, 100) as f32 / 100.0) * alpha;
    let mut border_color = unpack_hsla_color(cfg.bindwheel_border_color, border_alpha);
    let gap_px = cfg.bindwheel_sector_gap.clamp(0, 12) as f32;
    let fx = cfg.bindwheel_color_fx;
    let fx_speed = cfg.bindwheel_color_fx_speed;
    let fx_speed_f = fx_speed.clamp(10, 300) as f32 / 100.0;
    let pulse_factor = if fx == BINDWHEEL_COLOR_FX_PULSE {
        0.5 + 0.5 * (time_s * fx_speed_f * 3.2).sin()
    } else {
        0.0
    };
    if fx == BINDWHEEL_COLOR_FX_PULSE {
        border_color.a = (border_color.a * (0.75 + 0.45 * pulse_factor)).min(1.0);
    }

    let sector_accent = |idx: usize| -> ColorRgba {
        if let Some(custom) = binds[idx].color {
            return unpack_hsla_color(custom, accent_alpha);
        }
        if let Some(auto) = resolve_sector_auto_color(
            idx,
            count,
            cfg.bindwheel_color_preset,
            fx,
            time_s,
            fx_speed,
        ) {
            return ColorRgba::new(auto.r, auto.g, auto.b, accent_alpha);
        }
        accent_default
    };

    gfx.texture_clear();
    gfx.blend_normal();
    gfx.quads_begin();

    if count == 0 {
        draw_ring_sector(gfx, center, sec_inner, sec_outer, 0.0, TAU, bg_color);
    } else {
        for (i, entry) in binds.iter().take(count).enumerate() {
            let phase = frame.sector_phases[i].max(0.0);
            if phase <= 0.01 {
                continue;
            }
            let (a0, a1) = sector_angle_bounds(i, count, gap_px, outer_r);
            let hover = frame.item_scales[i];
            let local_inner = sec_inner * (0.4 + 0.6 * phase);
            let local_outer = local_inner + (sec_outer - local_inner) * (0.4 + 0.6 * phase);

            let mut fill = bg_color;
            let auto_col = resolve_sector_auto_color(
                i,
                count,
                cfg.bindwheel_color_preset,
                fx,
                time_s,
                fx_speed,
            );
            let tint_src = entry
                .color
                .map(|c| unpack_hsla_color(c, 1.0))
                .or(auto_col);
            if let Some(tint) = tint_src {
                let wave_boost = if fx == BINDWHEEL_COLOR_FX_WAVE {
                    let w = 0.5 + 0.5 * (time_s * fx_speed_f * 2.8 - (i as f32 / count as f32) * TAU).cos();
                    0.3 + 0.35 * w
                } else {
                    0.42
                };
                fill = ColorRgba::new(
                    fill.r * (1.0 - wave_boost) + tint.r * wave_boost,
                    fill.g * (1.0 - wave_boost) + tint.g * wave_boost,
                    fill.b * (1.0 - wave_boost) + tint.b * wave_boost,
                    fill.a.max(bg_alpha * 0.78),
                );
            } else if fx == BINDWHEEL_COLOR_FX_WAVE {
                let w = 0.5 + 0.5 * (time_s * fx_speed_f * 2.8 - (i as f32 / count as f32) * TAU).cos();
                fill.a = (fill.a * (0.75 + 0.45 * w)).min(1.0);
            }
            fill.a *= phase;
            draw_ring_sector(gfx, center, local_inner, local_outer, a0, a1, fill);

            let is_selected = selected == Some(i);
            let is_hovered = hovered == Some(i);
            if is_selected || (is_hovered && cfg.bindwheel_smooth_highlight == 0) {
                let mut wedge = sector_accent(i);
                let pulse_mul = if fx == BINDWHEEL_COLOR_FX_PULSE {
                    0.78 + 0.35 * pulse_factor
                } else {
                    1.0
                };
                wedge.a = (wedge.a * if is_hovered { 0.85 + 0.15 * hover } else { 0.65 } * phase * pulse_mul).min(1.0);
                draw_ring_sector(gfx, center, local_inner, local_outer, a0, a1, wedge);

                let mut rim = sector_accent(i);
                rim.a = (0.88 * alpha * phase * pulse_mul).min(1.0);
                draw_ring_sector(
                    gfx,
                    center,
                    (local_outer - 3.5).max(local_inner),
                    local_outer,
                    a0,
                    a1,
                    rim,
                );
                draw_ring_sector(
                    gfx,
                    center,
                    local_inner,
                    (local_inner + 2.2).min(local_outer),
                    a0,
                    a1,
                    rim,
                );
            }
        }

        if cfg.bindwheel_smooth_highlight != 0
            && let Some(ha) = frame.highlight_angle
            && frame.highlight_alpha > 0.01
        {
            let span = TAU / count as f32;
            let gap_angle = if count > 1 {
                (gap_px / outer_r.max(40.0)).min(span * 0.28)
            } else {
                0.0
            };
            let a0 = ha - span * 0.5 + gap_angle * 0.5;
            let a1 = ha + span * 0.5 - gap_angle * 0.5;
            let active_idx = hovered.unwrap_or(0).min(count - 1);
            let pulse_mul = if fx == BINDWHEEL_COLOR_FX_PULSE {
                0.78 + 0.35 * pulse_factor
            } else {
                1.0
            };
            let mut hi = sector_accent(active_idx);
            hi.a = (hi.a * frame.highlight_alpha * pulse_mul).min(1.0);
            draw_ring_sector(gfx, center, sec_inner, sec_outer, a0, a1, hi);

            let mut rim = sector_accent(active_idx);
            rim.a = (0.9 * frame.highlight_alpha * alpha * pulse_mul).min(1.0);
            draw_ring_sector(
                gfx,
                center,
                (sec_outer - 3.5).max(sec_inner),
                sec_outer,
                a0,
                a1,
                rim,
            );
            draw_ring_sector(
                gfx,
                center,
                sec_inner,
                (sec_inner + 2.2).min(sec_outer),
                a0,
                a1,
                rim,
            );
        }
    }

    // Center deadzone disc
    let center_r = (sec_inner - 2.0).max(16.0);
    let center_bg = ColorRgba::new(0.05, 0.06, 0.08, (bg_alpha * 1.15).min(0.88));
    gfx.set_color(center_bg);
    gfx.draw_circle(center.x, center.y, center_r, 48);
    gfx.quads_end();

    // Borders and sector divider lines
    if border_alpha > 0.01 {
        gfx.lines_begin();
        draw_circle_outline(gfx, center, sec_outer, border_color);
        draw_circle_outline(gfx, center, center_r, border_color);
        if cfg.bindwheel_dividers != 0 && count > 1 {
            let span = TAU / count as f32;
            gfx.set_color(border_color);
            for i in 0..count {
                let boundary = sector_center_angle(i, count) - span * 0.5;
                let (s, c) = boundary.sin_cos();
                gfx.lines_draw(&[LineItem::new(
                    center.x + c * sec_inner,
                    center.y + s * sec_inner,
                    center.x + c * sec_outer,
                    center.y + s * sec_outer,
                )]);
            }
        }
        gfx.lines_end();
    }

    text.set_font_preset(FontPreset::DefaultFont);
    if count == 0 {
        draw_centered_text(
            gfx,
            text,
            center,
            base_font_size,
            center_r * 2.2,
            empty_label,
            ColorRgba::new(0.75, 0.75, 0.78, alpha),
        );
        text.set_text_color(DEFAULT_TEXT_COLOR);
        return;
    }

    let label_mid_r = (inner_r + outer_r) * 0.5;
    let sector_chord = if count > 1 {
        (2.0 * label_mid_r * (PI / count as f32).sin()).max(54.0).min(130.0)
    } else {
        140.0
    };
    for (i, entry) in binds.iter().take(count).enumerate() {
        let phase = frame.sector_phases[i].max(0.0);
        if phase <= 0.05 {
            continue;
        }
        let hover = frame.item_scales[i];
        let angle = sector_center_angle(i, count);
        let (s, c) = angle.sin_cos();
        let r = (label_mid_r + hover * 3.0).min(outer_r - 12.0) * r_scale;
        let pos = Vec2::new(center.x + c * r, center.y + s * r);
        let is_active = hovered == Some(i) || selected == Some(i);
        let fs = (base_font_size * (1.0 + hover * 0.28)) * (0.65 + 0.35 * phase);
        let label = if entry.name.trim().is_empty() {
            unnamed_label
        } else {
            entry.name.as_str()
        };
        let col = if entry.name.trim().is_empty() {
            ColorRgba::new(0.7, 0.7, 0.7, alpha * phase)
        } else if is_active {
            ColorRgba::new(1.0, 1.0, 1.0, alpha * phase)
        } else {
            ColorRgba::new(0.92, 0.94, 0.97, alpha * phase * 0.92)
        };
        draw_centered_text(gfx, text, pos, fs, sector_chord, label, col);
    }

    // Center info readout (hovered bind takes precedence over selected preview bind)
    let active_idx = hovered.or(selected).filter(|&i| i < count);
    if let Some(idx) = active_idx {
        let entry = &binds[idx];
        let title = if entry.name.trim().is_empty() {
            unnamed_label
        } else {
            entry.name.as_str()
        };
        let show_cmd = cfg.bindwheel_show_command != 0
            && !entry.hide_command
            && !entry.command.trim().is_empty();
        let title_pos = if show_cmd {
            Vec2::new(center.x, center.y - base_font_size * 0.55)
        } else {
            center
        };
        draw_centered_text(
            gfx,
            text,
            title_pos,
            base_font_size * 0.95,
            center_r * 1.75,
            title,
            ColorRgba::new(1.0, 1.0, 1.0, alpha),
        );
        if show_cmd {
            draw_centered_text(
                gfx,
                text,
                Vec2::new(center.x, center.y + base_font_size * 0.55),
                (base_font_size * 0.72).max(7.5),
                center_r * 1.75,
                entry.command.trim(),
                ColorRgba::new(0.68, 0.86, 0.98, alpha * 0.9),
            );
        }
    } else {
        draw_centered_text(
            gfx,
            text,
            center,
            (base_font_size * 0.88).max(8.0),
            center_r * 1.7,
            cancel_label,
            ColorRgba::new(0.68, 0.7, 0.74, alpha * 0.85),
        );
    }

    text.set_text_color(DEFAULT_TEXT_COLOR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovered_sector_matches_sector_centers_and_deadzone() {
        assert_eq!(hovered_sector_index(0.0, 0.0, 60.0, Some(200.0), 4), None);
        assert_eq!(hovered_sector_index(0.0, -50.0, 60.0, Some(200.0), 4), None);
        assert_eq!(
            hovered_sector_index(0.0, -250.0, 60.0, Some(200.0), 4),
            None
        );
        // 4 sectors: 0 = top, 1 = right, 2 = bottom, 3 = left
        assert_eq!(
            hovered_sector_index(0.0, -120.0, 60.0, Some(200.0), 4),
            Some(0)
        );
        assert_eq!(
            hovered_sector_index(120.0, 0.0, 60.0, Some(200.0), 4),
            Some(1)
        );
        assert_eq!(
            hovered_sector_index(0.0, 120.0, 60.0, Some(200.0), 4),
            Some(2)
        );
        assert_eq!(
            hovered_sector_index(-120.0, 0.0, 60.0, Some(200.0), 4),
            Some(3)
        );
        assert_eq!(
            hovered_sector_index(120.0, 0.0, 60.0, Some(200.0), 1),
            Some(0)
        );
    }

    #[test]
    fn animator_supports_modes_hover_and_close() {
        let mut cfg = ExtentedConfig::default();
        cfg.bindwheel_anim_mode = BINDWHEEL_ANIM_ONE_BY_ONE;
        cfg.bindwheel_anim_ms = 100;
        let mut anim = BindWheelAnimator::default();
        assert!(anim.step(false, 0.016, &cfg, 4, None, None).is_none());

        let f = anim.step(true, 0.03, &cfg, 4, Some(0), None).unwrap();
        assert!(f.sector_phases[0] > f.sector_phases[3]);
        assert!(f.item_scales[0] > 0.0);
        assert!(f.highlight_alpha > 0.0);

        cfg.bindwheel_anim_mode = BINDWHEEL_ANIM_ELASTIC;
        let f_el = anim.step(true, 0.05, &cfg, 4, Some(1), None).unwrap();
        assert!(f_el.radius_scale > 0.0);

        assert!(anim.step(false, 0.04, &cfg, 4, None, None).is_none());
    }

    #[test]
    fn highlight_rotates_via_cursor_side_on_opposite_sectors() {
        let mut cfg = ExtentedConfig::default();
        cfg.bindwheel_anim_ms = 0;
        let mut anim = BindWheelAnimator::default();
        // Start at top (0 of 2 -> -PI/2)
        anim.step(true, 0.016, &cfg, 2, Some(0), Some((0.0, -100.0)));
        // Move to bottom (1 of 2 -> +PI/2) with cursor on the left (dx < 0)
        let left_move = anim
            .step(true, 0.02, &cfg, 2, Some(1), Some((-100.0, 20.0)))
            .unwrap();
        assert!(
            left_move.highlight_angle.unwrap() < -FRAC_PI_2,
            "expected counter-clockwise rotation through left side, got {:?}",
            left_move.highlight_angle
        );

        let mut anim_r = BindWheelAnimator::default();
        anim_r.step(true, 0.016, &cfg, 2, Some(0), Some((0.0, -100.0)));
        // Move to bottom with cursor on the right (dx > 0)
        let right_move = anim_r
            .step(true, 0.02, &cfg, 2, Some(1), Some((100.0, 20.0)))
            .unwrap();
        assert!(
            right_move.highlight_angle.unwrap() > -FRAC_PI_2,
            "expected clockwise rotation through right side, got {:?}",
            right_move.highlight_angle
        );
    }

    #[test]
    fn auto_color_presets_and_effects_produce_valid_rgb() {
        assert!(resolve_sector_auto_color(0, 4, BINDWHEEL_COLOR_PRESET_OFF, BINDWHEEL_COLOR_FX_OFF, 0.0, 100).is_none());
        let r0 = resolve_sector_auto_color(0, 4, BINDWHEEL_COLOR_PRESET_RAINBOW, BINDWHEEL_COLOR_FX_OFF, 0.0, 100).unwrap();
        let r1 = resolve_sector_auto_color(1, 4, BINDWHEEL_COLOR_PRESET_RAINBOW, BINDWHEEL_COLOR_FX_OFF, 0.0, 100).unwrap();
        assert_ne!((r0.r, r0.g, r0.b), (r1.r, r1.g, r1.b));

        let fx = resolve_sector_auto_color(0, 4, BINDWHEEL_COLOR_PRESET_OFF, BINDWHEEL_COLOR_FX_SHIFTING_RAINBOW, 1.0, 100).unwrap();
        assert!(fx.r >= 0.0 && fx.r <= 1.0);
        assert!(fx.g >= 0.0 && fx.g <= 1.0);
        assert!(fx.b >= 0.0 && fx.b <= 1.0);
    }
}
