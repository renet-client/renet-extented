//! Radial direction indicators with smooth orbit curves, fade transitions, orbital trails,
//! and reactive event pulses (`re_player_indicator*`).

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, distance, normalize};
use renet_graphics::{ColorRgba, FreeformItem, Graphics};
use renet_protocol::system::MAX_CLIENTS;

use super::info_panel::unpack_hsla_color;
use crate::config::ExtentedConfig;

const TRAIL_MAX_POINTS: usize = 14;
const TRAIL_MIN_STEP: f32 = 1.6;
const HIT_DETECT_RADIUS: f32 = 44.0;
const PULSE_DURATION_SECS: f32 = 0.42;

/// Visual output computed for one player indicator in the current frame.
#[derive(Clone, Debug)]
pub struct PlayerIndicatorFrame {
    pub pos: Vec2,
    pub color: ColorRgba,
    pub scale: f32,
    pub saving_glow: f32,
    pub pulse_progress: f32,
    pub pulse_color: ColorRgba,
    pub trail_rel: Vec<Vec2>,
}

/// Snapshot/state input for stepping one player slot.
#[derive(Clone, Copy, Debug)]
pub struct PlayerIndicatorSample {
    pub client_id: usize,
    pub visible: bool,
    pub target_pos: Vec2,
    pub frozen: bool,
    pub inside_freeze_tile: bool,
}

#[derive(Clone, Debug)]
struct IndicatorSlot {
    active: bool,
    presence: f32,
    angle: f32,
    offset: f32,
    color: ColorRgba,
    prev_frozen: Option<bool>,
    pulse_progress: f32,
    pulse_color: ColorRgba,
    hit_kick: f32,
    saving_phase: f32,
    trail: VecDeque<Vec2>,
}

impl Default for IndicatorSlot {
    fn default() -> Self {
        Self {
            active: false,
            presence: 0.0,
            angle: 0.0,
            offset: 42.0,
            color: ColorRgba::new(1.0, 1.0, 1.0, 0.0),
            prev_frozen: None,
            pulse_progress: 0.0,
            pulse_color: ColorRgba::new(1.0, 1.0, 1.0, 0.0),
            hit_kick: 0.0,
            saving_phase: 0.0,
            trail: VecDeque::with_capacity(TRAIL_MAX_POINTS),
        }
    }
}

/// Persistent per-client indicator animation, color transition, trail, and event pulse tracker.
#[derive(Clone, Debug)]
pub struct PlayerIndicatorTracker {
    slots: Vec<IndicatorSlot>,
}

impl Default for PlayerIndicatorTracker {
    fn default() -> Self {
        Self {
            slots: vec![IndicatorSlot::default(); MAX_CLIENTS as usize],
        }
    }
}

