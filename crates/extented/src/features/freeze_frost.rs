//! Minecraft-style freeze frost screen vignette, edge snowflakes, early thaw burst, and freeze FOV zoom.

use std::f32::consts::TAU;

use renet_game::vmath::{Vec2, mix_f32};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};

use super::vector_fx::{draw_vector_snowflake, emit_polygon_ring, hash01};
use crate::config::ExtentedConfig;

const EARLY_THAW_MIN_TICKS: i32 = 12;
const NATURAL_THAW_RATE: f32 = 1.25;
const FAST_THAW_RATE: f32 = 3.0;
const DEAD_RESET_RATE: f32 = 5.5;
const BUILD_BASE_RATE: f32 = 0.52;
const THAW_FLASH_DECAY: f32 = 2.6;
const EDGE_SNOWFLAKES_COUNT: usize = 16;

/// Tracks screen frost buildup, natural vs early player-assisted thaw, and camera FOV scaling.
#[derive(Clone, Copy, Debug)]
pub struct FreezeFrostState {
    observed_client_id: i32,
    was_frozen: bool,
    was_alive: bool,
    last_remaining_ticks: i32,
    pub frost_level: f32,
    pub thaw_flash: f32,
    pub fast_thaw: bool,
}

impl Default for FreezeFrostState {
    fn default() -> Self {
        Self {
            observed_client_id: -1,
            was_frozen: false,
            was_alive: false,
            last_remaining_ticks: 0,
            frost_level: 0.0,
            thaw_flash: 0.0,
            fast_thaw: false,
        }
    }
}

impl FreezeFrostState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(
        &mut self,
        dt_s: f32,
        cfg: &ExtentedConfig,
        client_id: i32,
        alive: bool,
        frozen: bool,
        remaining_ticks: i32,
    ) {
        if cfg.freeze_frost == 0 || client_id < 0 {
            self.reset();
            return;
        }
        if client_id != self.observed_client_id {
            self.reset();
            self.observed_client_id = client_id;
        }

        let dt = dt_s.clamp(0.0, 0.1);
        let speed_mul = cfg.freeze_frost_speed.clamp(25, 250) as f32 / 100.0;

        if self.was_frozen && !frozen && alive && self.last_remaining_ticks > EARLY_THAW_MIN_TICKS {
            self.thaw_flash = (0.45 + 0.55 * self.frost_level).min(1.0);
            self.fast_thaw = true;
        }

        if frozen && alive {
            self.fast_thaw = false;
            self.frost_level = (self.frost_level + dt * BUILD_BASE_RATE * speed_mul).min(1.0);
        } else if !alive && !frozen {
            self.fast_thaw = false;
            self.frost_level = (self.frost_level - dt * DEAD_RESET_RATE).max(0.0);
            self.thaw_flash = (self.thaw_flash - dt * DEAD_RESET_RATE).max(0.0);
        } else {
            let decay = if self.fast_thaw {
                FAST_THAW_RATE
            } else {
                NATURAL_THAW_RATE
            };
            self.frost_level = (self.frost_level - dt * decay).max(0.0);
            if self.frost_level <= 0.001 {
                self.fast_thaw = false;
            }
        }

        self.thaw_flash = (self.thaw_flash - dt * THAW_FLASH_DECAY).max(0.0);
        self.was_frozen = frozen;
        self.was_alive = alive;
        self.last_remaining_ticks = if frozen { remaining_ticks.max(0) } else { 0 };
    }
}

/// Applies temporary zoom-in FOV scaling from freeze frost without mutating base camera zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreezeFovZoom {
    applied_factor: f32,
    clipped_base: Option<f32>,
}

impl Default for FreezeFovZoom {
    fn default() -> Self {
        Self {
            applied_factor: 1.0,
            clipped_base: None,
        }
    }
}

impl FreezeFovZoom {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn active(&self) -> bool {
        (self.applied_factor - 1.0).abs() > f32::EPSILON || self.clipped_base.is_some()
    }

