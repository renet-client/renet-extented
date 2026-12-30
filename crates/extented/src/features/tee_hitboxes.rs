//! Physics-accurate tee hitbox overlay (`re_tee_hitboxes*`).

use std::f32::consts::TAU;

use renet_game::gamecore::PHYSICAL_SIZE;
use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, Graphics};

use super::vector_fx::emit_segment_quad;
use crate::config::ExtentedConfig;

pub const TEE_HITBOX_TARGET_OWN: i32 = 0;
pub const TEE_HITBOX_TARGET_ALL: i32 = 1;

pub const TEE_COLLISION_RADIUS: f32 = PHYSICAL_SIZE * 1.25 * 0.5;
pub const TEE_HOOK_RADIUS: f32 = PHYSICAL_SIZE + 2.0;
pub const TEE_SOLID_HALF: f32 = PHYSICAL_SIZE * 0.5;

/// Returns whether hitboxes should be rendered for `client_id`.
pub fn should_render_tee_hitboxes(cfg: &ExtentedConfig, client_id: i32, local_ids: [i32; 2]) -> bool {
    if cfg.tee_hitboxes == 0 {
        return false;
    }
    if cfg.tee_hitboxes_target == TEE_HITBOX_TARGET_ALL {
        return true;
    }
    client_id >= 0 && (client_id == local_ids[0] || client_id == local_ids[1])
}

/// Returns whether the tee sprite/weapon should be hidden so only hitboxes are drawn.
pub fn should_hide_tee_model(cfg: &ExtentedConfig, client_id: i32, local_ids: [i32; 2]) -> bool {
    cfg.tee_hitboxes_hide_tee != 0 && should_render_tee_hitboxes(cfg, client_id, local_ids)
}

fn draw_box_outline(gfx: &mut Graphics, center: Vec2, half: f32, width: f32, col: ColorRgba) {
    let tl = Vec2::new(center.x - half, center.y - half);
    let tr = Vec2::new(center.x + half, center.y - half);
    let br = Vec2::new(center.x + half, center.y + half);
    let bl = Vec2::new(center.x - half, center.y + half);
    emit_segment_quad(gfx, tl, tr, width, col);
    emit_segment_quad(gfx, tr, br, width, col);
    emit_segment_quad(gfx, br, bl, width, col);
    emit_segment_quad(gfx, bl, tl, width, col);
}

fn draw_circle_outline(
    gfx: &mut Graphics,
    center: Vec2,
    radius: f32,
    segments: usize,
    width: f32,
    col: ColorRgba,
) {
    let segs = segments.max(12);
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * TAU;
        let p0 = center + Vec2::new(a0.cos(), a0.sin()) * radius;
        let p1 = center + Vec2::new(a1.cos(), a1.sin()) * radius;
        emit_segment_quad(gfx, p0, p1, width, col);
    }
}

/// Renders enabled DDNet hitboxes centered at `pos`.
pub fn render_tee_hitboxes(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    pos: Vec2,
    tee_alpha: f32,
) {
    let has_any = cfg.tee_hitboxes_freeze != 0
        || cfg.tee_hitboxes_solid != 0
        || cfg.tee_hitboxes_collision != 0
        || cfg.tee_hitboxes_hook != 0;
    if cfg.tee_hitboxes == 0 || !has_any {
        return;
    }

    let alpha = (cfg.tee_hitboxes_alpha.clamp(10, 100) as f32 / 100.0) * tee_alpha.clamp(0.1, 1.0);
    if alpha <= 0.01 {
        return;
    }

    gfx.texture_clear();
    gfx.blend_normal();
    gfx.quads_begin();

    if cfg.tee_hitboxes_hook != 0 {
        let col = ColorRgba::new(0.90, 0.38, 1.0, alpha * 0.72);
        draw_circle_outline(gfx, pos, TEE_HOOK_RADIUS, 40, 1.25, col);
    }
    if cfg.tee_hitboxes_collision != 0 {
        let col = ColorRgba::new(1.0, 0.76, 0.22, alpha * 0.85);
        draw_circle_outline(gfx, pos, TEE_COLLISION_RADIUS, 32, 1.35, col);
    }
    if cfg.tee_hitboxes_solid != 0 {
        let col = ColorRgba::new(0.28, 0.96, 0.48, alpha * 0.90);
        draw_box_outline(gfx, pos, TEE_SOLID_HALF, 1.35, col);
    }
    if cfg.tee_hitboxes_freeze != 0 {
        // DDNet freeze tiles test the exact tee center position `pos`.
        let outer = ColorRgba::new(0.16, 0.86, 1.0, alpha);
        let core = ColorRgba::new(0.92, 0.98, 1.0, alpha);
        draw_box_outline(gfx, pos, 3.0, 1.3, outer);
        emit_segment_quad(
            gfx,
            Vec2::new(pos.x - 8.5, pos.y),
            Vec2::new(pos.x + 8.5, pos.y),
            1.2,
            outer,
        );
        emit_segment_quad(
            gfx,
            Vec2::new(pos.x, pos.y - 8.5),
            Vec2::new(pos.x, pos.y + 8.5),
            1.2,
            outer,
        );
        emit_segment_quad(
            gfx,
            Vec2::new(pos.x - 1.5, pos.y),
            Vec2::new(pos.x + 1.5, pos.y),
            3.0,
            core,
        );
    }

    gfx.quads_end();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitbox_target_and_hide_respect_own_and_all() {
        let mut cfg = ExtentedConfig {
            tee_hitboxes: 1,
            tee_hitboxes_target: TEE_HITBOX_TARGET_OWN,
            tee_hitboxes_hide_tee: 1,
            ..ExtentedConfig::default()
        };
        let locals = [2, -1];
        assert!(should_render_tee_hitboxes(&cfg, 2, locals));
        assert!(!should_render_tee_hitboxes(&cfg, 5, locals));
        assert!(should_hide_tee_model(&cfg, 2, locals));
        assert!(!should_hide_tee_model(&cfg, 5, locals));

        cfg.tee_hitboxes_target = TEE_HITBOX_TARGET_ALL;
        assert!(should_render_tee_hitboxes(&cfg, 5, locals));
        assert!(should_hide_tee_model(&cfg, 5, locals));

        cfg.tee_hitboxes = 0;
        assert!(!should_render_tee_hitboxes(&cfg, 2, locals));
        assert!(!should_hide_tee_model(&cfg, 2, locals));
    }
}