impl PlayerIndicatorTracker {
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            *slot = IndicatorSlot::default();
        }
    }

    /// Triggers an impact pulse on active indicators near a hit/damage world position.
    pub fn trigger_hit_near(&mut self, hit_pos: Vec2, player_positions: &[(usize, Vec2)]) {
        for &(cid, pos) in player_positions {
            if distance(pos, hit_pos) <= HIT_DETECT_RADIUS
                && let Some(slot) = self.slots.get_mut(cid)
                && slot.active
            {
                slot.pulse_progress = 0.001;
                slot.pulse_color = ColorRgba::new(1.0, 0.72, 0.28, 1.0);
                slot.hit_kick = 1.0;
            }
        }
    }

    /// Advances animation state for one client and returns render parameters when visible.
    pub fn step_slot(
        &mut self,
        cfg: &ExtentedConfig,
        local_pos: Vec2,
        dt: f32,
        sample: PlayerIndicatorSample,
    ) -> Option<PlayerIndicatorFrame> {
        let slot = self.slots.get_mut(sample.client_id)?;
        let dt = dt.clamp(0.0, 0.05);
        let smooth_on = cfg.player_indicator_smooth != 0;
        let events_on = cfg.player_indicator_events != 0;
        let target_presence = if sample.visible { 1.0 } else { 0.0 };

        if !sample.visible && (!slot.active || !smooth_on || slot.presence <= 0.005) {
            slot.active = false;
            slot.presence = 0.0;
            slot.prev_frozen = None;
            slot.trail.clear();
            return None;
        }

        if sample.visible {
            let dir = sample.target_pos - local_pos;
            let target_angle = dir.y.atan2(dir.x);
            let target_offset = compute_indicator_offset(cfg, local_pos, sample.target_pos);
            let target_color = target_indicator_color(cfg, sample.frozen, sample.inside_freeze_tile);

            if !slot.active || !smooth_on {
                slot.active = true;
                slot.angle = target_angle;
                slot.offset = target_offset;
                slot.color = target_color;
                slot.presence = if smooth_on { 0.02 } else { 1.0 };
            } else {
                let orbit_k = 1.0 - (-16.0 * dt).exp();
                let color_k = 1.0 - (-12.0 * dt).exp();
                slot.angle += wrap_angle_delta(target_angle - slot.angle) * orbit_k;
                slot.offset += (target_offset - slot.offset) * orbit_k;
                slot.color = lerp_color(slot.color, target_color, color_k);
            }

            update_event_state(slot, sample.frozen, events_on);
        }

        advance_slot_timers(slot, target_presence, smooth_on, events_on, sample, dt);
        if slot.presence <= 0.005 {
            slot.active = false;
            slot.trail.clear();
            return None;
        }

        let kick_dist = if events_on { slot.hit_kick * 8.0 } else { 0.0 };
        let cur_offset = slot.offset + kick_dist;
        let rel = Vec2::new(slot.angle.cos() * cur_offset, slot.angle.sin() * cur_offset);
        let pos = local_pos + rel;

        update_orbital_trail(slot, cfg.player_indicator_trail != 0, rel);

        let scale = presence_scale(slot.presence, smooth_on)
            + if events_on { slot.hit_kick * 0.42 } else { 0.0 };
        let mut color = slot.color;
        color.a *= slot.presence;

        let saving_glow = if events_on && sample.frozen && !sample.inside_freeze_tile && sample.visible
        {
            0.5 + 0.5 * (slot.saving_phase * 5.5).sin()
        } else {
            0.0
        };

        Some(PlayerIndicatorFrame {
            pos,
            color,
            scale,
            saving_glow,
            pulse_progress: if events_on { slot.pulse_progress } else { 0.0 },
            pulse_color: slot.pulse_color,
            trail_rel: slot.trail.iter().copied().collect(),
        })
    }
}

fn update_event_state(slot: &mut IndicatorSlot, frozen: bool, events_on: bool) {
    if !events_on {
        slot.prev_frozen = Some(frozen);
        return;
    }
    if let Some(was_frozen) = slot.prev_frozen
        && was_frozen != frozen
    {
        slot.pulse_progress = 0.001;
        slot.hit_kick = if frozen { 0.55 } else { 1.0 };
        slot.pulse_color = if frozen {
            ColorRgba::new(0.42, 0.78, 1.0, 1.0)
        } else {
            ColorRgba::new(0.48, 1.0, 0.65, 1.0)
        };
    }
    slot.prev_frozen = Some(frozen);
}

fn advance_slot_timers(
    slot: &mut IndicatorSlot,
    target_presence: f32,
    smooth_on: bool,
    events_on: bool,
    sample: PlayerIndicatorSample,
    dt: f32,
) {
    if smooth_on {
        let rate = if target_presence > slot.presence {
            13.0
        } else {
            10.0
        };
        let k = 1.0 - (-rate * dt).exp();
        slot.presence += (target_presence - slot.presence) * k;
    } else {
        slot.presence = target_presence;
    }

    if events_on {
        if slot.pulse_progress > 0.0 {
            slot.pulse_progress += dt / PULSE_DURATION_SECS;
            if slot.pulse_progress >= 1.0 {
                slot.pulse_progress = 0.0;
            }
        }
        slot.hit_kick *= (-11.0 * dt).exp();
        if sample.frozen && !sample.inside_freeze_tile {
            slot.saving_phase += dt;
        } else {
            slot.saving_phase = 0.0;
        }
    } else {
        slot.pulse_progress = 0.0;
        slot.hit_kick = 0.0;
        slot.saving_phase = 0.0;
    }
}