    pub fn base_zoom(&self, effective_zoom: f32) -> f32 {
        if let Some(base) = self.clipped_base {
            base
        } else if self.applied_factor > 0.0 {
            effective_zoom / self.applied_factor
        } else {
            effective_zoom
        }
    }

    pub fn remove(&mut self, effective_zoom: f32) -> f32 {
        let base = if self.active() {
            self.base_zoom(effective_zoom)
        } else {
            effective_zoom
        };
        self.applied_factor = 1.0;
        self.clipped_base = None;
        base
    }

    pub fn apply(
        &mut self,
        base_zoom: f32,
        frost_level: f32,
        fov_pct: i32,
        can_apply: bool,
    ) -> f32 {
        self.applied_factor = 1.0;
        self.clipped_base = None;
        let max_zoom_in = fov_pct.clamp(0, 40) as f32 / 100.0;
        if !can_apply || frost_level <= 0.001 || max_zoom_in <= 0.001 {
            return base_zoom;
        }

        let curve = frost_level.clamp(0.0, 1.0).powf(0.85);
        let factor = mix_f32(1.0, 1.0 - max_zoom_in, curve).clamp(0.55, 1.0);
        if base_zoom.is_finite() && base_zoom > 0.0 {
            let scaled = (base_zoom * factor).max(0.01);
            if (scaled - 0.01).abs() < f32::EPSILON && base_zoom * factor <= 0.01 {
                self.clipped_base = Some(base_zoom);
                return 0.01;
            }
            self.applied_factor = factor;
            return scaled;
        }
        base_zoom
    }
}

