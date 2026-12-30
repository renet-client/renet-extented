//! Hammer weapon rotation modes.

use std::f32::consts::PI;

/// Computed pose for rendering the hammer weapon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HammerPose {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub draw_hand: bool,
    pub hand_x: f32,
    pub hand_y: f32,
}

/// Inputs required to compute the hammer pose for a player.
#[derive(Clone, Copy, Debug)]
pub struct HammerPoseInput {
    pub mode: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub dir_x: f32,
    pub dir_y: f32,
    pub aim_angle: f32,
    pub attach_x: f32,
    pub attach_y: f32,
    pub attach_angle: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub gun_offset_x: f32,
    pub gun_offset_y: f32,
    pub is_sit: bool,
    pub inactive: bool,
    pub last_attack_time: f32,
    pub attack_ticks_passed: f32,
}

/// Computes hammer position, rotation, and optional gun-style hand placement.
pub fn compute_hammer_pose(input: HammerPoseInput) -> HammerPose {
    let hammer_anim_scale = 5.0f32;
    match input.mode {
        1 => {
            let mut x = input.pos_x + input.attach_x;
            let mut y = input.pos_y + input.attach_y + input.offset_y;
            if input.dir_x < 0.0 {
                x -= input.offset_x;
            }
            if input.is_sit {
                y += 3.0;
            }
            let dir_sign = if input.dir_x < 0.0 { -1.0 } else { 1.0 };
            let mut rot = -PI / 2.0 + input.attach_angle * dir_sign * PI * 2.0 + input.aim_angle;
            if input.dir_x < 0.0 {
                rot += PI;
            }
            HammerPose {
                x,
                y,
                rotation: rot,
                draw_hand: false,
                hand_x: 0.0,
                hand_y: 0.0,
            }
        }
        2 => {
            let a = input.attack_ticks_passed / 5.0;
            let recoil = if a < 1.0 { (a * PI).sin() } else { 0.0 };
            let x = input.pos_x - input.dir_x * (recoil * 10.0 - 5.0);
            let mut y = input.pos_y - input.dir_y * (recoil * 10.0 - 5.0);
            if input.is_sit {
                y += 3.0;
            }
            let hand_x = input.pos_x + input.dir_x * (input.gun_offset_x - recoil * 10.0);
            let hand_y =
                input.pos_y + input.dir_y * (input.gun_offset_x - recoil * 10.0) + input.gun_offset_y;
            HammerPose {
                x,
                y,
                rotation: input.aim_angle + 2.0 * PI,
                draw_hand: true,
                hand_x,
                hand_y,
            }
        }
        _ => {
            let mut x = input.pos_x + input.attach_x;
            let mut y = input.pos_y + input.attach_y + input.offset_y;
            if input.dir_x < 0.0 {
                x -= input.offset_x;
            }
            if input.is_sit {
                y += 3.0;
            }
            let rotation = if !input.inactive || input.last_attack_time * hammer_anim_scale < 1.0 {
                if input.dir_x < 0.0 {
                    -PI / 2.0 - input.attach_angle * PI * 2.0
                } else {
                    -PI / 2.0 + input.attach_angle * PI * 2.0
                }
            } else if input.dir_x < 0.0 {
                100.0
            } else {
                500.0
            };
            HammerPose {
                x,
                y,
                rotation,
                draw_hand: false,
                hand_x: 0.0,
                hand_y: 0.0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hammer_mode_respects_variants() {
        let base = HammerPoseInput {
            mode: 0,
            pos_x: 100.0,
            pos_y: 200.0,
            dir_x: 1.0,
            dir_y: 0.0,
            aim_angle: 0.5,
            attach_x: 1.0,
            attach_y: 2.0,
            attach_angle: 0.0,
            offset_x: 4.0,
            offset_y: -2.0,
            gun_offset_x: 12.0,
            gun_offset_y: 4.0,
            is_sit: false,
            inactive: true,
            last_attack_time: 5.0,
            attack_ticks_passed: 25.0,
        };
        let p0 = compute_hammer_pose(base);
        assert!(!p0.draw_hand);
        assert_eq!(p0.rotation, 500.0);

        let p1 = compute_hammer_pose(HammerPoseInput { mode: 1, ..base });
        assert!(!p1.draw_hand);
        assert!((p1.rotation - (-PI / 2.0 + 0.5)).abs() < 1e-5);

        let p2 = compute_hammer_pose(HammerPoseInput { mode: 2, ..base });
        assert!(p2.draw_hand);
        assert!((p2.rotation - (0.5 + 2.0 * PI)).abs() < 1e-5);
    }
}
