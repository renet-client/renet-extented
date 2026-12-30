//! Custom weapon laser visual effects (`re_laser_glow*`, `re_shotgun_glow*`).

use std::f32::consts::PI;

use renet_game::vmath::{Vec2, distance, mix_f32, normalize};
use renet_graphics::{ColorRgba, FreeformItem, FxShaderId, Graphics, QuadItem, TextureHandle};
use renet_ui::color::{ColorHsla, hsl_to_rgb};

use super::hook_fx::draw_fx_beam;
use super::info_panel::unpack_hsla_color;
use crate::config::ExtentedConfig;

pub const WEAPON_LASER_MODE_CLASSIC: i32 = 0;
pub const WEAPON_LASER_MODE_PRISM: i32 = 1;
pub const WEAPON_LASER_MODE_PULSE: i32 = 2;
pub const WEAPON_LASER_MODE_CRYSTAL: i32 = 3;

pub const DEFAULT_LASER_GLOW_COLOR: u32 = (105 << 16) | (255 << 8) | 145;
pub const DEFAULT_SHOTGUN_GLOW_COLOR: u32 = (22 << 16) | (255 << 8) | 145;

fn blend_col(a: ColorRgba, b: ColorRgba, t: f32) -> ColorRgba {
    ColorRgba::new(
        mix_f32(a.r, b.r, t),
        mix_f32(a.g, b.g, t),
        mix_f32(a.b, b.b, t),
        mix_f32(a.a, b.a, t),
    )
}

fn with_alpha(c: ColorRgba, a: f32) -> ColorRgba {
    ColorRgba::new(c.r, c.g, c.b, a)
}

fn mul_rgb(c: ColorRgba, s: f32) -> ColorRgba {
    ColorRgba::new(c.r * s, c.g * s, c.b * s, c.a)
}

fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> FreeformItem {
    FreeformItem::new(a.x, a.y, b.x, b.y, c.x, c.y, d.x, d.y)
}

/// Renders custom rifle or shotgun laser visuals when enabled; returns `true` if handled.
#[allow(clippy::too_many_arguments)]
pub fn render_custom_weapon_laser(
    gfx: &mut Graphics,
    from: Vec2,
    pos: Vec2,
    outer_color: ColorRgba,
    inner_color: ColorRgba,
    ticks_body: f32,
    ticks_head: f32,
    is_shotgun: bool,
    bounce_delay: f32,
    tick_speed: f32,
    global_time: f32,
    splat_textures: &[TextureHandle; 3],
    cfg: &ExtentedConfig,
) -> bool {
    let (enabled, power, mode, packed_color) = if is_shotgun {
        (
            cfg.shotgun_glow,
            cfg.shotgun_glow_power,
            cfg.shotgun_glow_mode,
            cfg.shotgun_glow_color,
        )
    } else {
        (
            cfg.laser_glow,
            cfg.laser_glow_power,
            cfg.laser_glow_mode,
            cfg.laser_glow_color,
        )
    };
    if enabled == 0 || power <= 0 {
        return false;
    }

    let mode = mode.clamp(0, 3);
    let mut draw_outer = outer_color;
    let mut draw_inner = inner_color;
    if packed_color != 0 {
        let custom = unpack_hsla_color(packed_color, outer_color.a);
        draw_outer = custom;
        let bright = blend_col(custom, ColorRgba::new(1.0, 1.0, 1.0, 1.0), 0.65);
        draw_inner = with_alpha(bright, inner_color.a);
    }
    if mode == WEAPON_LASER_MODE_CRYSTAL {
        let outer_tint = if is_shotgun {
            ColorRgba::new(0.96, 0.82, 0.45, 1.0)
        } else {
            ColorRgba::new(0.65, 0.92, 1.0, 1.0)
        };
        let inner_tint = if is_shotgun {
            ColorRgba::new(1.0, 0.95, 0.70, 1.0)
        } else {
            ColorRgba::new(0.90, 0.98, 1.0, 1.0)
        };
        let crystal_mix = if packed_color != 0 { 0.40 } else { 0.75 };
        draw_outer = with_alpha(blend_col(draw_outer, outer_tint, crystal_mix), outer_color.a);
        draw_inner = with_alpha(blend_col(draw_inner, inner_tint, crystal_mix), inner_color.a);
    }

    let ms = ticks_body * 1000.0 / tick_speed.max(1.0);
    let fade = 1.0 - (ms / bounce_delay.max(0.001)).clamp(0.0, 1.0);

    if cfg.weapon_laser_legacy_fx == 0 && gfx.supports_vulkan_fx() {
        render_vulkan_weapon_laser(
            gfx,
            from,
            pos,
            draw_outer,
            draw_inner,
            fade,
            mode,
            power as f32,
            ticks_head,
            global_time,
        );
        return true;
    }

    render_laser_beam(
        gfx,
        from,
        pos,
        draw_outer,
        draw_inner,
        fade,
        mode,
        power as f32,
        global_time,
    );

    let particle_idx = ((ticks_head as i32).rem_euclid(3)) as usize;
    gfx.texture_set(splat_textures[particle_idx]);
    gfx.quads_begin();
    gfx.quads_set_rotation((ticks_head as i32) as f32);
    gfx.set_color(with_alpha(draw_outer, draw_outer.a * fade));
    gfx.quads_draw(&mut [QuadItem::new(pos.x, pos.y, 24.0, 24.0)]);
    gfx.set_color(with_alpha(draw_inner, draw_inner.a * fade));
    gfx.quads_draw(&mut [QuadItem::new(pos.x, pos.y, 20.0, 20.0)]);
    gfx.quads_end();

    render_laser_rings(gfx, pos, draw_outer, power as f32 * fade, ticks_head, mode);
    render_impact_star(gfx, pos, draw_inner, fade);
    gfx.quads_set_rotation(0.0);
    true
}

