//! Seamless in-world weapon swap animations (Brief/Normal/Full + continuous rapid-swap)
//! and per-weapon idle animations with configurable inactivity threshold.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, distance, mix_f32};
use renet_graphics::{ColorRgba, Graphics, QuadItem};
use renet_protocol::game::{
    WEAPON_GRENADE, WEAPON_GUN, WEAPON_HAMMER, WEAPON_LASER, WEAPON_NINJA, WEAPON_SHOTGUN,
};

use super::vector_fx::{draw_vector_star, emit_polygon_ring};
use crate::config::ExtentedConfig;

pub const WEAPON_SWAP_OFF: i32 = 0;
pub const WEAPON_SWAP_BRIEF: i32 = 1;
pub const WEAPON_SWAP_NORMAL: i32 = 2;
pub const WEAPON_SWAP_FULL: i32 = 3;

pub const WEAPON_TARGET_OWN: i32 = 0;
pub const WEAPON_TARGET_ALL: i32 = 1;

pub const WEAPON_IDLE_DELAY_MIN_S: i32 = 30;
pub const WEAPON_IDLE_DELAY_MAX_S: i32 = 1800;
pub const DEFAULT_WEAPON_IDLE_DELAY_S: i32 = 30;

pub const HAMMER_SWING_OFF: i32 = 0;
pub const HAMMER_SWING_SPIN: i32 = 1;
pub const HAMMER_SWING_HEAVY_SLAM: i32 = 2;
pub const HAMMER_SWING_DOUBLE_SLASH: i32 = 3;

