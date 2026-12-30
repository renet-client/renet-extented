//! Cursor physics ruler showing tee hitbox, hook reach radius, and single/double jump apex.

use renet_game::vmath::Vec2;
use renet_map::collision::Collision;

pub const EDITOR_TEE_HALF: f32 = 14.0;
pub const EDITOR_HOOK_REACH_PX: f32 = 380.0;

#[derive(Clone, Copy, Debug)]
pub struct PhysicsRulerInfo {
    pub origin: Vec2,
    pub tee_half: f32,
    pub hook_radius: f32,
    pub ground_jump_apex_y: f32,
    pub double_jump_apex_y: f32,
    pub ceiling_y: Option<f32>,
}

fn simulate_jump_rise(gravity: f32, impulse: f32) -> f32 {
    let mut y = 0.0f32;
    let mut vy = -impulse;
    for _ in 0..120 {
        vy += gravity;
        if vy >= 0.0 {
            break;
        }
        y += vy;
    }
    -y
}

fn build_physics_ruler(
    world_pos: Vec2,
    is_ceiling: impl Fn(f32, f32) -> bool,
) -> PhysicsRulerInfo {
    let single_rise = simulate_jump_rise(0.5, 13.2);
    let double_rise = single_rise + simulate_jump_rise(0.5, 12.0);

    let mut ceiling_y = None;
    let scan_steps = (double_rise / 8.0).ceil() as i32 + 2;
    for step in 1..=scan_steps {
        let test_y = world_pos.y - EDITOR_TEE_HALF - step as f32 * 8.0;
        if is_ceiling(world_pos.x, test_y)
            || is_ceiling(world_pos.x - 10.0, test_y)
            || is_ceiling(world_pos.x + 10.0, test_y)
        {
            ceiling_y = Some(test_y + 8.0);
            break;
        }
    }

    let raw_single = world_pos.y - single_rise;
    let raw_double = world_pos.y - double_rise;
    let ground_jump_apex_y = ceiling_y.map_or(raw_single, |c| raw_single.max(c));
    let double_jump_apex_y = ceiling_y.map_or(raw_double, |c| raw_double.max(c));

    PhysicsRulerInfo {
        origin: world_pos,
        tee_half: EDITOR_TEE_HALF,
        hook_radius: EDITOR_HOOK_REACH_PX,
        ground_jump_apex_y,
        double_jump_apex_y,
        ceiling_y,
    }
}

/// Computes physics ruler geometry centered at `world_pos`, clamping jump lines at ceilings.
pub fn compute_physics_ruler(collision: &Collision, world_pos: Vec2) -> PhysicsRulerInfo {
    build_physics_ruler(world_pos, |x, y| collision.check_point(x, y))
}

/// Computes physics ruler geometry directly from raw game-layer tiles for editor overlays.
pub fn compute_physics_ruler_tiles(
    width: i32,
    height: i32,
    game_tiles: &[renet_map::mapitems::Tile],
    world_pos: Vec2,
) -> PhysicsRulerInfo {
    build_physics_ruler(world_pos, |x, y| {
        let tx = (x / 32.0).floor() as i32;
        let ty = (y / 32.0).floor() as i32;
        if tx < 0 || tx >= width || ty < 0 || ty >= height {
            return false;
        }
        let idx = game_tiles[(ty * width + tx) as usize].index as i32;
        idx == renet_map::mapitems::TILE_SOLID || idx == renet_map::mapitems::TILE_NOHOOK
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_rise_heights_are_physically_ordered() {
        let single = simulate_jump_rise(0.5, 13.2);
        let air = simulate_jump_rise(0.5, 12.0);
        assert!(single > 150.0 && single < 220.0);
        assert!(single + air > single * 1.6);
    }
}