fn update_orbital_trail(slot: &mut IndicatorSlot, enabled: bool, rel: Vec2) {
    if !enabled {
        slot.trail.clear();
        return;
    }
    let push = slot
        .trail
        .back()
        .is_none_or(|last| distance(*last, rel) >= TRAIL_MIN_STEP);
    if push {
        if slot.trail.len() >= TRAIL_MAX_POINTS {
            slot.trail.pop_front();
        }
        slot.trail.push_back(rel);
    }
}

fn presence_scale(presence: f32, smooth_on: bool) -> f32 {
    if !smooth_on {
        return 1.0;
    }
    let t = presence.clamp(0.0, 1.0);
    // Smooth cubic ease with subtle 8% overshoot near full reveal.
    let s = t - 1.0;
    (1.0 + 1.45 * s * s * s + 0.45 * s * s).max(0.15)
}

/// Computes orbit offset around the local player, optionally scaled by distance.
pub fn compute_indicator_offset(cfg: &ExtentedConfig, player_pos: Vec2, target_pos: Vec2) -> f32 {
    let min_off = cfg.player_indicator_offset.clamp(16, 200) as f32;
    if cfg.player_indicator_var_dist == 0 {
        return min_off;
    }
    let max_off = cfg.player_indicator_offset_max.clamp(16, 200) as f32;
    let max_dist = cfg.player_indicator_max_dist.clamp(500, 7000) as f32;
    let t = (distance(player_pos, target_pos) / max_dist).clamp(0.0, 1.0);
    min_off + (max_off - min_off) * t
}

/// Computes position and color for a player indicator marker.
pub fn compute_indicator_marker(
    cfg: &ExtentedConfig,
    local_pos: Vec2,
    target_pos: Vec2,
    frozen: bool,
    inside_freeze_tile: bool,
) -> (Vec2, ColorRgba) {
    let dir = normalize(target_pos - local_pos);
    let offset = compute_indicator_offset(cfg, local_pos, target_pos);
    let pos = local_pos + dir * offset;
    let color = target_indicator_color(cfg, frozen, inside_freeze_tile);
    (pos, color)
}

fn target_indicator_color(
    cfg: &ExtentedConfig,
    frozen: bool,
    inside_freeze_tile: bool,
) -> ColorRgba {
    let alpha = cfg.player_indicator_opacity.clamp(0, 100) as f32 / 100.0;
    let packed = if frozen {
        if inside_freeze_tile {
            cfg.player_indicator_freeze_color
        } else {
            cfg.player_indicator_saved_color
        }
    } else {
        cfg.player_indicator_alive_color
    };
    unpack_hsla_color(packed, alpha)
}

/// Renders an additive orbital trail from relative indicator positions anchored at `local_pos`.
pub fn draw_indicator_trail(
    gfx: &mut Graphics,
    local_pos: Vec2,
    frame: &PlayerIndicatorFrame,
    marker_radius: f32,
) {
    if frame.trail_rel.len() < 2 || frame.color.a <= 0.01 {
        return;
    }
    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    let count = frame.trail_rel.len();
    for i in 0..(count - 1) {
        let p0 = local_pos + frame.trail_rel[i];
        let p1 = local_pos + frame.trail_rel[i + 1];
        let dir = normalize(p1 - p0);
        if dir.x == 0.0 && dir.y == 0.0 {
            continue;
        }
        let perp = Vec2::new(-dir.y, dir.x);
        let t0 = i as f32 / (count - 1) as f32;
        let t1 = (i + 1) as f32 / (count - 1) as f32;
        let w0 = marker_radius * 0.65 * t0;
        let w1 = marker_radius * 0.65 * t1;

        let mut c0 = frame.color;
        let mut c1 = frame.color;
        c0.a = frame.color.a * 0.55 * t0 * t0;
        c1.a = frame.color.a * 0.55 * t1 * t1;
        gfx.set_color4(c1, c1, c0, c0);
        let a = p1 + perp * w1;
        let b = p1 - perp * w1;
        let c = p0 + perp * w0;
        let d = p0 - perp * w0;
        gfx.quads_draw_freeform(&[FreeformItem::new(a.x, a.y, b.x, b.y, c.x, c.y, d.x, d.y)]);
    }

    gfx.quads_end();
    gfx.blend_normal();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
}