const AIM_IDLE_THRESHOLD_RAD: f32 = 0.07;
const MOVE_IDLE_SPEED: f32 = 10.0;
const TELEPORT_SNAP_DIST: f32 = 128.0;
const SWAP_CLICK_FX_CAP: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct WeaponAnimObserveInput {
    pub dt_s: f32,
    pub weapon: i32,
    pub pos: Vec2,
    pub vel: Vec2,
    pub aim_angle: f32,
    pub dir: Vec2,
    pub hook_state: i32,
    pub attack_tick: i32,
    pub attack_ticks_passed: f32,
    pub is_own: bool,
    pub weapon_base_pos: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponAnimPose {
    pub active_weapon: i32,
    pub offset: Vec2,
    pub angle_offset: f32,
    pub scale: Vec2,
    pub flip_override: Option<bool>,
    pub hand_offset: Vec2,
    pub hide_hand: bool,
    pub laser_glint: f32,
}

impl WeaponAnimPose {
    fn neutral(weapon: i32) -> Self {
        Self {
            active_weapon: weapon,
            offset: Vec2::new(0.0, 0.0),
            angle_offset: 0.0,
            scale: Vec2::new(1.0, 1.0),
            flip_override: None,
            hand_offset: Vec2::new(0.0, 0.0),
            hide_hand: false,
            laser_glint: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct SwapClickFx {
    pos: Vec2,
    life: f32,
    life_span: f32,
    rot: f32,
    color: ColorRgba,
}

#[derive(Clone)]
struct ClientWeaponAnimState {
    initialized: bool,
    confirmed_weapon: i32,
    shown_weapon: i32,
    last_pos: Vec2,
    last_aim_angle: f32,
    last_attack_tick: i32,
    // Seamless current evaluated pose (shared across idle / swap transitions)
    cur_offset: Vec2,
    cur_vel: Vec2,
    cur_angle: f32,
    cur_ang_vel: f32,
    cur_scale: f32,
    // Swap state
    swap_active: bool,
    swap_mode: i32,
    swap_elapsed: f32,
    swap_duration: f32,
    swap_morph_at: f32,
    morph_triggered: bool,
    start_offset: Vec2,
    start_vel: Vec2,
    start_angle: f32,
    start_ang_vel: f32,
    target_angle: f32,
    apex_offset: Vec2,
    start_scale: f32,
    scale_pulse: f32,
    rapid_timer: f32,
    rapid_streak: u32,
    // Idle state
    idle_timer_s: f32,
    idle_phase_s: f32,
    idle_blend: f32,
}

impl Default for ClientWeaponAnimState {
    fn default() -> Self {
        Self {
            initialized: false,
            confirmed_weapon: -1,
            shown_weapon: -1,
            last_pos: Vec2::new(0.0, 0.0),
            last_aim_angle: 0.0,
            last_attack_tick: 0,
            cur_offset: Vec2::new(0.0, 0.0),
            cur_vel: Vec2::new(0.0, 0.0),
            cur_angle: 0.0,
            cur_ang_vel: 0.0,
            cur_scale: 1.0,
            swap_active: false,
            swap_mode: WEAPON_SWAP_OFF,
            swap_elapsed: 0.0,
            swap_duration: 0.0,
            swap_morph_at: 0.0,
            morph_triggered: false,
            start_offset: Vec2::new(0.0, 0.0),
            start_vel: Vec2::new(0.0, 0.0),
            start_angle: 0.0,
            start_ang_vel: 0.0,
            target_angle: 0.0,
            apex_offset: Vec2::new(0.0, 0.0),
            start_scale: 1.0,
            scale_pulse: 0.0,
            rapid_timer: 0.0,
            rapid_streak: 0,
            idle_timer_s: 0.0,
            idle_phase_s: 0.0,
            idle_blend: 0.0,
        }
    }
}

/// Manages seamless weapon swap transitions, click sparks, and unique weapon idle loops.
pub struct WeaponAnimTracker {
    clients: Vec<ClientWeaponAnimState>,
    click_fx: Vec<SwapClickFx>,
}

impl Default for WeaponAnimTracker {
    fn default() -> Self {
        Self {
            clients: (0..renet_protocol::system::MAX_CLIENTS as usize)
                .map(|_| ClientWeaponAnimState::default())
                .collect(),
            click_fx: Vec::new(),
        }
    }
}

fn wrap_angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    d
}

fn weapon_click_color(weapon: i32) -> ColorRgba {
    match weapon {
        WEAPON_HAMMER => ColorRgba::new(0.95, 0.85, 0.65, 1.0),
        WEAPON_GUN => ColorRgba::new(0.75, 0.90, 1.0, 1.0),
        WEAPON_SHOTGUN => ColorRgba::new(1.0, 0.68, 0.35, 1.0),
        WEAPON_GRENADE => ColorRgba::new(1.0, 0.42, 0.32, 1.0),
        WEAPON_LASER => ColorRgba::new(0.55, 0.82, 1.0, 1.0),
        WEAPON_NINJA => ColorRgba::new(0.88, 0.72, 1.0, 1.0),
        _ => ColorRgba::new(1.0, 1.0, 1.0, 1.0),
    }
}

/// Evaluates a C1-continuous cubic Hermite spline + derivative in normalized time `u in [0, 1]`.
fn hermite_f32(p0: f32, v0: f32, p1: f32, v1: f32, dur: f32, u: f32) -> (f32, f32) {
    let t = u.clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;

    let val = h00 * p0 + h10 * dur * v0 + h01 * p1 + h11 * dur * v1;

    let dh00 = 6.0 * t2 - 6.0 * t;
    let dh10 = 3.0 * t2 - 4.0 * t + 1.0;
    let dh01 = -6.0 * t2 + 6.0 * t;
    let dh11 = 3.0 * t2 - 2.0 * t;
    let deriv = (dh00 * p0 + dh10 * dur * v0 + dh01 * p1 + dh11 * dur * v1) / dur.max(0.02);
    (val, deriv)
}

fn hermite_vec2(p0: Vec2, v0: Vec2, p1: Vec2, v1: Vec2, dur: f32, u: f32) -> (Vec2, Vec2) {
    let (x, vx) = hermite_f32(p0.x, v0.x, p1.x, v1.x, dur, u);
    let (y, vy) = hermite_f32(p0.y, v0.y, p1.y, v1.y, dur, u);
    (Vec2::new(x, y), Vec2::new(vx, vy))
}

/// Evaluates the current swap pose smoothly without any discontinuous angle or offset jumps.
fn eval_swap_pose(st: &ClientWeaponAnimState, dir: Vec2) -> (Vec2, Vec2, f32, f32, f32) {
    let t = (st.swap_elapsed / st.swap_duration.max(0.05)).clamp(0.0, 1.0);
    let face = if dir.x < 0.0 { -1.0 } else { 1.0 };

    if st.swap_mode == WEAPON_SWAP_FULL {
        // Two C1-joined Hermite halves:
        // Phase A [0 .. swap_morph_at]: smoothly launch from (start_offset, start_vel) to airborne apex with upward hang
        // Phase B [swap_morph_at .. 1]: descend smoothly from apex back to (0, 0) with gentle catch settle
        let m = st.swap_morph_at.clamp(0.25, 0.70);
        let apex_vel = Vec2::new(-dir.x * 4.0, 0.0);
        let (off, vel) = if t < m {
            let d = st.swap_duration * m;
            let u = (t / m).clamp(0.0, 1.0);
            hermite_vec2(st.start_offset, st.start_vel, st.apex_offset, apex_vel, d, u)
        } else {
            let d = st.swap_duration * (1.0 - m);
            let u = ((t - m) / (1.0 - m).max(0.01)).clamp(0.0, 1.0);
            // Soft downward settle overshoot smoothly dying out at u=1
            let (base_off, base_vel) = hermite_vec2(
                st.apex_offset,
                apex_vel,
                Vec2::new(0.0, 0.0),
                Vec2::new(0.0, 0.0),
                d,
                u,
            );
            let cushion = (u * PI).sin().powi(2) * (1.0 - u) * 7.5;
            let cushion_vel = 2.0 * PI * (u * PI).sin() * (u * PI).cos() * (1.0 - u) * 7.5 / d.max(0.04);
            (
                Vec2::new(base_off.x, base_off.y + cushion),
                Vec2::new(base_vel.x, base_vel.y + cushion_vel),
            )
        };

        // Smooth C1 rotation from start_angle -> target_angle (which is ALWAYS an exact integer multiple of TAU!)
        let (ang, ang_vel) = hermite_f32(
            st.start_angle,
            st.start_ang_vel,
            st.target_angle,
            0.0,
            st.swap_duration,
            t,
        );

        let base_sc = mix_f32(st.start_scale, 1.0, t.powf(0.7));
        let sc = base_sc + st.scale_pulse * ((t * PI).sin()).clamp(0.0, 1.0);
        return (off, vel, ang, ang_vel, sc);
    }

    // Brief & Normal: smooth continuous Hermite retract -> settle
    let m = st.swap_morph_at.clamp(0.20, 0.55);
    let peak_off = st.apex_offset;
    let peak_ang = if st.swap_mode == WEAPON_SWAP_BRIEF {
        -0.30 * face
    } else {
        -0.75 * face
    };
    let (off, vel) = if t < m {
        let d = st.swap_duration * m;
        let u = (t / m).clamp(0.0, 1.0);
        hermite_vec2(st.start_offset, st.start_vel, peak_off, Vec2::new(0.0, 0.0), d, u)
    } else {
        let d = st.swap_duration * (1.0 - m);
        let u = ((t - m) / (1.0 - m).max(0.01)).clamp(0.0, 1.0);
        hermite_vec2(peak_off, Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0), d, u)
    };
    let (ang, ang_vel) = if t < m {
        let d = st.swap_duration * m;
        let u = (t / m).clamp(0.0, 1.0);
        hermite_f32(st.start_angle, st.start_ang_vel, peak_ang, 0.0, d, u)
    } else {
        let d = st.swap_duration * (1.0 - m);
        let u = ((t - m) / (1.0 - m).max(0.01)).clamp(0.0, 1.0);
        hermite_f32(peak_ang, 0.0, 0.0, 0.0, d, u)
    };
    let min_sc = if st.swap_mode == WEAPON_SWAP_BRIEF {
        0.84
    } else {
        0.78
    };
    let sc = if t < m {
        mix_f32(st.start_scale, min_sc, (t / m).clamp(0.0, 1.0))
    } else {
        mix_f32(min_sc, 1.0, 1.0 - (1.0 - ((t - m) / (1.0 - m)).clamp(0.0, 1.0)).powi(2))
    };
    (off, vel, ang, ang_vel, sc)
}

fn eval_hammer_swing_pose(mode: i32, attack_ticks_passed: f32, dir: Vec2) -> (Vec2, f32, Vec2) {
    if mode == HAMMER_SWING_OFF || !(0.0..12.0).contains(&attack_ticks_passed) {
        return (Vec2::new(0.0, 0.0), 0.0, Vec2::new(1.0, 1.0));
    }
    let u = (attack_ticks_passed / 12.0).clamp(0.0, 1.0);
    let smooth_u = u * u * (3.0 - 2.0 * u);
    let face = if dir.x < 0.0 { -1.0 } else { 1.0 };
    let perp = Vec2::new(-dir.y * face, dir.x * face);

    match mode {
        HAMMER_SWING_SPIN => {
            let push = (u * PI).sin() * 8.5;
            let arc = (u * TAU).sin() * 3.0;
            let off = dir * push + perp * arc;
            let ang = TAU * face * smooth_u;
            let sc = 1.0 + 0.12 * (u * PI).sin();
            (off, ang, Vec2::new(sc, sc))
        }
        HAMMER_SWING_HEAVY_SLAM => {
            if u < 0.28 {
                let p = u / 0.28;
                let s = p * p * (3.0 - 2.0 * p);
                let off = -dir * (7.0 * s) + Vec2::new(0.0, -7.5 * s);
                let ang = -0.95 * face * s;
                let sc = 1.0 - 0.06 * s;
                (off, ang, Vec2::new(sc, sc))
            } else if u < 0.60 {
                let p = (u - 0.28) / 0.32;
                let s = p * p;
                let off = dir * mix_f32(-7.0, 12.5, s) + Vec2::new(0.0, mix_f32(-7.5, 4.5, s));
                let ang = mix_f32(-0.95, 1.15, s) * face;
                let impact = (p * PI).sin();
                (off, ang, Vec2::new(1.0 + 0.18 * impact, 1.0 - 0.12 * impact))
            } else {
                let p = (u - 0.60) / 0.40;
                let s = 1.0 - p * p * (3.0 - 2.0 * p);
                let off = (dir * 12.5 + Vec2::new(0.0, 4.5)) * s;
                let ang = 1.15 * face * s;
                (off, ang, Vec2::new(1.0, 1.0))
            }
        }
        HAMMER_SWING_DOUBLE_SLASH => {
            let sweep = (u * PI).sin();
            let whip = (u * TAU).sin();
            let off = dir * (10.5 * sweep) + perp * (6.5 * whip);
            let ang = (whip * 0.85 - smooth_u * TAU) * face;
            let sc = 1.0 + 0.14 * sweep;
            (off, ang, Vec2::new(sc, sc))
        }
        _ => (Vec2::new(0.0, 0.0), 0.0, Vec2::new(1.0, 1.0)),
    }
}

fn eval_idle_pose(weapon: i32, phase_s: f32, dir: Vec2, blend: f32) -> (Vec2, f32, f32) {
    if blend <= 0.002 {
        return (Vec2::new(0.0, 0.0), 0.0, 0.0);
    }
    const CYCLE: f32 = 4.6;
    let phase = (phase_s % CYCLE) / 2.6;
    if phase >= 1.0 {
        // Gentle breathing sway synced smoothly across cycle boundaries (`sin == 0` near boundaries)
        let rest_u = ((phase_s % CYCLE) - 2.6) / (CYCLE - 2.6);
        let breath = (rest_u * TAU).sin() * 1.1 * blend;
        return (Vec2::new(0.0, breath), 0.0, 0.0);
    }
    let face = if dir.x < 0.0 { -1.0 } else { 1.0 };
    // Smooth Hann-like envelope `0.5 * (1 - cos(TAU * t))` guarantees both `env` and `env'` are 0 at ends!
    let env = 0.5 * (1.0 - (phase * TAU).cos()) * blend;

    match weapon {
        WEAPON_HAMMER => {
            let sway = (phase * PI * 3.0).sin() * 0.42 * env;
            let lift = -((phase * PI).sin() * 7.5 + (phase * PI * 2.0).sin().max(0.0) * 3.5) * env;
            (Vec2::new(-dir.x * 2.0 * env, lift), sway * face, 0.0)
        }
        WEAPON_GUN => {
            // Smooth full 360° finger spin inside showcase window returning seamlessly to 0 mod TAU
            let spin_u = ((phase - 0.15) / 0.70).clamp(0.0, 1.0);
            let smooth_u = spin_u * spin_u * (3.0 - 2.0 * spin_u);
            let hop = -(spin_u * PI).sin() * 12.0 * blend;
            let tilt = (phase * TAU).sin() * 0.16 * face * env;
            (
                Vec2::new(0.0, hop),
                -smooth_u * TAU * face + tilt,
                0.0,
            )
        }
        WEAPON_SHOTGUN => {
            let tilt = -0.68 * face * env;
            let pump = (phase * TAU * 2.0).sin() * 4.2 * env;
            (
                Vec2::new(dir.x * pump * 0.6, -5.5 * env + pump.abs() * 0.5),
                tilt,
                0.0,
            )
        }
        WEAPON_GRENADE => {
            let toss_u = (phase * 2.0) % 1.0;
            let toss_arc = (toss_u * PI).sin() * 13.0 * env;
            let wobble = (phase * PI * 4.0).sin() * 0.22 * face * env;
            (Vec2::new(-dir.x * 1.5 * env, -toss_arc), wobble, 0.0)
        }
        WEAPON_LASER => {
            let roll = 0.52 * face * env;
            let bob = -(phase * PI).sin() * 5.0 * env;
            let glint = (phase * PI).sin().powi(2) * env;
            (Vec2::new(dir.x * 2.0 * env, bob), roll, glint)
        }
        WEAPON_NINJA => {
            // Smooth double-pass figure-8 blade flourish without sprite flip snaps
            let flourish = (phase * PI).sin() * 9.0 * env;
            let blade_spin = (phase * TAU).sin() * 0.65 * face * env;
            (Vec2::new(-dir.x * 3.0 * env, -flourish), blade_spin, 0.0)
        }
        _ => (Vec2::new(0.0, 0.0), 0.0, 0.0),
    }
}

impl WeaponAnimTracker {
    pub fn reset(&mut self) {
        for c in &mut self.clients {
            *c = ClientWeaponAnimState::default();
        }
        self.click_fx.clear();
    }

    pub fn clear_client(&mut self, client_id: usize) {
        if let Some(c) = self.clients.get_mut(client_id) {
            *c = ClientWeaponAnimState::default();
        }
    }

    pub fn step_fx(&mut self, dt_s: f32) {
        if self.click_fx.is_empty() {
            return;
        }
        for fx in &mut self.click_fx {
            fx.life += dt_s;
        }
        self.click_fx.retain(|fx| fx.life < fx.life_span);
    }

    pub fn render_fx(&self, gfx: &mut Graphics) {
        if self.click_fx.is_empty() {
            return;
        }
        gfx.texture_clear();
        gfx.blend_additive();
        gfx.quads_begin();
        for fx in &self.click_fx {
            let p = (fx.life / fx.life_span).clamp(0.0, 1.0);
            let fade = (1.0 - p) * (1.0 - p);
            let r = 6.0 + p * 18.0;
            emit_polygon_ring(
                gfx,
                fx.pos,
                (r - 2.6 * (1.0 - p)).max(0.5),
                r,
                18,
                fx.rot,
                ColorRgba::new(fx.color.r, fx.color.g, fx.color.b, 0.85 * fade),
            );
            draw_vector_star(
                gfx,
                fx.pos,
                12.0 * (1.0 - p * 0.65),
                fx.rot + p * 1.4,
                ColorRgba::new(fx.color.r, fx.color.g, fx.color.b, 0.55 * fade),
                ColorRgba::new(1.0, 1.0, 1.0, 0.88 * fade),
            );
            let _ = QuadItem::new(0.0, 0.0, 0.0, 0.0);
        }
        gfx.quads_end();
        gfx.blend_normal();
        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    }

    pub fn observe_and_compute(
        &mut self,
        client_id: usize,
        cfg: &ExtentedConfig,
        input: &WeaponAnimObserveInput,
    ) -> WeaponAnimPose {
        let Some(st) = self.clients.get_mut(client_id) else {
            return WeaponAnimPose::neutral(input.weapon);
        };
        let swap_enabled = cfg.weapon_swap_anim != WEAPON_SWAP_OFF
            && (cfg.weapon_swap_target == WEAPON_TARGET_ALL || input.is_own);
        let idle_enabled =
            cfg.weapon_idle_anim != 0 && (cfg.weapon_idle_others != 0 || input.is_own);
        let dt = input.dt_s.clamp(0.0, 0.1);
        let face = if input.dir.x < 0.0 { -1.0 } else { 1.0 };

        let moved = !st.initialized
            || distance(st.last_pos, input.pos) > 1.5
            || input.vel.x * input.vel.x + input.vel.y * input.vel.y > MOVE_IDLE_SPEED * MOVE_IDLE_SPEED;
        let teleported = st.initialized && distance(st.last_pos, input.pos) > TELEPORT_SNAP_DIST;
        let fired = st.initialized
            && (input.attack_tick != st.last_attack_tick || input.attack_ticks_passed < 3.0);
        let hooked = input.hook_state > 0;
        let aim_moved = !st.initialized
            || wrap_angle_diff(input.aim_angle, st.last_aim_angle).abs() > AIM_IDLE_THRESHOLD_RAD;

        if !st.initialized || teleported {
            *st = ClientWeaponAnimState {
                initialized: true,
                confirmed_weapon: input.weapon,
                shown_weapon: input.weapon,
                last_pos: input.pos,
                last_aim_angle: input.aim_angle,
                last_attack_tick: input.attack_tick,
                ..ClientWeaponAnimState::default()
            };
            return WeaponAnimPose::neutral(input.weapon);
        }

        st.rapid_timer = (st.rapid_timer - dt).max(0.0);
        if st.rapid_timer == 0.0 {
            st.rapid_streak = 0;
        }

        if input.weapon != st.confirmed_weapon {
            let prev_shown = st.shown_weapon;
            st.confirmed_weapon = input.weapon;
            if swap_enabled && input.weapon >= 0 {
                // Capture exact current continuous state (C0 + C1) — zero teleport ever!
                let cur_pos = st.cur_offset;
                let cur_vel = st.cur_vel;
                let cur_ang = if st.swap_active {
                    st.cur_angle
                } else {
                    wrap_angle_near_zero(st.cur_angle)
                };
                let cur_ang_vel = st.cur_ang_vel;
                let cur_sc = st.cur_scale;

                if st.swap_active {
                    st.rapid_streak = st.rapid_streak.saturating_add(1).min(6);
                    st.rapid_timer = 0.50;
                    st.swap_mode = cfg.weapon_swap_anim;
                    st.start_offset = cur_pos;
                    st.start_vel = cur_vel;
                    st.start_angle = cur_ang;
                    st.start_ang_vel = cur_ang_vel;
                    st.start_scale = cur_sc;
                    st.swap_elapsed = 0.0;

                    if cfg.weapon_swap_anim == WEAPON_SWAP_FULL {
                        // Seamless rapid scroll in Full: keep current position/angle/velocity continuous!
                        let in_air = cur_pos.y < -12.0;
                        if in_air {
                            // Weapon is already flying/spinning mid-air: switch cleanly in flight and extend arc slightly!
                            st.shown_weapon = input.weapon;
                            st.morph_triggered = true;
                            st.scale_pulse = 0.16;
                            st.swap_duration = 0.38;
                            st.swap_morph_at = 0.30;
                            st.apex_offset = Vec2::new(-input.dir.x * 5.0, (cur_pos.y - 10.0).clamp(-42.0, -28.0));
                            st.target_angle = next_integer_turn_ahead(cur_ang, face);
                            push_click_fx(&mut self.click_fx, input.weapon_base_pos + cur_pos, input.weapon);
                        } else {
                            // Near hand: re-launch smoothly from exact current pose upward
                            st.shown_weapon = if prev_shown >= 0 { prev_shown } else { input.weapon };
                            st.morph_triggered = false;
                            st.scale_pulse = 0.14;
                            st.swap_duration = 0.44;
                            st.swap_morph_at = 0.44;
                            st.apex_offset = Vec2::new(-input.dir.x * 5.0, -34.0);
                            st.target_angle = next_integer_turn_ahead(cur_ang, face);
                        }
                    } else {
                        // Brief / Normal: interrupt-blend smoothly from current pose without snap
                        let dur = if cfg.weapon_swap_anim == WEAPON_SWAP_BRIEF { 0.11 } else { 0.21 };
                        let speed = (1.0 + st.rapid_streak as f32 * 0.22).min(1.85);
                        st.shown_weapon = input.weapon;
                        st.morph_triggered = true;
                        st.scale_pulse = 0.0;
                        st.swap_duration = dur / speed;
                        st.swap_morph_at = 0.25;
                        st.apex_offset = if cfg.weapon_swap_anim == WEAPON_SWAP_BRIEF {
                            Vec2::new(-input.dir.x * 6.0, 5.0)
                        } else {
                            Vec2::new(-input.dir.x * 10.0, 12.0)
                        };
                        st.target_angle = 0.0;
                    }
                } else {
                    st.swap_active = true;
                    st.swap_mode = cfg.weapon_swap_anim;
                    st.swap_elapsed = 0.0;
                    st.rapid_streak = 0;
                    st.rapid_timer = 0.50;
                    st.morph_triggered = false;
                    st.shown_weapon = if prev_shown >= 0 { prev_shown } else { input.weapon };
                    st.start_offset = cur_pos;
                    st.start_vel = cur_vel;
                    st.start_angle = cur_ang;
                    st.start_ang_vel = cur_ang_vel;
                    st.start_scale = cur_sc;

                    match st.swap_mode {
                        WEAPON_SWAP_FULL => {
                            st.swap_duration = 0.48;
                            st.swap_morph_at = 0.46;
                            st.scale_pulse = 0.16;
                            st.apex_offset = Vec2::new(-input.dir.x * 5.0, -34.0);
                            st.target_angle = next_integer_turn_ahead(cur_ang, face);
                        }
                        WEAPON_SWAP_NORMAL => {
                            st.swap_duration = 0.24;
                            st.swap_morph_at = 0.42;
                            st.scale_pulse = 0.0;
                            st.apex_offset = Vec2::new(-input.dir.x * 11.0, 13.0);
                            st.target_angle = 0.0;
                        }
                        _ => {
                            st.swap_duration = 0.12;
                            st.swap_morph_at = 0.30;
                            st.scale_pulse = 0.0;
                            st.apex_offset = Vec2::new(-input.dir.x * 8.0, 6.0);
                            st.target_angle = 0.0;
                        }
                    }
                }
            } else {
                st.swap_active = false;
                st.shown_weapon = input.weapon;
                st.cur_offset = Vec2::new(0.0, 0.0);
                st.cur_vel = Vec2::new(0.0, 0.0);
                st.cur_angle = 0.0;
                st.cur_ang_vel = 0.0;
                st.cur_scale = 1.0;
            }
        }

        // Player fired mid-swap -> accelerate remaining catch smoothly without teleporting!
        if st.swap_active && fired && input.attack_ticks_passed < 2.2 {
            st.shown_weapon = st.confirmed_weapon;
            st.morph_triggered = true;
            let rem = (st.swap_duration - st.swap_elapsed).max(0.0);
            if rem > 0.085 {
                let speed_up = rem / 0.085;
                st.swap_elapsed = st.swap_elapsed * speed_up;
                st.swap_duration = st.swap_duration * speed_up;
            }
        }

        let mut pose = WeaponAnimPose::neutral(if st.swap_active {
            st.shown_weapon
        } else {
            input.weapon
        });

        if st.swap_active {
            st.swap_elapsed += dt;
            let morph_time = st.swap_duration * st.swap_morph_at;
            if !st.morph_triggered && st.swap_elapsed >= morph_time {
                st.morph_triggered = true;
                st.shown_weapon = st.confirmed_weapon;
                pose.active_weapon = st.shown_weapon;
                if st.swap_mode == WEAPON_SWAP_FULL {
                    push_click_fx(
                        &mut self.click_fx,
                        input.weapon_base_pos + st.apex_offset,
                        st.confirmed_weapon,
                    );
                }
            }
            if st.swap_elapsed >= st.swap_duration {
                st.swap_active = false;
                st.swap_elapsed = st.swap_duration;
                st.shown_weapon = st.confirmed_weapon;
                st.cur_offset = Vec2::new(0.0, 0.0);
                st.cur_vel = Vec2::new(0.0, 0.0);
                st.cur_angle = 0.0;
                st.cur_ang_vel = 0.0;
                st.cur_scale = 1.0;
                pose.active_weapon = st.shown_weapon;
            } else {
                let (off, vel, ang, ang_vel, sc) = eval_swap_pose(st, input.dir);
                st.cur_offset = off;
                st.cur_vel = vel;
                st.cur_angle = ang;
                st.cur_ang_vel = ang_vel;
                st.cur_scale = sc;
                pose.offset = off;
                pose.angle_offset = ang;
                pose.scale = Vec2::new(sc, sc);
                pose.hide_hand = false;
                // Hand seamlessly dips slightly on throw & rises gently for catch without popping invisible
                pose.hand_offset = Vec2::new(off.x * 0.30, (off.y * 0.22).max(-5.0));
            }
            st.idle_timer_s = 0.0;
            st.idle_blend = 0.0;
        } else {
            // Update inactivity timer (mouse micro-jitter ignored below AIM_IDLE_THRESHOLD_RAD)
            let active_action = moved || fired || hooked || aim_moved;
            if active_action || !idle_enabled {
                st.idle_timer_s = 0.0;
                st.idle_blend = (st.idle_blend - dt * 5.0).max(0.0);
                if st.idle_blend > 0.002 {
                    st.idle_phase_s += dt * 0.35;
                }
            } else {
                st.idle_timer_s += dt;
                let delay_s = cfg
                    .weapon_idle_delay
                    .clamp(WEAPON_IDLE_DELAY_MIN_S, WEAPON_IDLE_DELAY_MAX_S) as f32;
                if st.idle_timer_s >= delay_s {
                    st.idle_blend = (st.idle_blend + dt * 2.2).min(1.0);
                    st.idle_phase_s += dt;
                } else {
                    st.idle_blend = (st.idle_blend - dt * 5.0).max(0.0);
                }
            }

            if st.idle_blend > 0.002 {
                let (off, ang, glint) =
                    eval_idle_pose(pose.active_weapon, st.idle_phase_s, input.dir, st.idle_blend);
                st.cur_offset = off;
                st.cur_vel = Vec2::new(0.0, 0.0);
                st.cur_angle = ang;
                st.cur_ang_vel = 0.0;
                st.cur_scale = 1.0;
                pose.offset = off;
                pose.angle_offset = ang;
                pose.laser_glint = glint;
                pose.hand_offset = off * 0.35;
            } else {
                st.cur_offset = Vec2::new(0.0, 0.0);
                st.cur_vel = Vec2::new(0.0, 0.0);
                st.cur_angle = 0.0;
                st.cur_ang_vel = 0.0;
                st.cur_scale = 1.0;
            }
        }

        if !st.swap_active
            && pose.active_weapon == WEAPON_HAMMER
            && cfg.hammer_swing_anim != HAMMER_SWING_OFF
            && (cfg.hammer_swing_target == WEAPON_TARGET_ALL || input.is_own)
        {
            let (sw_off, sw_ang, sw_sc) =
                eval_hammer_swing_pose(cfg.hammer_swing_anim, input.attack_ticks_passed, input.dir);
            pose.offset += sw_off;
            pose.angle_offset += sw_ang;
            pose.scale = Vec2::new(pose.scale.x * sw_sc.x, pose.scale.y * sw_sc.y);
            pose.hand_offset += sw_off * 0.35;
        }

        st.last_pos = input.pos;
        st.last_attack_tick = input.attack_tick;
        if aim_moved {
            st.last_aim_angle = input.aim_angle;
        }

        pose
    }
}

fn wrap_angle_near_zero(a: f32) -> f32 {
    let mut r = a % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    r
}

fn next_integer_turn_ahead(cur_angle: f32, face: f32) -> f32 {
    if face >= 0.0 {
        // Rotate at least +0.6 turns forward to an exact integer multiple of TAU
        (cur_angle / TAU + 0.6).ceil() * TAU
    } else {
        (cur_angle / TAU - 0.6).floor() * TAU
    }
}

fn push_click_fx(list: &mut Vec<SwapClickFx>, pos: Vec2, weapon: i32) {
    if list.len() >= SWAP_CLICK_FX_CAP {
        list.remove(0);
    }
    list.push(SwapClickFx {
        pos,
        life: 0.0,
        life_span: 0.22,
        rot: (list.len() as f32) * 0.7,
        color: weapon_click_color(weapon),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_input(dt_s: f32, weapon: i32, aim_angle: f32) -> WeaponAnimObserveInput {
        WeaponAnimObserveInput {
            dt_s,
            weapon,
            pos: Vec2::new(100.0, 100.0),
            vel: Vec2::new(0.0, 0.0),
            aim_angle,
            dir: Vec2::new(aim_angle.cos(), aim_angle.sin()),
            hook_state: 0,
            attack_tick: 10,
            attack_ticks_passed: 20.0,
            is_own: true,
            weapon_base_pos: Vec2::new(112.0, 100.0),
        }
    }

    #[test]
    fn full_swap_is_seamless_and_rapid_swap_never_teleports() {
        let mut tracker = WeaponAnimTracker::default();
        let cfg = ExtentedConfig {
            weapon_swap_anim: WEAPON_SWAP_FULL,
            weapon_swap_target: WEAPON_TARGET_OWN,
            ..ExtentedConfig::default()
        };
        let mut prev = tracker.observe_and_compute(0, &cfg, &mk_input(0.016, WEAPON_HAMMER, 0.0));
        assert_eq!(prev.active_weapon, WEAPON_HAMMER);

        // Start full swap and step smoothly toward apex
        let mut max_step_jump = 0.0f32;
        let mut max_ang_jump = 0.0f32;
        let mut saw_midair_morph = false;
        for step in 0..45 {
            let target_wep = match step {
                0..=15 => WEAPON_SHOTGUN,
                16..=20 => WEAPON_LASER,
                _ => WEAPON_GRENADE,
            };
            let cur = tracker.observe_and_compute(0, &cfg, &mk_input(0.016, target_wep, 0.0));
            let dp = distance(prev.offset, cur.offset);
            let da = wrap_angle_diff(cur.angle_offset, prev.angle_offset).abs();
            // Even including rapid scroll ticks, position & angle must stay smooth without snapping
            max_step_jump = max_step_jump.max(dp);
            max_ang_jump = max_ang_jump.max(da);
            if step == 16 && cur.active_weapon != WEAPON_HAMMER {
                saw_midair_morph = true;
            }
            prev = cur;
        }
        assert!(max_step_jump < 6.0, "position jumped by {max_step_jump}");
        assert!(max_ang_jump < 0.65, "angle jumped by {max_ang_jump}");
        assert!(saw_midair_morph);

        // Run to completion and verify landing ends seamlessly at (0, 0, angle % TAU ~= 0)
        for _ in 0..60 {
            prev = tracker.observe_and_compute(0, &cfg, &mk_input(0.016, WEAPON_GRENADE, 0.0));
        }
        assert_eq!(prev.active_weapon, WEAPON_GRENADE);
        assert!(prev.offset.x.abs() < 0.01 && prev.offset.y.abs() < 0.01);
        assert!(wrap_angle_near_zero(prev.angle_offset).abs() < 0.01);
    }

    #[test]
    fn rapid_fire_after_swap_settles_smoothly_without_jump() {
        let mut tracker = WeaponAnimTracker::default();
        let cfg = ExtentedConfig {
            weapon_swap_anim: WEAPON_SWAP_FULL,
            ..ExtentedConfig::default()
        };
        tracker.observe_and_compute(0, &cfg, &mk_input(0.016, WEAPON_HAMMER, 0.0));
        let pre = tracker.observe_and_compute(0, &cfg, &mk_input(0.08, WEAPON_GRENADE, 0.0));
        let mut fire_inp = mk_input(0.016, WEAPON_GRENADE, 0.0);
        fire_inp.attack_tick = 11;
        fire_inp.attack_ticks_passed = 0.5;
        let on_fire = tracker.observe_and_compute(0, &cfg, &fire_inp);
        assert_eq!(on_fire.active_weapon, WEAPON_GRENADE);
        assert!(distance(pre.offset, on_fire.offset) < 8.0);
    }

    #[test]
    fn idle_triggers_after_delay_and_ignores_micro_aim_jitter() {
        let mut tracker = WeaponAnimTracker::default();
        let cfg = ExtentedConfig {
            weapon_idle_anim: 1,
            weapon_idle_delay: 30,
            ..ExtentedConfig::default()
        };
        tracker.observe_and_compute(0, &cfg, &mk_input(0.1, WEAPON_GUN, 0.0));

        let mut last = WeaponAnimPose::neutral(WEAPON_GUN);
        for i in 0..310 {
            let jitter = if i % 2 == 0 { 0.01 } else { -0.01 };
            last = tracker.observe_and_compute(0, &cfg, &mk_input(0.1, WEAPON_GUN, jitter));
        }
        assert!(tracker.clients[0].idle_blend > 0.5);
        assert!(last.offset.y.abs() > 0.0 || last.angle_offset.abs() > 0.0);

        tracker.observe_and_compute(0, &cfg, &mk_input(0.1, WEAPON_GUN, 0.5));
        assert_eq!(tracker.clients[0].idle_timer_s, 0.0);
    }

    #[test]
    fn hammer_swing_animations_move_and_settle_cleanly() {
        for mode in [
            HAMMER_SWING_SPIN,
            HAMMER_SWING_HEAVY_SLAM,
            HAMMER_SWING_DOUBLE_SLASH,
        ] {
            let mut tracker = WeaponAnimTracker::default();
            let cfg = ExtentedConfig {
                hammer_swing_anim: mode,
                hammer_swing_target: WEAPON_TARGET_OWN,
                ..ExtentedConfig::default()
            };
            tracker.observe_and_compute(0, &cfg, &mk_input(0.016, WEAPON_HAMMER, 0.0));
            let mut mid = mk_input(0.016, WEAPON_HAMMER, 0.0);
            mid.attack_tick = 11;
            mid.attack_ticks_passed = 4.5;
            let active_pose = tracker.observe_and_compute(0, &cfg, &mid);
            assert!(
                active_pose.offset.x.abs() > 0.5 || active_pose.angle_offset.abs() > 0.1,
                "mode {mode} produced static pose"
            );

            let mut end = mk_input(0.016, WEAPON_HAMMER, 0.0);
            end.attack_tick = 11;
            end.attack_ticks_passed = 15.0;
            let settled = tracker.observe_and_compute(0, &cfg, &end);
            assert!(settled.offset.x.abs() < 0.01 && settled.offset.y.abs() < 0.01);
            assert!(wrap_angle_near_zero(settled.angle_offset).abs() < 0.01);
        }
    }
}
