//! Hook countdown radial wheel (`re_hook_wheel*`) with optional smooth trailing
//! position, multi-stage warning colors, endless styles, and glow/ripple effects.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, FreeformItem, Graphics};
use renet_protocol::system::MAX_CLIENTS;

use super::bind_wheel::hsl_to_rgb;
use super::info_panel::unpack_hsla_color;
use crate::config::ExtentedConfig;

pub const HOOK_WHEEL_ENDLESS_INFINITY: i32 = 0;
pub const HOOK_WHEEL_ENDLESS_RING: i32 = 1;

const BASE_INNER_RADIUS: f32 = 8.5;
const BASE_OUTER_RADIUS: f32 = 12.5;
const INFINITY_HALF_W: f32 = 10.5;
const INFINITY_HALF_H: f32 = 5.0;
const RING_SEGMENTS: usize = 64;
const INFINITY_POINTS: usize = 72;

#[derive(Clone, Copy, Debug)]
pub struct HookWheelInput {
    pub active: bool,
    pub hook_attached: bool,
    pub hooked_player: i32,
    pub endless_hook: bool,
    pub hook_tick: f32,
    pub hook_duration_s: f32,
    pub tick_speed: f32,
    pub source_pos: Vec2,
    pub target_pos: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WheelPhase {
    Hidden,
    Entering,
    Active,
    Exiting,
}

#[derive(Clone, Debug)]
struct HookWheelSlot {
    phase: WheelPhase,
    hooked_player: i32,
    pos: Vec2,
    pos_init: bool,
    progress: f32,
    alpha: f32,
    scale: f32,
    from_alpha: f32,
    from_scale: f32,
    transition_t: f32,
    reentering: bool,
    endless: bool,
    color: ColorRgba,
    flow_phase: f32,
    breath_phase: f32,
    ripple_t: f32,
    ripple_color: ColorRgba,
}

impl Default for HookWheelSlot {
    fn default() -> Self {
        Self {
            phase: WheelPhase::Hidden,
            hooked_player: -1,
            pos: Vec2::default(),
            pos_init: false,
            progress: 0.0,
            alpha: 0.0,
            scale: 0.72,
            from_alpha: 0.0,
            from_scale: 0.72,
            transition_t: 0.0,
            reentering: false,
            endless: false,
            color: ColorRgba::new(0.2, 0.65, 1.0, 1.0),
            flow_phase: 0.0,
            breath_phase: 0.0,
            ripple_t: 1.0,
            ripple_color: ColorRgba::new(0.2, 0.65, 1.0, 1.0),
        }
    }
}

/// Interpolates `HookTick` cleanly without blending across distinct hook grabs.
pub fn interpolate_hook_tick(prev_tick: i32, cur_tick: i32, intra: f32, same_grab: bool) -> f32 {
    if !same_grab || cur_tick < prev_tick {
        return cur_tick as f32;
    }
    let t = intra.clamp(0.0, 1.0);
    prev_tick as f32 + (cur_tick - prev_tick) as f32 * t
}

/// Computes remaining hook duration ratio `0.0..=1.0` matching DDNet physics.
pub fn hook_countdown_progress(
    hook_tick: f32,
    hook_duration_s: f32,
    tick_speed: f32,
    endless: bool,
) -> f32 {
    if endless {
        return 1.0;
    }
    let speed = tick_speed.max(1.0);
    let max_hook_ticks = speed + speed / 5.0;
    let start_tick = (speed * (1.25 - hook_duration_s)).floor();
    let duration_ticks = (max_hook_ticks - start_tick).max(1.0);
    ((max_hook_ticks - hook_tick) / duration_ticks).clamp(0.0, 1.0)
}

/// Computes smoothly blended color across normal (>45%), warning (20-45%), and urgent (<20%).
pub fn hook_countdown_color(cfg: &ExtentedConfig, progress: f32) -> ColorRgba {
    let normal = unpack_hsla_color(cfg.hook_wheel_color, 1.0);
    let warning = unpack_hsla_color(cfg.hook_wheel_warning_color, 1.0);
    let urgent = unpack_hsla_color(cfg.hook_wheel_urgent_color, 1.0);
    let lerp_c = |a: ColorRgba, b: ColorRgba, t: f32| {
        let t = t.clamp(0.0, 1.0);
        ColorRgba::new(
            a.r + (b.r - a.r) * t,
            a.g + (b.g - a.g) * t,
            a.b + (b.b - a.b) * t,
            1.0,
        )
    };
    if progress >= 0.45 {
        normal
    } else if progress >= 0.20 {
        lerp_c(normal, warning, (0.45 - progress) / 0.25)
    } else {
        lerp_c(warning, urgent, (0.20 - progress) / 0.20)
    }
}

/// Persistent tracker updating and rendering per-player hook countdown wheels.
#[derive(Clone, Debug)]
pub struct HookWheelTracker {
    slots: Vec<HookWheelSlot>,
}

impl Default for HookWheelTracker {
    fn default() -> Self {
        Self {
            slots: vec![HookWheelSlot::default(); MAX_CLIENTS as usize],
        }
    }
}

impl HookWheelTracker {
    pub fn reset(&mut self) {
        for s in &mut self.slots {
            *s = HookWheelSlot::default();
        }
    }

