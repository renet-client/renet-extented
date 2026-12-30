//! Freeze countdown (`0.00` s) display under freeze bars and landing safety
//! classification (`re_freeze_timer*`).

use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, Graphics};
use renet_map::collision::Collision;
use renet_map::mapitems::{
    TILE_DEATH, TILE_DFREEZE, TILE_FREEZE, TILE_NOHOOK, TILE_NOLASER, TILE_SOLID,
    TILE_TELECHECKINEVIL, TILE_TELEINEVIL,
};
use renet_text::{DEFAULT_TEXT_OUTLINE_COLOR, FontPreset, TextRender};

use super::info_panel::unpack_hsla_color;
use crate::config::ExtentedConfig;

const TEE_SIZE: f32 = 28.0;
const HALF_TEE: f32 = TEE_SIZE * 0.5;
const MAX_SIM_TICKS: i32 = 600;
const MAX_CLEARANCE_SCAN_TILES: i32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreezeLandingSafety {
    Safe,
    Caution,
    Danger,
}

fn is_solid_tile(tile: i32) -> bool {
    matches!(tile, TILE_SOLID | TILE_NOLASER | TILE_NOHOOK)
}

fn is_hazard_tile(tile: i32) -> bool {
    matches!(
        tile,
        TILE_DEATH | TILE_FREEZE | TILE_DFREEZE | TILE_TELEINEVIL | TILE_TELECHECKINEVIL
    )
}

fn hazard_at_point(collision: &Collision, p: Vec2) -> bool {
    let w = collision.width();
    let h = collision.height();
    if w <= 0 || h <= 0 || !p.x.is_finite() || !p.y.is_finite() {
        return false;
    }
    let nx = (p.x / 32.0).floor() as i32;
    let ny = (p.y / 32.0).floor() as i32;
    if nx < 0 || nx >= w || ny < 0 || ny >= h {
        return ny >= h;
    }
    let idx = ny * w + nx;
    let game = collision.get_index(nx, ny);
    let front = collision.get_front_index(nx, ny);
    is_hazard_tile(game)
        || is_hazard_tile(front)
        || collision.is_evil_teleport(idx) != 0
        || collision.is_check_evil_teleport(idx)
}

fn box_hits_hazard(collision: &Collision, pos: Vec2) -> bool {
    let r = HALF_TEE - 1.0;
    let pts = [
        pos,
        Vec2::new(pos.x - r, pos.y - r),
        Vec2::new(pos.x + r, pos.y - r),
        Vec2::new(pos.x - r, pos.y + r),
        Vec2::new(pos.x + r, pos.y + r),
    ];
    pts.into_iter().any(|p| hazard_at_point(collision, p))
}

#[derive(Clone, Copy, Debug)]
struct DownwardScan {
    clearance_tiles: f32,
    safe_solid_floor: bool,
}

fn scan_column_below(
    height: i32,
    pos_y: f32,
    mut inspect: impl FnMut(i32) -> (i32, i32, bool),
) -> DownwardScan {
    if height <= 0 {
        return DownwardScan {
            clearance_tiles: MAX_CLEARANCE_SCAN_TILES as f32,
            safe_solid_floor: false,
        };
    }
    let foot_y = pos_y + HALF_TEE;
    let start_ny = (foot_y / 32.0).floor() as i32;
    let max_ny = (start_ny + MAX_CLEARANCE_SCAN_TILES).min(height - 1);
    for ny in start_ny.max(0)..=max_ny {
        let (game, front, evil_tele) = inspect(ny);
        if evil_tele || is_hazard_tile(game) || is_hazard_tile(front) {
            let tile_top = ny as f32 * 32.0;
            let dist_px = (tile_top - foot_y).max(0.0);
            return DownwardScan {
                clearance_tiles: dist_px / 32.0,
                safe_solid_floor: false,
            };
        }
        if is_solid_tile(game) {
            let tile_top = ny as f32 * 32.0;
            let dist_px = (tile_top - foot_y).max(0.0);
            return DownwardScan {
                clearance_tiles: dist_px / 32.0,
                safe_solid_floor: true,
            };
        }
    }
    DownwardScan {
        clearance_tiles: MAX_CLEARANCE_SCAN_TILES as f32,
        safe_solid_floor: false,
    }
}