#[allow(clippy::too_many_arguments)]
fn render_laser_beam(
    gfx: &mut Graphics,
    from: Vec2,
    pos: Vec2,
    outer_color: ColorRgba,
    inner_color: ColorRgba,
    width_scale: f32,
    mode: i32,
    power: f32,
    global_time: f32,
) {
    let len = distance(pos, from);
    if len <= 0.0 || width_scale <= 0.001 || power <= 0.0 {
        return;
    }
    let dir = normalize(pos - from);
    let normal = Vec2::new(dir.y, -dir.x);
    let norm_power = (power / 50.0).clamp(0.05, 2.0);

    let (glow_col, bloom_col, bloom_alpha, glow_alpha) = match mode {
        WEAPON_LASER_MODE_PULSE => {
            let wave = 0.70 + 0.30 * (global_time * 12.0).sin();
            let bloom = blend_col(outer_color, ColorRgba::new(0.20, 0.90, 1.0, 1.0), 0.70);
            (mul_rgb(inner_color, wave), mul_rgb(bloom, wave), 0.22, 0.75)
        }
        WEAPON_LASER_MODE_CRYSTAL => (
            blend_col(inner_color, ColorRgba::new(0.70, 0.95, 1.0, 1.0), 0.65),
            blend_col(outer_color, ColorRgba::new(0.35, 0.85, 1.0, 1.0), 0.55),
            0.20,
            0.75,
        ),
        WEAPON_LASER_MODE_PRISM => {
            let hue = (global_time * 0.5).rem_euclid(1.0);
            let g = hsl_to_rgb(ColorHsla::new(hue, 1.0, 0.60, 1.0));
            let b = hsl_to_rgb(ColorHsla::new((hue + 0.25).rem_euclid(1.0), 1.0, 0.60, 1.0));
            (g, b, 0.18, 0.72)
        }
        _ => (inner_color, outer_color, 0.18, 0.72),
    };

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    let outer_w = (8.0 + norm_power * 6.0) * width_scale;
    gfx.set_color(with_alpha(bloom_col, bloom_alpha * outer_color.a * width_scale));
    gfx.quads_draw_freeform(&[quad(
        from - normal * outer_w,
        from + normal * outer_w,
        pos - normal * outer_w,
        pos + normal * outer_w,
    )]);

    let main_w = (4.0 + norm_power * 3.0) * width_scale;
    gfx.set_color(with_alpha(glow_col, glow_alpha * inner_color.a * width_scale));
    gfx.quads_draw_freeform(&[quad(
        from - normal * main_w,
        from + normal * main_w,
        pos - normal * main_w,
        pos + normal * main_w,
    )]);

    let core_w = 1.8 * width_scale;
    gfx.set_color(ColorRgba::new(1.0, 1.0, 1.0, 0.95 * inner_color.a * width_scale));
    gfx.quads_draw_freeform(&[quad(
        from - normal * core_w,
        from + normal * core_w,
        pos - normal * core_w,
        pos + normal * core_w,
    )]);

    if mode == WEAPON_LASER_MODE_PULSE {
        draw_pulse_coils(gfx, from, pos, normal, len, width_scale, norm_power, inner_color.a, global_time);
    } else if mode == WEAPON_LASER_MODE_CRYSTAL {
        draw_crystal_nodes(gfx, from, pos, dir, normal, len, width_scale, norm_power, inner_color.a, global_time);
    }

    gfx.quads_end();
    gfx.blend_normal();
}

