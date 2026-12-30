//! Analytical damped-spring animation for the HUD weapon bar (ported from QmClient).

use renet_protocol::game::NUM_WEAPONS;

pub const HUD_WEAPON_ANIM_OFF: i32 = 0;
pub const HUD_WEAPON_ANIM_REDUCED: i32 = 1;
pub const HUD_WEAPON_ANIM_FULL: i32 = 2;

const ACTIVE_SCALE: f32 = 1.2;
const INACTIVE_SCALE: f32 = 1.0;
const ACTIVE_ALPHA: f32 = 1.0;
const INACTIVE_ALPHA: f32 = 0.4;
const PICKUP_SCALE: f32 = 0.9;
const MAX_FRAME_DT: f32 = 0.1;
const SWITCH_IMPULSE: f32 = 17.0;
const REDUCED_IMPULSE_FACTOR: f32 = 0.65;
const MAX_SWITCH_SPEED: f32 = 18.0;
const MAX_SWITCH_SCALE: f32 = 1.4;
const NUM_W: usize = NUM_WEAPONS as usize;

#[derive(Clone, Copy, Debug)]
struct SpringConfig {
    mass: f32,
    stiffness: f32,
    damping: f32,
    rest_epsilon: f32,
    rest_velocity: f32,
}

impl SpringConfig {
    fn from_response(response_sec: f32, damping_ratio: f32, eps: f32, vel: f32, motion: i32) -> Self {
        let response = response_sec.max(0.0001);
        let omega = std::f32::consts::TAU / response;
        let mut cfg = Self {
            mass: 1.0,
            stiffness: omega * omega,
            damping: 2.0 * damping_ratio * omega,
            rest_epsilon: eps,
            rest_velocity: vel,
        };
        if motion == HUD_WEAPON_ANIM_REDUCED {
            cfg.damping *= 1.35;
            cfg.rest_epsilon *= 2.0;
            cfg.rest_velocity *= 2.0;
        }
        cfg
    }
}

