//! Jump apex calculation matching discrete DDNet vertical tick integration.

use renet_graphics::ColorRgba;

/// Default packed HSLA color for the jump height line (soft mint green).
pub const DEFAULT_JUMP_HEIGHT_COLOR: u32 = 6_401_973;

/// Default RGBA representation matching `DEFAULT_JUMP_HEIGHT_COLOR`.
pub const DEFAULT_JUMP_HEIGHT_RGBA: ColorRgba =
    ColorRgba::new(130.0 / 255.0, 232.0 / 255.0, 160.0 / 255.0, 1.0);

/// Computes rendered width (in world units before zoom) for `size > 0`.
pub fn jump_line_width(size: i32) -> f32 {
    0.5 + (size - 1) as f32 * 0.25
}

/// Simulates discrete vertical jump ticks from `start_y` until upward velocity
/// reaches zero or `step_y` hits a ceiling (`next_vel_y == 0.0`).
pub fn compute_jump_apex_y(
    start_y: f32,
    impulse: f32,
    gravity: f32,
    mut step_y: impl FnMut(f32, f32) -> (f32, f32),
) -> Option<f32> {
    if impulse <= 0.0 || gravity <= 0.0 {
        return None;
    }

    let mut cur_y = start_y;
    let mut vel_y = -impulse;
    for _ in 0..250 {
        if vel_y >= 0.0 {
            break;
        }
        let (next_y, next_vel_y) = step_y(cur_y, vel_y);
        cur_y = next_y;
        if next_vel_y >= 0.0 {
            break;
        }
        vel_y = next_vel_y + gravity;
    }
    Some(cur_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_air_jump_apex_matches_discrete_ddnet_ticks() {
        let apex_ground =
            compute_jump_apex_y(1000.0, 13.2, 0.5, |y, vy| (y + vy, vy)).expect("apex");
        assert!((apex_ground - (1000.0 - 180.9)).abs() < 1e-3);

        let apex_air =
            compute_jump_apex_y(1000.0, 12.0, 0.5, |y, vy| (y + vy, vy)).expect("apex");
        assert!((apex_air - (1000.0 - 150.0)).abs() < 1e-3);
    }

    #[test]
    fn jump_apex_stops_at_ceiling_collision() {
        let apex = compute_jump_apex_y(500.0, 13.2, 0.5, |y, vy| {
            let next = y + vy;
            if next <= 450.0 {
                (450.0, 0.0)
            } else {
                (next, vy)
            }
        })
        .expect("apex");
        assert!((apex - 450.0).abs() < 1e-5);
    }
}