#[allow(clippy::too_many_arguments)]
fn draw_pulse_coils(
    gfx: &mut Graphics,
    from: Vec2,
    pos: Vec2,
    normal: Vec2,
    len: f32,
    width_scale: f32,
    norm_power: f32,
    inner_alpha: f32,
    global_time: f32,
) {
    let segs = ((len / 6.0) as i32).clamp(20, 80);
    let wave_amp = (3.8 + norm_power * 2.5) * width_scale;
    let coil_w = 1.3 * width_scale;
    gfx.set_color(ColorRgba::new(0.85, 0.98, 1.0, 0.85 * width_scale * inner_alpha));

    for wave in 0..2 {
        let sign = if wave == 0 { 1.0 } else { -1.0 };
        let phase = wave as f32 * PI;
        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let off0 = ((t0 * len / 40.0) * 2.0 * PI - global_time * 14.0 + phase).sin() * wave_amp * sign;
            let off1 = ((t1 * len / 40.0) * 2.0 * PI - global_time * 14.0 + phase).sin() * wave_amp * sign;
            let p0 = Vec2::new(mix_f32(from.x, pos.x, t0), mix_f32(from.y, pos.y, t0)) + normal * off0;
            let p1 = Vec2::new(mix_f32(from.x, pos.x, t1), mix_f32(from.y, pos.y, t1)) + normal * off1;
            gfx.quads_draw_freeform(&[quad(
                p0 - normal * coil_w,
                p0 + normal * coil_w,
                p1 - normal * coil_w,
                p1 + normal * coil_w,
            )]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_crystal_nodes(
    gfx: &mut Graphics,
    from: Vec2,
    pos: Vec2,
    dir: Vec2,
    normal: Vec2,
    len: f32,
    width_scale: f32,
    norm_power: f32,
    inner_alpha: f32,
    global_time: f32,
) {
    let num_nodes = ((len / 45.0) as i32).clamp(3, 10);
    for i in 1..num_nodes {
        let t = i as f32 / num_nodes as f32;
        let node_pos = Vec2::new(mix_f32(from.x, pos.x, t), mix_f32(from.y, pos.y, t));
        let shimmer = 0.65 + 0.35 * (global_time * 9.0 + i as f32 * 1.85).sin();
        let node_r = (3.5 + 2.0 * shimmer) * width_scale * norm_power;
        gfx.set_color(ColorRgba::new(1.0, 1.0, 1.0, 0.90 * width_scale * shimmer * inner_alpha));
        gfx.quads_draw_freeform(&[quad(
            node_pos - dir * (node_r * 1.6),
            node_pos + normal * node_r,
            node_pos - normal * node_r,
            node_pos + dir * (node_r * 1.6),
        )]);
    }
}

fn draw_ring(gfx: &mut Graphics, pos: Vec2, radius: f32, thickness: f32, segments: i32) {
    let step = 2.0 * PI / segments as f32;
    let half_t = thickness * 0.5;
    for i in 0..segments {
        let a0 = i as f32 * step;
        let a1 = (i + 1) as f32 * step;
        let d0 = Vec2::new(a0.cos(), a0.sin());
        let d1 = Vec2::new(a1.cos(), a1.sin());
        gfx.quads_draw_freeform(&[quad(
            pos + d0 * (radius - half_t),
            pos + d0 * (radius + half_t),
            pos + d1 * (radius - half_t),
            pos + d1 * (radius + half_t),
        )]);
    }
}

fn render_laser_rings(
    gfx: &mut Graphics,
    pos: Vec2,
    color: ColorRgba,
    power_scale: f32,
    ticks_head: f32,
    mode: i32,
) {
    let norm_power = (power_scale / 50.0).clamp(0.0, 2.0);
    let base_alpha = (color.a * norm_power.min(1.0)).clamp(0.0, 1.0);
    if base_alpha <= 0.001 {
        return;
    }

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    match mode {
        WEAPON_LASER_MODE_PULSE => {
            let phase = (ticks_head * 0.08).rem_euclid(1.0);
            for ring in 0..3 {
                let rp = (phase + ring as f32 * 0.33).rem_euclid(1.0);
                let r = (3.0 + rp * 20.0) * norm_power;
                gfx.set_color(with_alpha(color, base_alpha * (1.0 - rp) * 0.45));
                draw_ring(gfx, pos, r, 1.3 * norm_power, 32);
            }
        }
        WEAPON_LASER_MODE_CRYSTAL => {
            let shimmer = 0.88 + 0.12 * (ticks_head * 0.35).sin();
            let tint = blend_col(color, ColorRgba::new(0.75, 0.96, 1.0, 1.0), 0.65);
            let radii = [6.0, 13.0, 21.0];
            for (ring, base_r) in radii.iter().enumerate() {
                let r = base_r * norm_power * shimmer;
                let t = (1.2 + ring as f32 * 0.3) * norm_power;
                gfx.set_color(with_alpha(tint, base_alpha * (0.38 / (ring + 1) as f32)));
                draw_ring(gfx, pos, r, t, 8 + ring as i32 * 4);
            }
        }
        WEAPON_LASER_MODE_PRISM => {
            let phase = ticks_head * 0.04;
            let prism_cols = [
                ColorRgba::new(0.70, 0.15, 0.95, 1.0),
                ColorRgba::new(0.15, 0.90, 0.40, 1.0),
                ColorRgba::new(0.10, 0.85, 0.95, 1.0),
                ColorRgba::new(0.95, 0.20, 0.50, 1.0),
            ];
            let radii = [6.0, 12.0, 18.0, 24.0];
            for (ring, base_r) in radii.iter().enumerate() {
                let shift = (phase + ring as f32 * 0.25).rem_euclid(1.0);
                let h = hsl_to_rgb(ColorHsla::new(shift, 1.0, 0.65, 1.0));
                let col = blend_col(prism_cols[ring], h, 0.4);
                let r = base_r * norm_power;
                let t = (1.2 + ring as f32 * 0.2) * norm_power;
                gfx.set_color(with_alpha(col, base_alpha * (0.35 - ring as f32 * 0.06)));
                draw_ring(gfx, pos, r, t, 32);
            }
        }
        _ => {
            let radii = [5.0, 10.0, 16.0, 22.0];
            let alphas = [0.50, 0.32, 0.18, 0.08];
            for ring in 0..4 {
                let r = radii[ring] * norm_power;
                let t = (1.2 + ring as f32 * 0.25) * norm_power;
                gfx.set_color(with_alpha(color, base_alpha * alphas[ring]));
                draw_ring(gfx, pos, r, t, 32);
            }
        }
    }

    gfx.quads_end();
    gfx.blend_normal();
}

fn render_impact_star(gfx: &mut Graphics, pos: Vec2, color: ColorRgba, scale: f32) {
    if scale <= 0.05 {
        return;
    }
    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    let flare_r = 7.0 * scale;
    gfx.set_color(with_alpha(color, 0.40 * scale * color.a));
    let step = 2.0 * PI / 16.0;
    for i in 0..16 {
        let a0 = i as f32 * step;
        let a1 = (i + 1) as f32 * step;
        let p0 = pos + Vec2::new(a0.cos(), a0.sin()) * flare_r;
        let p1 = pos + Vec2::new(a1.cos(), a1.sin()) * flare_r;
        gfx.quads_draw_freeform(&[quad(pos, pos, p0, p1)]);
    }

    let ray_len = 13.0 * scale;
    let ray_half = 0.8 * scale;
    gfx.set_color(ColorRgba::new(1.0, 1.0, 1.0, 0.90 * scale * color.a));
    gfx.quads_draw_freeform(&[
        FreeformItem::new(
            pos.x - ray_len,
            pos.y - ray_half,
            pos.x + ray_len,
            pos.y - ray_half,
            pos.x - ray_len,
            pos.y + ray_half,
            pos.x + ray_len,
            pos.y + ray_half,
        ),
        FreeformItem::new(
            pos.x - ray_half,
            pos.y - ray_len,
            pos.x + ray_half,
            pos.y - ray_len,
            pos.x - ray_half,
            pos.y + ray_len,
            pos.x + ray_half,
            pos.y + ray_len,
        ),
    ]);

    let diag_len = 8.0 * scale;
    let diag_thick = 1.2 * scale;
    let d1 = normalize(Vec2::new(1.0, 1.0));
    let n1 = Vec2::new(d1.y, -d1.x) * diag_thick;
    let d2 = normalize(Vec2::new(-1.0, 1.0));
    let n2 = Vec2::new(d2.y, -d2.x) * diag_thick;
    gfx.set_color(with_alpha(color, 0.65 * scale * color.a));
    gfx.quads_draw_freeform(&[
        quad(
            pos - d1 * diag_len - n1,
            pos - d1 * diag_len + n1,
            pos + d1 * diag_len - n1,
            pos + d1 * diag_len + n1,
        ),
        quad(
            pos - d2 * diag_len - n2,
            pos - d2 * diag_len + n2,
            pos + d2 * diag_len - n2,
            pos + d2 * diag_len + n2,
        ),
    ]);

    gfx.quads_end();
    gfx.blend_normal();
}

#[allow(clippy::too_many_arguments)]
fn render_vulkan_weapon_laser(
    gfx: &mut Graphics,
    from: Vec2,
    pos: Vec2,
    outer_color: ColorRgba,
    inner_color: ColorRgba,
    fade: f32,
    mode: i32,
    power: f32,
    ticks_head: f32,
    global_time: f32,
) {
    if fade <= 0.001 || power <= 0.0 {
        return;
    }
    let norm_power = (power / 50.0).clamp(0.05, 2.0);
    let half_w = (12.0 + norm_power * 7.0) * fade.max(0.25);

    gfx.blend_additive();
    let beam_params = [
        0.0,
        0.0,
        0.0,
        0.0,
        global_time,
        mode as f32,
        norm_power,
        0.0,
        inner_color.r,
        inner_color.g,
        inner_color.b,
        fade,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    draw_fx_beam(
        gfx,
        FxShaderId::WeaponLaser,
        pos,
        from,
        14.0,
        half_w,
        outer_color,
        beam_params,
    );

    let impact_sz = (40.0 + norm_power * 16.0) * fade.max(0.30);
    let impact_params = [
        global_time,
        mode as f32,
        fade,
        0.0,
        inner_color.r,
        inner_color.g,
        inner_color.b,
        ticks_head,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    gfx.draw_fx_quad(
        FxShaderId::WeaponLaser,
        QuadItem::new(pos.x, pos.y, impact_sz, impact_sz),
        0.0,
        outer_color,
        impact_params,
    );
    gfx.blend_normal();
}

#[cfg(test)]
mod tests {
    use super::*;
    use renet_graphics::{Backend, BackendCaps, BackendInit, Command, CommandBuffer, GfxConfig, VideoMode};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct LaserTestBackend {
        vulkan_fx: bool,
        fx_calls: Rc<RefCell<Vec<FxShaderId>>>,
    }

    impl Backend for LaserTestBackend {
        fn init(&mut self, init: &mut BackendInit) -> i32 {
            init.current_width = 1280;
            init.current_height = 720;
            0
        }
        fn shutdown(&mut self) -> i32 { 0 }
        fn texture_memory_usage(&self) -> u64 { 0 }
        fn buffer_memory_usage(&self) -> u64 { 0 }
        fn streamed_memory_usage(&self) -> u64 { 0 }
        fn staging_memory_usage(&self) -> u64 { 0 }
        fn video_modes(&mut self, _: usize, _: f32, _: i32, _: i32, _: i32) -> Vec<VideoMode> { Vec::new() }
        fn current_video_mode(&mut self, _: f32, _: i32, _: i32, _: i32) -> VideoMode { VideoMode::default() }
        fn num_screens(&self) -> i32 { 1 }
        fn screen_name(&self, _: i32) -> String { String::new() }
        fn minimize(&mut self) {}
        fn set_window_params(&mut self, _: i32, _: bool) {}
        fn set_window_screen(&mut self, _: i32, _: bool, _: &mut (i32, i32)) -> bool { false }
        fn update_display_mode(&mut self, _: i32, _: &mut (i32, i32)) -> bool { false }
        fn window_screen(&mut self) -> i32 { 0 }
        fn window_active(&mut self) -> i32 { 1 }
        fn window_open(&mut self) -> i32 { 1 }
        fn set_window_grab(&mut self, _: bool) {}
        fn resize_window(&mut self, _: i32, _: i32, _: i32) -> bool { false }
        fn viewport_size(&mut self) -> (i32, i32) { (1280, 720) }
        fn display_cutout_insets(&mut self) -> (i32, i32) { (0, 0) }
        fn notify_window(&mut self) {}
        fn is_screen_keyboard_shown(&mut self) -> bool { false }
        fn window_destroy_ntf(&mut self, _: u32) {}
        fn window_create_ntf(&mut self, _: u32) {}
        fn run_buffer(&mut self, buffer: &mut CommandBuffer) {
            let mut list = self.fx_calls.borrow_mut();
            for c in &buffer.commands {
                if let Command::RenderFxQuad { shader_id, .. } = c {
                    list.push(*shader_id);
                }
            }
        }
        fn is_idle(&self) -> bool { true }
        fn wait_for_idle(&mut self) {}
        fn caps(&self) -> BackendCaps {
            BackendCaps { vulkan_fx_shaders: self.vulkan_fx, ..BackendCaps::default() }
        }
        fn vendor_string(&self) -> String { String::new() }
        fn version_string(&self) -> String { String::new() }
        fn renderer_string(&self) -> String { String::new() }
        fn fatal_error(&self) -> String { String::new() }
        fn take_warnings(&mut self) -> Option<Vec<String>> { None }
    }

    #[test]
    fn vulkan_laser_emits_shader_quads_while_opengl_uses_fallback() {
        let splat = [TextureHandle::default(); 3];
        let mut cfg = ExtentedConfig::default();
        cfg.laser_glow = 1;
        cfg.laser_glow_power = 80;

        for vulkan_fx in [false, true] {
            let fx = Rc::new(RefCell::new(Vec::new()));
            let mut gfx = Graphics::new(
                GfxConfig::default(),
                Box::new(LaserTestBackend { vulkan_fx, fx_calls: Rc::clone(&fx) }),
                None,
            );
            assert_eq!(gfx.init(), 0);
            gfx.swap();
            fx.borrow_mut().clear();

            let handled = render_custom_weapon_laser(
                &mut gfx,
                Vec2::new(10.0, 20.0),
                Vec2::new(210.0, 20.0),
                ColorRgba::new(0.2, 1.0, 0.5, 1.0),
                ColorRgba::new(0.8, 1.0, 0.9, 1.0),
                1.0,
                1.0,
                false,
                800.0,
                50.0,
                1.0,
                &splat,
                &cfg,
            );
            gfx.swap();
            assert!(handled);
            assert_eq!(!fx.borrow().is_empty(), vulkan_fx);
        }
    }
}