/// Renders the freeze frost vignette overlay across the viewport (`Vulkan` procedural shader or `OpenGL` fallback).
pub fn render_freeze_frost_overlay(
    gfx: &mut Graphics,
    state: &FreezeFrostState,
    cfg: &ExtentedConfig,
    screen_w: f32,
    screen_h: f32,
    time_s: f32,
) {
    if cfg.freeze_frost == 0 || screen_w <= 16.0 || screen_h <= 16.0 {
        return;
    }
    if state.frost_level <= 0.002 && state.thaw_flash <= 0.002 {
        return;
    }

    let intensity = cfg.freeze_frost_intensity.clamp(20, 100) as f32 / 100.0;
    let show_flakes = cfg.freeze_frost_snowflakes != 0;

    if gfx.supports_fx_shaders() {
        gfx.blend_normal();
        let params = [
            state.frost_level,
            state.thaw_flash,
            time_s,
            screen_w / screen_h.max(1.0),
            if show_flakes { 1.0 } else { 0.0 },
            intensity,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        gfx.draw_fx_quad_tl(
            FxShaderId::FrostOverlay,
            QuadItem::new(0.0, 0.0, screen_w, screen_h),
            renet_graphics::Vec2::new(0.0, 0.0),
            renet_graphics::Vec2::new(1.0, 1.0),
            0.0,
            ColorRgba::new(0.62, 0.89, 1.0, 1.0),
            params,
        );
        gfx.blend_normal();
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
        return;
    }

    render_opengl_frost_fallback(
        gfx,
        state.frost_level,
        state.thaw_flash,
        intensity,
        show_flakes,
        screen_w,
        screen_h,
        time_s,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_opengl_frost_fallback(
    gfx: &mut Graphics,
    frost: f32,
    thaw_flash: f32,
    intensity: f32,
    show_flakes: bool,
    w: f32,
    h: f32,
    time_s: f32,
) {
    gfx.texture_clear();
    gfx.blend_normal();
    gfx.quads_begin();

    let depth_x = w * (0.02 + 0.13 * frost);
    let depth_y = h * (0.02 + 0.13 * frost);
    let layers = 5usize;
    for step in 0..layers {
        let u0 = step as f32 / layers as f32;
        let u1 = (step + 1) as f32 / layers as f32;
        let band_alpha = (1.0 - u0).powf(2.4) * (if step == 0 { 0.34 } else { 0.18 }) * frost * intensity;
        let col = ColorRgba::new(0.55, 0.87, 1.0, band_alpha);
        gfx.set_color(col);

        let lx = depth_x * u0;
        let lw = depth_x * (u1 - u0);
        let ty = depth_y * u0;
        let th = depth_y * (u1 - u0);
        gfx.quads_draw_tl(&[
            QuadItem::new(lx, 0.0, lw, h),
            QuadItem::new(w - lx - lw, 0.0, lw, h),
            QuadItem::new(0.0, ty, w, th),
            QuadItem::new(0.0, h - ty - th, w, th),
        ]);
    }

    if show_flakes && frost > 0.05 {
        for i in 0..EDGE_SNOWFLAKES_COUNT {
            let s = i as u32 + 17;
            let edge = i % 4;
            let t = hash01(s * 13);
            let inset = (0.012 + 0.042 * hash01(s * 29)) * frost;
            let pos = match edge {
                0 => Vec2::new(w * inset, h * mix_f32(0.06, 0.94, t)),
                1 => Vec2::new(w * (1.0 - inset), h * mix_f32(0.06, 0.94, t)),
                2 => Vec2::new(w * mix_f32(0.06, 0.94, t), h * inset),
                _ => Vec2::new(w * mix_f32(0.06, 0.94, t), h * (1.0 - inset)),
            };
            let r = mix_f32(3.2, 5.8, hash01(s * 41)) * (0.75 + 0.25 * frost);
            let rot = hash01(s * 53) * TAU;
            let a = (0.42 + 0.32 * hash01(s * 83)) * frost * intensity;
            draw_vector_snowflake(
                gfx,
                pos,
                r,
                rot,
                0.70,
                ColorRgba::new(0.50, 0.85, 1.0, a * 0.42),
                ColorRgba::new(0.92, 0.98, 1.0, a),
            );
        }
    }

    if thaw_flash > 0.01 {
        let r = (1.0 - thaw_flash) * h * 0.72;
        emit_polygon_ring(
            gfx,
            Vec2::new(w * 0.5, h * 0.5),
            (r - 4.0).max(0.5),
            r + 2.0,
            28,
            time_s,
            ColorRgba::new(0.75, 0.95, 1.0, 0.42 * thaw_flash),
        );
    }

    gfx.quads_end();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freeze_frost_builds_up_and_distinguishes_natural_vs_early_thaw() {
        let mut st = FreezeFrostState::default();
        let cfg = ExtentedConfig {
            freeze_frost: 1,
            freeze_frost_speed: 100,
            ..ExtentedConfig::default()
        };

        for _ in 0..30 {
            st.update(0.05, &cfg, 0, true, true, 120);
        }
        assert!(st.frost_level > 0.65);
        assert_eq!(st.thaw_flash, 0.0);

        // Early unfreeze with >12 ticks remaining triggers fast shatter thaw
        st.update(0.016, &cfg, 0, true, false, 0);
        assert!(st.thaw_flash > 0.4);
        assert!(st.fast_thaw);

        // Rapidly fades down compared to natural thaw
        for _ in 0..10 {
            st.update(0.05, &cfg, 0, true, false, 0);
        }
        assert_eq!(st.frost_level, 0.0);

        // Rebuild and expire naturally with few remaining ticks -> gentle fade without thaw flash
        for _ in 0..30 {
            st.update(0.05, &cfg, 0, true, true, 2);
        }
        st.update(0.016, &cfg, 0, true, false, 0);
        assert_eq!(st.thaw_flash, 0.0);
        assert!(!st.fast_thaw);
        assert!(st.frost_level > 0.4);
    }

    #[test]
    fn freeze_fov_zooms_in_and_restores_exact_base_zoom() {
        let mut fov = FreezeFovZoom::default();
        let base = 1.4f32;
        let scaled = fov.apply(base, 0.8, 20, true);
        assert!(scaled < base);
        let recovered = fov.remove(scaled);
        assert!((recovered - base).abs() < 1e-5);
        assert!(!fov.active());
    }
}