    pub fn clear_slot(&mut self, client_id: usize) {
        if let Some(s) = self.slots.get_mut(client_id) {
            *s = HookWheelSlot::default();
        }
    }

    /// Advances hook wheel animation/physics state for `client_id` and draws it if visible.
    pub fn update_and_render(
        &mut self,
        gfx: &mut Graphics,
        cfg: &ExtentedConfig,
        client_id: usize,
        dt: f32,
        pixel_size: f32,
        alpha_mul: f32,
        input: HookWheelInput,
    ) {
        let Some(slot) = self.slots.get_mut(client_id) else {
            return;
        };
        let dt = if dt.is_finite() && dt > 0.0 {
            dt.min(0.05)
        } else {
            0.0
        };

        if !input.active {
            *slot = HookWheelSlot::default();
            return;
        }

        let tracking = matches!(slot.phase, WheelPhase::Entering | WheelPhase::Active);
        if input.hook_attached && input.hooked_player >= 0 {
            let target_pos = Vec2::new(
                (input.source_pos.x + input.target_pos.x) * 0.5,
                (input.source_pos.y + input.target_pos.y) * 0.5,
            );
            if !tracking || slot.hooked_player != input.hooked_player {
                slot.reentering = slot.alpha > 0.01;
                slot.from_alpha = if slot.reentering { slot.alpha } else { 0.35 };
                slot.from_scale = slot.scale;
                slot.transition_t = 0.0;
                slot.phase = WheelPhase::Entering;
                if !slot.reentering || cfg.hook_wheel_smooth == 0 {
                    slot.pos = target_pos;
                    slot.pos_init = true;
                }
                if cfg.hook_wheel_effects != 0 {
                    slot.ripple_t = 0.0;
                    slot.ripple_color = unpack_hsla_color(cfg.hook_wheel_color, 1.0);
                }
            }
            slot.hooked_player = input.hooked_player;
            if cfg.hook_wheel_smooth != 0 && slot.pos_init {
                let smoothness = cfg.hook_wheel_smoothness.clamp(10, 95) as f32;
                let speed = (105.0 - smoothness) * 0.42;
                let k = 1.0 - (-speed * dt).exp();
                slot.pos = Vec2::new(
                    slot.pos.x + (target_pos.x - slot.pos.x) * k,
                    slot.pos.y + (target_pos.y - slot.pos.y) * k,
                );
            } else {
                slot.pos = target_pos;
                slot.pos_init = true;
            }
            slot.progress = hook_countdown_progress(
                input.hook_tick,
                input.hook_duration_s,
                input.tick_speed,
                input.endless_hook,
            );
            slot.color = hook_countdown_color(cfg, slot.progress);
            slot.endless = input.endless_hook;
        } else if tracking {
            slot.from_alpha = slot.alpha;
            slot.from_scale = slot.scale;
            slot.transition_t = 0.0;
            slot.phase = WheelPhase::Exiting;
            if cfg.hook_wheel_effects != 0 {
                slot.ripple_t = 0.0;
                slot.ripple_color = slot.color;
            }
        }

        if slot.phase == WheelPhase::Hidden {
            return;
        }

        slot.transition_t = (slot.transition_t + dt).min(0.18);
        match slot.phase {
            WheelPhase::Entering => {
                let dur = if slot.reentering { 0.07 } else { 0.14 };
                let p = (slot.transition_t / dur).clamp(0.0, 1.0);
                let scale_ease = if slot.reentering {
                    1.0 - (1.0 - p).powi(3)
                } else {
                    let b = p - 1.0;
                    1.0 + 2.70158 * b * b * b + 1.70158 * b * b
                };
                let alpha_p = (slot.transition_t / 0.06).clamp(0.0, 1.0);
                let alpha_ease = 1.0 - (1.0 - alpha_p).powi(3);
                slot.scale = slot.from_scale + (1.0 - slot.from_scale) * scale_ease;
                slot.alpha = slot.from_alpha + (1.0 - slot.from_alpha) * alpha_ease;
                if p >= 1.0 {
                    slot.phase = WheelPhase::Active;
                    slot.scale = 1.0;
                    slot.alpha = 1.0;
                }
            }
            WheelPhase::Active => {
                slot.scale = 1.0;
                slot.alpha = 1.0;
            }
            WheelPhase::Exiting => {
                let p = (slot.transition_t / 0.18).clamp(0.0, 1.0);
                let inv = 1.0 - p * p;
                slot.scale = slot.from_scale + (0.70 - slot.from_scale) * (p * p);
                slot.alpha = slot.from_alpha * inv;
                if p >= 1.0 && (slot.ripple_t >= 1.0 || cfg.hook_wheel_effects == 0) {
                    *slot = HookWheelSlot::default();
                    return;
                }
            }
            WheelPhase::Hidden => return,
        }

        if slot.ripple_t < 1.0 {
            slot.ripple_t = (slot.ripple_t + dt * 3.8).min(1.0);
        }
        slot.flow_phase = (slot.flow_phase + dt / 5.5) % 1.0;
        slot.breath_phase = (slot.breath_phase + dt / 3.0) % 1.0;

        render_wheel_slot(gfx, cfg, slot, pixel_size, alpha_mul);
    }
}

fn render_wheel_slot(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    slot: &HookWheelSlot,
    pixel_size: f32,
    alpha_mul: f32,
) {
    let alpha = (slot.alpha * alpha_mul).clamp(0.0, 1.0);
    let size_scale = cfg.hook_wheel_size.clamp(50, 200) as f32 / 100.0;
    let effects_on = cfg.hook_wheel_effects != 0;
    let breath = 0.5 - 0.5 * (slot.breath_phase * TAU).cos();

    if alpha > 0.005 {
        if slot.endless {
            if cfg.hook_wheel_endless_style == HOOK_WHEEL_ENDLESS_RING {
                render_endless_ring(gfx, slot, size_scale, pixel_size, alpha, effects_on, breath);
            } else {
                render_endless_infinity(gfx, slot, size_scale, pixel_size, alpha, effects_on, breath);
            }
        } else {
            render_timed_ring(gfx, slot, size_scale, pixel_size, alpha, effects_on, breath);
        }
    }

    if effects_on && slot.ripple_t < 1.0 {
        let ease = 1.0 - (1.0 - slot.ripple_t).powi(3);
        let r_inner = (BASE_OUTER_RADIUS + 1.0 + ease * 9.0) * size_scale;
        let r_outer = r_inner + (2.4 - ease * 1.4) * size_scale;
        let r_alpha = (1.0 - slot.ripple_t).powi(2) * 0.55 * alpha_mul;
        if r_alpha > 0.005 {
            gfx.texture_clear();
            gfx.quads_begin();
            let col = ColorRgba::new(slot.ripple_color.r, slot.ripple_color.g, slot.ripple_color.b, r_alpha);
            emit_solid_arc(gfx, slot.pos, r_inner, r_outer, 0.0, TAU, col, RING_SEGMENTS);
            gfx.quads_end();
        }
    }
}

fn render_timed_ring(
    gfx: &mut Graphics,
    slot: &HookWheelSlot,
    size_scale: f32,
    pixel_size: f32,
    alpha: f32,
    effects_on: bool,
    breath: f32,
) {
    let urgent_pulse = if effects_on && slot.progress < 0.22 {
        0.5 + 0.5 * (slot.breath_phase * TAU * 4.5).sin()
    } else {
        0.0
    };
    let scale = slot.scale * size_scale * (1.0 + urgent_pulse * 0.06);
    let inner = BASE_INNER_RADIUS * scale;
    let outer = BASE_OUTER_RADIUS * scale;
    let outline = (pixel_size * 0.7).min(inner * 0.25);

    gfx.texture_clear();
    gfx.quads_begin();
    emit_solid_arc(
        gfx,
        slot.pos,
        inner - outline,
        outer + outline,
        0.0,
        TAU,
        ColorRgba::new(0.04, 0.07, 0.11, alpha * 0.45),
        RING_SEGMENTS,
    );
    emit_solid_arc(
        gfx,
        slot.pos,
        inner,
        outer,
        0.0,
        TAU,
        ColorRgba::new(slot.color.r, slot.color.g, slot.color.b, alpha * 0.20),
        RING_SEGMENTS,
    );
    if effects_on {
        let strength = 0.65 + breath * 0.35 + urgent_pulse * 0.45;
        for (spread, layer_alpha) in [(3.8, 0.10), (2.2, 0.18), (1.0, 0.30)] {
            emit_ring_glow(
                gfx,
                slot.pos,
                outer,
                outer + spread * scale,
                slot.progress,
                ColorRgba::new(
                    slot.color.r,
                    slot.color.g,
                    slot.color.b,
                    alpha * layer_alpha * strength,
                ),
            );
        }
    }
    if slot.progress > 0.001 {
        let sweep = TAU * slot.progress.clamp(0.0, 1.0);
        let segs = ((RING_SEGMENTS as f32 * slot.progress).ceil() as usize).max(4);
        emit_solid_arc(
            gfx,
            slot.pos,
            inner,
            outer,
            0.0,
            sweep,
            ColorRgba::new(slot.color.r, slot.color.g, slot.color.b, alpha),
            segs,
        );
    }
    gfx.quads_end();
}

fn render_endless_ring(
    gfx: &mut Graphics,
    slot: &HookWheelSlot,
    size_scale: f32,
    pixel_size: f32,
    alpha: f32,
    effects_on: bool,
    breath: f32,
) {
    let scale = slot.scale * size_scale;
    let inner = BASE_INNER_RADIUS * scale;
    let outer = BASE_OUTER_RADIUS * scale;
    let soft = (pixel_size * 0.75).max(scale * 0.35);
    let core_alpha = alpha * if effects_on { 0.88 + breath * 0.12 } else { 0.95 };

    gfx.texture_clear();
    gfx.quads_begin();
    emit_solid_arc(
        gfx,
        slot.pos,
        inner - soft,
        outer + soft,
        0.0,
        TAU,
        ColorRgba::new(0.04, 0.07, 0.11, alpha * 0.38),
        RING_SEGMENTS,
    );
    for i in 0..RING_SEGMENTS {
        let p0 = i as f32 / RING_SEGMENTS as f32;
        let p1 = (i + 1) as f32 / RING_SEGMENTS as f32;
        let a0 = p0 * TAU - PI * 0.5;
        let a1 = p1 * TAU - PI * 0.5;
        let dir0 = Vec2::new(a0.cos(), a0.sin());
        let dir1 = Vec2::new(a1.cos(), a1.sin());
        let (r0, g0, b0) = hsl_to_rgb((p0 - slot.flow_phase).rem_euclid(1.0) * 360.0, 0.85, 0.62);
        let (r1, g1, b1) = hsl_to_rgb((p1 - slot.flow_phase).rem_euclid(1.0) * 360.0, 0.85, 0.62);
        let c0 = ColorRgba::new(r0, g0, b0, core_alpha);
        let c1 = ColorRgba::new(r1, g1, b1, core_alpha);

        if effects_on {
            let glow_a = alpha * (0.24 + breath * 0.14);
            let gc0 = ColorRgba::new(c0.r, c0.g, c0.b, glow_a);
            let gc1 = ColorRgba::new(c1.r, c1.g, c1.b, glow_a);
            gfx.set_color4(gc0, gc1, ColorRgba::new(c1.r, c1.g, c1.b, 0.0), ColorRgba::new(c0.r, c0.g, c0.b, 0.0));
            let gq = FreeformItem::new(
                slot.pos.x + dir0.x * outer,
                slot.pos.y + dir0.y * outer,
                slot.pos.x + dir1.x * outer,
                slot.pos.y + dir1.y * outer,
                slot.pos.x + dir0.x * (outer + 3.2 * scale),
                slot.pos.y + dir0.y * (outer + 3.2 * scale),
                slot.pos.x + dir1.x * (outer + 3.2 * scale),
                slot.pos.y + dir1.y * (outer + 3.2 * scale),
            );
            gfx.quads_draw_freeform(&[gq]);
        }

        gfx.set_color4(c0, c1, c1, c0);
        let q = FreeformItem::new(
            slot.pos.x + dir0.x * inner,
            slot.pos.y + dir0.y * inner,
            slot.pos.x + dir1.x * inner,
            slot.pos.y + dir1.y * inner,
            slot.pos.x + dir0.x * outer,
            slot.pos.y + dir0.y * outer,
            slot.pos.x + dir1.x * outer,
            slot.pos.y + dir1.y * outer,
        );
        gfx.quads_draw_freeform(&[q]);
    }
    gfx.quads_end();
}

fn render_endless_infinity(
    gfx: &mut Graphics,
    slot: &HookWheelSlot,
    size_scale: f32,
    pixel_size: f32,
    alpha: f32,
    effects_on: bool,
    breath: f32,
) {
    let breath_scale = if effects_on { 0.97 + breath * 0.05 } else { 1.0 };
    let scale = slot.scale * size_scale * breath_scale;
    let core_half = (pixel_size * 0.65).max(scale * 1.1);
    let core_alpha = alpha * if effects_on { 0.90 + breath * 0.10 } else { 0.95 };

    let sample_inf = |i: usize| -> (Vec2, Vec2, f32) {
        let frac = i as f32 / INFINITY_POINTS as f32;
        let angle = frac * TAU;
        let pos = Vec2::new(
            INFINITY_HALF_W * angle.cos() * scale,
            INFINITY_HALF_H * (angle * 2.0).sin() * scale,
        );
        let tangent = Vec2::new(
            -INFINITY_HALF_W * angle.sin(),
            2.0 * INFINITY_HALF_H * (angle * 2.0).cos(),
        );
        let len = (tangent.x * tangent.x + tangent.y * tangent.y).sqrt().max(1e-4);
        let normal = Vec2::new(-tangent.y / len, tangent.x / len);
        (pos, normal, frac)
    };

    gfx.texture_clear();
    gfx.quads_begin();
    for i in 0..INFINITY_POINTS {
        let (p0, n0, f0) = sample_inf(i);
        let (p1, n1, f1) = sample_inf(i + 1);
        let (r0, g0, b0) = hsl_to_rgb((f0 - slot.flow_phase).rem_euclid(1.0) * 360.0, 0.85, 0.62);
        let (r1, g1, b1) = hsl_to_rgb((f1 - slot.flow_phase).rem_euclid(1.0) * 360.0, 0.85, 0.62);
        let c0 = ColorRgba::new(r0, g0, b0, core_alpha);
        let c1 = ColorRgba::new(r1, g1, b1, core_alpha);

        if effects_on {
            let glow_half = core_half + 1.8 * scale;
            let glow_a = alpha * (0.28 + breath * 0.12);
            let gc0 = ColorRgba::new(c0.r, c0.g, c0.b, glow_a);
            let gc1 = ColorRgba::new(c1.r, c1.g, c1.b, glow_a);
            gfx.set_color4(gc0, gc1, gc1, gc0);
            let gq = FreeformItem::new(
                slot.pos.x + p0.x - n0.x * glow_half,
                slot.pos.y + p0.y - n0.y * glow_half,
                slot.pos.x + p1.x - n1.x * glow_half,
                slot.pos.y + p1.y - n1.y * glow_half,
                slot.pos.x + p0.x + n0.x * glow_half,
                slot.pos.y + p0.y + n0.y * glow_half,
                slot.pos.x + p1.x + n1.x * glow_half,
                slot.pos.y + p1.y + n1.y * glow_half,
            );
            gfx.quads_draw_freeform(&[gq]);
        }

        gfx.set_color4(c0, c1, c1, c0);
        let q = FreeformItem::new(
            slot.pos.x + p0.x - n0.x * core_half,
            slot.pos.y + p0.y - n0.y * core_half,
            slot.pos.x + p1.x - n1.x * core_half,
            slot.pos.y + p1.y - n1.y * core_half,
            slot.pos.x + p0.x + n0.x * core_half,
            slot.pos.y + p0.y + n0.y * core_half,
            slot.pos.x + p1.x + n1.x * core_half,
            slot.pos.y + p1.y + n1.y * core_half,
        );
        gfx.quads_draw_freeform(&[q]);
    }
    gfx.quads_end();
}

fn emit_solid_arc(
    gfx: &mut Graphics,
    center: Vec2,
    inner: f32,
    outer: f32,
    start_angle: f32,
    end_angle: f32,
    color: ColorRgba,
    segments: usize,
) {
    if end_angle <= start_angle || outer <= inner || color.a <= 0.001 || segments == 0 {
        return;
    }
    gfx.set_color(color);
    let span = end_angle - start_angle;
    for i in 0..segments {
        let a0 = start_angle + span * (i as f32 / segments as f32) - PI * 0.5;
        let a1 = start_angle + span * ((i + 1) as f32 / segments as f32) - PI * 0.5;
        let (s0, c0) = (a0.sin(), a0.cos());
        let (s1, c1) = (a1.sin(), a1.cos());
        let item = FreeformItem::new(
            center.x + c0 * inner,
            center.y + s0 * inner,
            center.x + c1 * inner,
            center.y + s1 * inner,
            center.x + c0 * outer,
            center.y + s0 * outer,
            center.x + c1 * outer,
            center.y + s1 * outer,
        );
        gfx.quads_draw_freeform(&[item]);
    }
}

fn emit_ring_glow(
    gfx: &mut Graphics,
    center: Vec2,
    inner: f32,
    outer: f32,
    progress: f32,
    inner_color: ColorRgba,
) {
    if progress <= 0.001 || outer <= inner || inner_color.a <= 0.001 {
        return;
    }
    let segs = ((RING_SEGMENTS as f32 * progress).ceil() as usize).max(4);
    let sweep = TAU * progress.clamp(0.0, 1.0);
    let outer_color = ColorRgba::new(inner_color.r, inner_color.g, inner_color.b, 0.0);
    gfx.set_color4(inner_color, inner_color, outer_color, outer_color);
    for i in 0..segs {
        let a0 = sweep * (i as f32 / segs as f32) - PI * 0.5;
        let a1 = sweep * ((i + 1) as f32 / segs as f32) - PI * 0.5;
        let (s0, c0) = (a0.sin(), a0.cos());
        let (s1, c1) = (a1.sin(), a1.cos());
        let item = FreeformItem::new(
            center.x + c0 * inner,
            center.y + s0 * inner,
            center.x + c1 * inner,
            center.y + s1 * inner,
            center.x + c0 * outer,
            center.y + s0 * outer,
            center.x + c1 * outer,
            center.y + s1 * outer,
        );
        gfx.quads_draw_freeform(&[item]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_matches_standard_ddnet_hook_window() {
        assert!((hook_countdown_progress(0.0, 1.25, 50.0, false) - 1.0).abs() < 1e-5);
        assert!((hook_countdown_progress(30.0, 1.25, 50.0, false) - 0.5).abs() < 1e-5);
        assert!((hook_countdown_progress(60.0, 1.25, 50.0, false) - 0.0).abs() < 1e-5);
        assert!((hook_countdown_progress(80.0, 1.25, 50.0, false) - 0.0).abs() < 1e-5);
        assert!((hook_countdown_progress(60.0, 1.25, 50.0, true) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn interpolate_hook_tick_avoids_blending_new_grabs() {
        assert!((interpolate_hook_tick(10, 12, 0.5, true) - 11.0).abs() < 1e-5);
        assert!((interpolate_hook_tick(10, 12, 0.5, false) - 12.0).abs() < 1e-5);
        assert!((interpolate_hook_tick(45, 1, 0.5, true) - 1.0).abs() < 1e-5);
    }
}