/// Renders an expanding additive pulse ring around `center` for unfreeze/hit events.
pub fn draw_indicator_ring(
    gfx: &mut Graphics,
    center: Vec2,
    inner_r: f32,
    outer_r: f32,
    color: ColorRgba,
) {
    if outer_r <= inner_r || color.a <= 0.005 {
        return;
    }
    const SEGMENTS: usize = 20;
    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();
    gfx.set_color(color);

    for i in 0..SEGMENTS {
        let a0 = (i as f32 / SEGMENTS as f32) * TAU;
        let a1 = ((i + 1) as f32 / SEGMENTS as f32) * TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let i0 = Vec2::new(center.x + c0 * inner_r, center.y + s0 * inner_r);
        let i1 = Vec2::new(center.x + c1 * inner_r, center.y + s1 * inner_r);
        let o0 = Vec2::new(center.x + c0 * outer_r, center.y + s0 * outer_r);
        let o1 = Vec2::new(center.x + c1 * outer_r, center.y + s1 * outer_r);
        gfx.quads_draw_freeform(&[FreeformItem::new(
            o0.x, o0.y, o1.x, o1.y, i0.x, i0.y, i1.x, i1.y,
        )]);
    }

    gfx.quads_end();
    gfx.blend_normal();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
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

fn lerp_color(a: ColorRgba, b: ColorRgba, t: f32) -> ColorRgba {
    let t = t.clamp(0.0, 1.0);
    ColorRgba::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicator_offset_scales_when_variable_distance_enabled() {
        let mut cfg = ExtentedConfig::default();
        cfg.player_indicator_offset = 40;
        cfg.player_indicator_offset_max = 120;
        cfg.player_indicator_max_dist = 1000;

        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(500.0, 0.0);
        assert_eq!(compute_indicator_offset(&cfg, a, b), 40.0);

        cfg.player_indicator_var_dist = 1;
        assert!((compute_indicator_offset(&cfg, a, b) - 80.0).abs() < 1e-4);
    }

    #[test]
    fn tracker_interpolates_orbit_color_and_fade_smoothly() {
        let mut tracker = PlayerIndicatorTracker::default();
        let cfg = ExtentedConfig {
            player_indicator: 1,
            player_indicator_smooth: 1,
            player_indicator_trail: 1,
            player_indicator_events: 1,
            ..ExtentedConfig::default()
        };
        let local = Vec2::new(0.0, 0.0);

        // Reveal on left side (~+PI) then rotate across PI boundary to -0.9*PI.
        let f1 = tracker
            .step_slot(
                &cfg,
                local,
                0.016,
                PlayerIndicatorSample {
                    client_id: 1,
                    visible: true,
                    target_pos: Vec2::new(-100.0, 10.0),
                    frozen: true,
                    inside_freeze_tile: true,
                },
            )
            .expect("visible indicator");
        assert!(f1.color.a > 0.0);

        // Unfreezing should spawn a reactive pulse ring and kick scale.
        let f2 = tracker
            .step_slot(
                &cfg,
                local,
                0.02,
                PlayerIndicatorSample {
                    client_id: 1,
                    visible: true,
                    target_pos: Vec2::new(-100.0, -10.0),
                    frozen: false,
                    inside_freeze_tile: false,
                },
            )
            .expect("unfrozen pulse");
        assert!(f2.pulse_progress > 0.0);
        assert!(f2.pos.x < 0.0);

        // Hiding fades out smoothly instead of vanishing immediately.
        let f_hide = tracker.step_slot(
            &cfg,
            local,
            0.02,
            PlayerIndicatorSample {
                client_id: 1,
                visible: false,
                target_pos: Vec2::new(-100.0, -10.0),
                frozen: false,
                inside_freeze_tile: false,
            },
        );
        assert!(f_hide.is_some());
    }
}