/// Classifies freeze landing safety given whether freefall already hit a hazard,
/// downward clearance above floor/hazard in tiles, and whether a safe floor lies below.
pub fn classify_freeze_outcome(
    hit_hazard_during_fall: bool,
    clearance_tiles: f32,
    safe_solid_floor: bool,
    green_tiles: i32,
    orange_tiles: i32,
    safe_surface_is_green: bool,
) -> FreezeLandingSafety {
    if hit_hazard_during_fall {
        return FreezeLandingSafety::Danger;
    }
    if safe_surface_is_green && safe_solid_floor {
        return FreezeLandingSafety::Safe;
    }
    let green_min = green_tiles.max(0) as f32;
    let orange_min = orange_tiles.max(0).min(green_tiles.max(0)) as f32;
    if clearance_tiles >= green_min {
        FreezeLandingSafety::Safe
    } else if clearance_tiles >= orange_min {
        FreezeLandingSafety::Caution
    } else {
        FreezeLandingSafety::Danger
    }
}

/// Simulates releasing the frozen tee now over `remaining_ticks` and evaluates landing safety.
pub fn evaluate_freeze_landing_safety(
    collision: &Collision,
    start_pos: Vec2,
    start_vel: Vec2,
    remaining_ticks: i32,
    gravity: f32,
    air_friction: f32,
    green_tiles: i32,
    orange_tiles: i32,
    safe_surface_is_green: bool,
) -> FreezeLandingSafety {
    let mut pos = start_pos;
    let mut vel = start_vel;
    let sim_ticks = remaining_ticks.clamp(0, MAX_SIM_TICKS);

    let mut hit_hazard = false;
    for t in 0..sim_ticks {
        vel.y += gravity;
        vel.x *= air_friction;
        let mut grounded = false;
        collision.move_box(
            &mut pos,
            &mut vel,
            Vec2::new(TEE_SIZE, TEE_SIZE),
            Vec2::new(0.0, 0.0),
            Some(&mut grounded),
        );
        if (t > 0 || remaining_ticks <= 2) && box_hits_hazard(collision, pos) {
            hit_hazard = true;
            break;
        }
    }

    if !hit_hazard && box_hits_hazard(collision, pos) {
        hit_hazard = true;
    }

    if hit_hazard {
        return FreezeLandingSafety::Danger;
    }

    let w = collision.width();
    let h = collision.height();
    let nx_center = (pos.x / 32.0).floor() as i32;
    let mut min_clearance = MAX_CLEARANCE_SCAN_TILES as f32;
    let mut all_safe_solid = true;

    for dx in [-10.0, 0.0, 10.0] {
        let nx = ((pos.x + dx) / 32.0).floor() as i32;
        let nx_clamped = if w > 0 { nx.clamp(0, w - 1) } else { nx_center };
        let scan = scan_column_below(h, pos.y, |ny| {
            let idx = ny * w + nx_clamped;
            let evil_tele =
                collision.is_evil_teleport(idx) != 0 || collision.is_check_evil_teleport(idx);
            (
                collision.get_index(nx_clamped, ny),
                collision.get_front_index(nx_clamped, ny),
                evil_tele,
            )
        });
        min_clearance = min_clearance.min(scan.clearance_tiles);
        all_safe_solid &= scan.safe_solid_floor;
    }

    classify_freeze_outcome(
        false,
        min_clearance,
        all_safe_solid,
        green_tiles,
        orange_tiles,
        safe_surface_is_green,
    )
}

/// Formats remaining freeze ticks in `0.00` seconds.
pub fn format_freeze_seconds(remaining_ticks: i32, tick_speed: i32) -> String {
    let secs = remaining_ticks.max(0) as f32 / tick_speed.max(1) as f32;
    format!("{secs:.2}")
}