fn spring_advance(value: &mut f32, velocity: &mut f32, target: f32, cfg: SpringConfig, dt: f32) {
    if !(dt > 0.0) || (*value == target && *velocity == 0.0) {
        return;
    }
    let mass = cfg.mass.max(1e-4);
    let stiffness = cfg.stiffness.max(0.0);
    let damping = cfg.damping.max(0.0);
    let omega0 = (stiffness / mass).sqrt();
    if omega0 <= 1e-6 {
        let lambda = damping / mass;
        if lambda <= 1e-9 {
            *value += *velocity * dt;
        } else {
            let decay = (-lambda * dt).exp();
            *value += *velocity * (1.0 - decay) / lambda;
            *velocity *= decay;
        }
    } else {
        let zeta = damping / (2.0 * mass * omega0);
        let disp = *value - target;
        let v0 = *velocity;
        if zeta < 1.0 {
            let omega_d = omega0 * (1.0 - zeta * zeta).max(0.0).sqrt();
            let a = disp;
            let b = (v0 + zeta * omega0 * disp) / omega_d;
            let decay = (-zeta * omega0 * dt).exp();
            let cos_dt = (omega_d * dt).cos();
            let sin_dt = (omega_d * dt).sin();
            *value = target + decay * (a * cos_dt + b * sin_dt);
            *velocity = decay
                * ((b * omega_d - a * zeta * omega0) * cos_dt
                    - (a * omega_d + b * zeta * omega0) * sin_dt);
        } else if zeta > 1.0 {
            let root = omega0 * (zeta * zeta - 1.0).max(0.0).sqrt();
            let s1 = -zeta * omega0 + root;
            let s2 = -zeta * omega0 - root;
            let a = (v0 - s2 * disp) / (s1 - s2);
            let b = (s1 * disp - v0) / (s1 - s2);
            let e1 = (s1 * dt).exp();
            let e2 = (s2 * dt).exp();
            *value = target + a * e1 + b * e2;
            *velocity = a * s1 * e1 + b * s2 * e2;
        } else {
            let a = disp;
            let b = v0 + omega0 * disp;
            let decay = (-omega0 * dt).exp();
            *value = target + (a + b * dt) * decay;
            *velocity = (v0 - omega0 * b * dt) * decay;
        }
    }
    if (*value - target).abs() <= cfg.rest_epsilon && velocity.abs() <= cfg.rest_velocity {
        *value = target;
        *velocity = 0.0;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HudWeaponTarget {
    pub held: bool,
    pub pos_x: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct HudWeaponSlot {
    pub pos_x: f32,
    pub scale: f32,
    pub alpha: f32,
    pub pos_x_velocity: f32,
    pub scale_velocity: f32,
    pub alpha_velocity: f32,
    pub target_x: f32,
    pub held: bool,
}

impl Default for HudWeaponSlot {
    fn default() -> Self {
        Self {
            pos_x: 0.0,
            scale: INACTIVE_SCALE,
            alpha: 0.0,
            pos_x_velocity: 0.0,
            scale_velocity: 0.0,
            alpha_velocity: 0.0,
            target_x: 0.0,
            held: false,
        }
    }
}

/// Persistent animation state for the HUD weapon bar across frames.
#[derive(Clone, Debug)]
pub struct HudWeaponBarAnim {
    slots: [HudWeaponSlot; NUM_W],
    last_client_id: i32,
    active_weapon: i32,
}

impl Default for HudWeaponBarAnim {
    fn default() -> Self {
        Self {
            slots: [HudWeaponSlot::default(); NUM_W],
            last_client_id: -1,
            active_weapon: -1,
        }
    }
}

impl HudWeaponBarAnim {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn active_weapon(&self) -> i32 {
        self.active_weapon
    }

    pub fn slot(&self, weapon: usize) -> &HudWeaponSlot {
        &self.slots[weapon]
    }

    pub fn update(
        &mut self,
        client_id: i32,
        mut active_weapon: i32,
        targets: &[HudWeaponTarget; NUM_W],
        motion_level: i32,
        dt: f32,
    ) {
        if !(0..NUM_WEAPONS).contains(&active_weapon) || !targets[active_weapon as usize].held {
            active_weapon = -1;
        }
        let motion = motion_level.clamp(HUD_WEAPON_ANIM_OFF, HUD_WEAPON_ANIM_FULL);
        let snap = motion == HUD_WEAPON_ANIM_OFF
            || self.last_client_id < 0
            || self.last_client_id != client_id;
        let dt = dt.clamp(0.0, MAX_FRAME_DT);

        let scale_spring = SpringConfig::from_response(0.20, 0.68, 0.002, 0.05, motion);
        let alpha_spring = SpringConfig::from_response(0.20, 1.0, 0.002, 0.05, motion);
        let pos_spring = SpringConfig::from_response(0.22, 1.0, 0.05, 0.5, motion);

        for weapon in 0..NUM_W {
            let target = targets[weapon];
            let slot = &mut self.slots[weapon];
            let active = weapon as i32 == active_weapon;
            let target_scale = if active { ACTIVE_SCALE } else { INACTIVE_SCALE };
            let target_alpha = if target.held {
                if active { ACTIVE_ALPHA } else { INACTIVE_ALPHA }
            } else {
                0.0
            };

            if snap {
                *slot = HudWeaponSlot::default();
                if target.held {
                    slot.pos_x = target.pos_x;
                    slot.target_x = target.pos_x;
                    slot.scale = target_scale;
                    slot.alpha = target_alpha;
                    slot.held = true;
                }
                continue;
            }

            if target.held {
                if !slot.held && slot.alpha == 0.0 {
                    slot.pos_x = target.pos_x;
                    slot.scale = PICKUP_SCALE;
                }
                slot.target_x = target.pos_x;
            }
            slot.held = target.held;
            if !slot.held && slot.alpha == 0.0 {
                *slot = HudWeaponSlot::default();
                continue;
            }

            if active && active_weapon != self.active_weapon {
                apply_switch_impulse(slot, motion);
            }
            spring_advance(&mut slot.pos_x, &mut slot.pos_x_velocity, slot.target_x, pos_spring, dt);
            spring_advance(&mut slot.scale, &mut slot.scale_velocity, target_scale, scale_spring, dt);
            spring_advance(&mut slot.alpha, &mut slot.alpha_velocity, target_alpha, alpha_spring, dt);
            slot.alpha = slot.alpha.clamp(0.0, 1.0);
            if !slot.held && slot.alpha == 0.0 {
                *slot = HudWeaponSlot::default();
            }
        }

        self.last_client_id = client_id;
        self.active_weapon = active_weapon;
    }
}

fn apply_switch_impulse(slot: &mut HudWeaponSlot, motion: i32) {
    let impulse = if motion == HUD_WEAPON_ANIM_REDUCED {
        SWITCH_IMPULSE * REDUCED_IMPULSE_FACTOR
    } else {
        SWITCH_IMPULSE
    };
    let headroom = ((MAX_SWITCH_SCALE - slot.scale) / (MAX_SWITCH_SCALE - INACTIVE_SCALE))
        .clamp(0.0, 1.0);
    let speed_room = (MAX_SWITCH_SPEED * headroom - slot.scale_velocity).max(0.0);
    slot.scale_velocity += impulse.min(speed_room);
}

#[cfg(test)]
mod tests {
    use super::*;
    use renet_protocol::game::{WEAPON_GUN, WEAPON_HAMMER, WEAPON_LASER};

    fn sample_targets() -> [HudWeaponTarget; NUM_W] {
        let mut t = [HudWeaponTarget::default(); NUM_W];
        t[WEAPON_HAMMER as usize] = HudWeaponTarget { held: true, pos_x: 14.0 };
        t[WEAPON_GUN as usize] = HudWeaponTarget { held: true, pos_x: 30.0 };
        t[WEAPON_LASER as usize] = HudWeaponTarget { held: true, pos_x: 42.0 };
        t
    }

    #[test]
    fn full_motion_overshoots_then_settles() {
        let targets = sample_targets();
        let mut anim = HudWeaponBarAnim::default();
        anim.update(1, WEAPON_HAMMER, &targets, HUD_WEAPON_ANIM_FULL, 1.0 / 240.0);

        let mut peak = 0.0f32;
        for _ in 0..240 {
            anim.update(1, WEAPON_GUN, &targets, HUD_WEAPON_ANIM_FULL, 1.0 / 240.0);
            peak = peak.max(anim.slot(WEAPON_GUN as usize).scale);
        }
        assert!(peak > 1.24 && peak <= 1.45);
        assert_eq!(anim.slot(WEAPON_GUN as usize).scale, 1.2);
        assert_eq!(anim.slot(WEAPON_GUN as usize).alpha, 1.0);
        assert_eq!(anim.slot(WEAPON_HAMMER as usize).scale, 1.0);
        assert_eq!(anim.slot(WEAPON_HAMMER as usize).alpha, 0.4);
    }

    #[test]
    fn reduced_motion_peaks_lower_than_full() {
        let targets = sample_targets();
        let mut reduced = HudWeaponBarAnim::default();
        let mut full = HudWeaponBarAnim::default();
        reduced.update(1, WEAPON_HAMMER, &targets, HUD_WEAPON_ANIM_REDUCED, 1.0 / 240.0);
        full.update(1, WEAPON_HAMMER, &targets, HUD_WEAPON_ANIM_FULL, 1.0 / 240.0);

        let (mut peak_r, mut peak_f) = (0.0f32, 0.0f32);
        for _ in 0..120 {
            reduced.update(1, WEAPON_GUN, &targets, HUD_WEAPON_ANIM_REDUCED, 1.0 / 240.0);
            full.update(1, WEAPON_GUN, &targets, HUD_WEAPON_ANIM_FULL, 1.0 / 240.0);
            peak_r = peak_r.max(reduced.slot(WEAPON_GUN as usize).scale);
            peak_f = peak_f.max(full.slot(WEAPON_GUN as usize).scale);
        }
        assert!(peak_r > 1.20 && peak_r < peak_f - 0.05);
    }

    #[test]
    fn off_motion_and_client_switch_snap_immediately() {
        let targets = sample_targets();
        let mut anim = HudWeaponBarAnim::default();
        anim.update(1, WEAPON_HAMMER, &targets, HUD_WEAPON_ANIM_FULL, 1.0 / 60.0);
        anim.update(2, WEAPON_LASER, &targets, HUD_WEAPON_ANIM_FULL, 1.0 / 60.0);
        assert_eq!(anim.slot(WEAPON_LASER as usize).scale, 1.2);
        assert_eq!(anim.slot(WEAPON_LASER as usize).alpha, 1.0);

        anim.update(2, WEAPON_GUN, &targets, HUD_WEAPON_ANIM_OFF, 1.0 / 60.0);
        assert_eq!(anim.slot(WEAPON_GUN as usize).scale, 1.2);
        assert_eq!(anim.slot(WEAPON_LASER as usize).alpha, 0.4);
    }
}
