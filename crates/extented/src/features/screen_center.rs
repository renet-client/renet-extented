//! Full-screen intersecting crosshair lines (`re_screen_center*`).

use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, Graphics};

use super::info_panel::unpack_hsla_color;
use super::vector_fx::emit_segment_quad;
use crate::config::ExtentedConfig;

pub const SCREEN_CENTER_MODE_SCREEN: i32 = 0;
pub const SCREEN_CENTER_MODE_GAME: i32 = 1;

/// Pure white packed HSLA (`H=0, S=0, L=255`).
pub const DEFAULT_SCREEN_CENTER_COLOR: u32 = 255;

/// Computes clipped edge-to-edge endpoints of horizontal and vertical crosshair lines.
pub fn compute_crosshair_segments(
    view_tl: Vec2,
    view_br: Vec2,
    center: Vec2,
) -> ((Vec2, Vec2), (Vec2, Vec2)) {
    let cx = center.x.clamp(view_tl.x, view_br.x);
    let cy = center.y.clamp(view_tl.y, view_br.y);
    let horiz = (Vec2::new(view_tl.x, cy), Vec2::new(view_br.x, cy));
    let vert = (Vec2::new(cx, view_tl.y), Vec2::new(cx, view_br.y));
    (horiz, vert)
}

/// Renders edge-to-edge horizontal and vertical intersecting lines through `center`.
pub fn render_screen_center_lines(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    view_tl: Vec2,
    view_br: Vec2,
    center: Vec2,
    thickness_scale: f32,
) {
    if cfg.screen_center == 0 {
        return;
    }
    let alpha = cfg.screen_center_alpha.clamp(5, 100) as f32 / 100.0;
    let width = (cfg.screen_center_width.clamp(1, 20) as f32 * 0.25 * thickness_scale.max(0.1))
        .max(0.2);
    let base = unpack_hsla_color(cfg.screen_center_color, alpha);
    let col = ColorRgba::new(base.r, base.g, base.b, alpha);

    let ((hx0, hx1), (vy0, vy1)) = compute_crosshair_segments(view_tl, view_br, center);

    gfx.texture_clear();
    gfx.blend_normal();
    gfx.quads_begin();
    emit_segment_quad(gfx, hx0, hx1, width, col);
    emit_segment_quad(gfx, vy0, vy1, width, col);
    gfx.quads_end();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crosshair_segments_span_full_bounds_and_intersect_at_center() {
        let ((hx0, hx1), (vy0, vy1)) = compute_crosshair_segments(
            Vec2::new(10.0, 20.0),
            Vec2::new(510.0, 320.0),
            Vec2::new(200.0, 140.0),
        );
        assert_eq!(hx0, Vec2::new(10.0, 140.0));
        assert_eq!(hx1, Vec2::new(510.0, 140.0));
        assert_eq!(vy0, Vec2::new(200.0, 20.0));
        assert_eq!(vy1, Vec2::new(200.0, 320.0));
    }
}