/// Resolves the text color for the freeze countdown timer.
pub fn freeze_timer_color(
    cfg: &ExtentedConfig,
    safety: Option<FreezeLandingSafety>,
    alpha: f32,
) -> ColorRgba {
    if cfg.freeze_timer_colorize == 0 {
        return ColorRgba::new(1.0, 1.0, 1.0, alpha);
    }
    match safety {
        Some(FreezeLandingSafety::Safe) => unpack_hsla_color(cfg.freeze_timer_safe_color, alpha),
        Some(FreezeLandingSafety::Caution) => unpack_hsla_color(cfg.freeze_timer_warn_color, alpha),
        Some(FreezeLandingSafety::Danger) => unpack_hsla_color(cfg.freeze_timer_danger_color, alpha),
        None => ColorRgba::new(1.0, 1.0, 1.0, alpha),
    }
}

/// Draws the `0.00` freeze timer centered below the freeze bar.
pub fn render_freeze_timer_text(
    gfx: &mut Graphics,
    text: &mut TextRender,
    cfg: &ExtentedConfig,
    bar_x: f32,
    bar_y: f32,
    bar_w: f32,
    bar_h: f32,
    remaining_ticks: i32,
    tick_speed: i32,
    safety: Option<FreezeLandingSafety>,
    alpha: f32,
) {
    if cfg.freeze_timer == 0 || alpha <= 0.005 || remaining_ticks <= 0 {
        return;
    }
    let label = format_freeze_seconds(remaining_ticks, tick_speed);
    let font_size = cfg.freeze_timer_size.clamp(7, 22) as f32;
    text.set_font_preset(FontPreset::DefaultFont);
    let text_w = text.text_width(gfx, font_size, &label, None, -1.0, 0);
    let x = bar_x + (bar_w - text_w) * 0.5;
    let y = bar_y + bar_h + 1.0;

    let color = freeze_timer_color(cfg, safety, alpha);
    text.set_text_color(color);
    text.set_text_outline_color(ColorRgba::new(0.0, 0.0, 0.0, 0.65 * alpha));
    text.text(gfx, x, y, font_size, &label, -1.0);
    text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 1.0));
    text.set_text_outline_color(DEFAULT_TEXT_OUTLINE_COLOR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_seconds_to_two_decimals() {
        assert_eq!(format_freeze_seconds(50, 50), "1.00");
        assert_eq!(format_freeze_seconds(62, 50), "1.24");
        assert_eq!(format_freeze_seconds(0, 50), "0.00");
    }

    #[test]
    fn classifies_safe_caution_and_danger_outcomes() {
        assert_eq!(
            classify_freeze_outcome(true, 10.0, true, 3, 1, true),
            FreezeLandingSafety::Danger
        );
        assert_eq!(
            classify_freeze_outcome(false, 0.2, true, 3, 1, true),
            FreezeLandingSafety::Safe
        );
        assert_eq!(
            classify_freeze_outcome(false, 3.0, false, 3, 1, true),
            FreezeLandingSafety::Safe
        );
        assert_eq!(
            classify_freeze_outcome(false, 1.5, false, 3, 1, true),
            FreezeLandingSafety::Caution
        );
        assert_eq!(
            classify_freeze_outcome(false, 0.5, false, 3, 1, true),
            FreezeLandingSafety::Danger
        );
        // when safe_surface_is_green is disabled, solid floor < orange_tiles becomes danger
        assert_eq!(
            classify_freeze_outcome(false, 0.5, true, 3, 1, false),
            FreezeLandingSafety::Danger
        );
    }

    #[test]
    fn column_scan_reports_exact_clearance_above_solid_or_freeze() {
        let tiles_freeze = [0, 0, TILE_FREEZE, TILE_SOLID];
        let s = scan_column_below(4, 18.0, |ny| (tiles_freeze[ny as usize], 0, false));
        assert!(!s.safe_solid_floor);
        // foot_y = 18 + 14 = 32 (top of tile 1); freeze starts at tile 2 (y=64) => 32px = 1 tile
        assert!((s.clearance_tiles - 1.0).abs() < 1e-4);

        let tiles_solid = [0, 0, 0, TILE_SOLID];
        let s2 = scan_column_below(4, 18.0, |ny| (tiles_solid[ny as usize], 0, false));
        assert!(s2.safe_solid_floor);
        assert!((s2.clearance_tiles - 2.0).abs() < 1e-4);
    }
}
