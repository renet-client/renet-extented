//! Luminous hook chain and hook-head glow rendering.

use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, FxShaderId, Graphics};

use super::hook_fx::draw_fx_beam;
use super::info_panel::unpack_hsla_color;
use super::tee_tail::{TEE_TAIL_COLOR_RGB, TEE_TAIL_COLOR_SPEED, TEE_TAIL_COLOR_TEE};
use super::vector_fx::emit_segment_quad;
use crate::config::ExtentedConfig;

pub const DEFAULT_HOOK_GLOW_COLOR: i32 = 0x99_FF_C8_u32 as i32;
pub const HOOK_GLOW_TARGET_OWN: i32 = 0;
pub const HOOK_GLOW_TARGET_ALL: i32 = 1;

/// Resolves hook glow color matching tee-tail color modes (`Solid`, `Tee`, `RGB`, `Speed`).
pub fn resolve_hook_glow_color(
    cfg: &ExtentedConfig,
    tee_color: ColorRgba,
    speed: f32,
    now_s: f64,
) -> ColorRgba {
    match cfg.hook_glow_color_mode {
        TEE_TAIL_COLOR_TEE => tee_color,
        TEE_TAIL_COLOR_RGB => {
            let speed_hz = cfg.hook_glow_rainbow_speed.clamp(1, 200) as f32 / 100.0;
            let hue = ((now_s as f32 * speed_hz * 0.45) % 1.0 + 1.0) % 1.0;
            renet_ui::color::hsl_to_rgb(renet_ui::color::ColorHsla::new(hue, 0.9, 0.55, 1.0))
        }
        TEE_TAIL_COLOR_SPEED => {
            let t = (speed / 28.0).clamp(0.0, 1.0);
            let hue = (0.62 - t * 0.58 + 1.0) % 1.0;
            renet_ui::color::hsl_to_rgb(renet_ui::color::ColorHsla::new(hue, 0.92, 0.55, 1.0))
        }
        _ => unpack_hsla_color(cfg.hook_glow_color, 1.0),
    }
}

/// Returns whether hook glow should render for `client_id`.
pub fn should_render_hook_glow(
    cfg: &ExtentedConfig,
    client_id: i32,
    local_ids: [i32; 2],
    spec_active: bool,
    spec_id: i32,
) -> bool {
    if cfg.hook_glow == 0 {
        return false;
    }
    if cfg.hook_glow_target == HOOK_GLOW_TARGET_ALL {
        return true;
    }
    if spec_active && spec_id >= 0 {
        return client_id == spec_id;
    }
    client_id == local_ids[0] || client_id == local_ids[1]
}

/// Renders soft layered additive glow along a hook chain without tip circle blobs.
pub fn render_hook_glow_chain(
    gfx: &mut Graphics,
    chain_start: Vec2,
    hook_pos: Vec2,
    color: ColorRgba,
    thickness: f32,
    intensity: f32,
    alpha: f32,
) {
    render_hook_glow_chain_with_mode(
        gfx,
        chain_start,
        hook_pos,
        color,
        thickness,
        intensity,
        alpha,
        false,
    );
}

/// Renders soft layered additive glow along a hook chain with optional legacy fallback.
#[allow(clippy::too_many_arguments)]
pub fn render_hook_glow_chain_with_mode(
    gfx: &mut Graphics,
    chain_start: Vec2,
    hook_pos: Vec2,
    color: ColorRgba,
    thickness: f32,
    intensity: f32,
    alpha: f32,
    legacy_fx: bool,
) {
    if alpha <= 0.01 || intensity <= 0.01 {
        return;
    }
    let dir = hook_pos - chain_start;
    let dist_sq = dir.x * dir.x + dir.y * dir.y;
    if dist_sq <= 1.0 {
        return;
    }
    if gfx.supports_vulkan_fx() && !legacy_fx {
        gfx.blend_additive();
        let half_w = (thickness * 2.6).max(8.0);
        let pad = (thickness * 1.8).max(8.0);
        let phase = (hook_pos.x + hook_pos.y) * 0.02;
        let params = [
            0.0,
            0.0,
            0.0,
            0.0,
            thickness.max(1.5),
            intensity.clamp(0.1, 2.5),
            phase,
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
        draw_fx_beam(
            gfx,
            FxShaderId::HookGlow,
            hook_pos,
            chain_start,
            pad,
            half_w,
            ColorRgba::new(color.r, color.g, color.b, alpha.clamp(0.0, 1.0)),
            params,
        );
        gfx.blend_normal();
        return;
    }
    let a = alpha * intensity;
    let outer_w = thickness * 2.1;
    let inner_w = thickness * 0.9;

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();
    emit_segment_quad(
        gfx,
        chain_start,
        hook_pos,
        outer_w,
        ColorRgba::new(color.r, color.g, color.b, (a * 0.18).min(0.65)),
    );
    emit_segment_quad(
        gfx,
        chain_start,
        hook_pos,
        inner_w,
        ColorRgba::new(
            (color.r * 0.75 + 0.25).min(1.0),
            (color.g * 0.75 + 0.25).min(1.0),
            (color.b * 0.75 + 0.25).min(1.0),
            (a * 0.42).min(0.85),
        ),
    );
    gfx.quads_end();
    gfx.blend_normal();
}

#[cfg(test)]
mod tests {
    use super::*;
    use renet_graphics::{Backend, BackendCaps, BackendInit, Command, CommandBuffer, GfxConfig, VideoMode};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct GlowTestBackend {
        vulkan_fx: bool,
        fx_calls: Rc<RefCell<Vec<FxShaderId>>>,
    }

    impl Backend for GlowTestBackend {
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
    fn own_hook_target_filters_correctly() {
        let mut cfg = ExtentedConfig::default();
        cfg.hook_glow = 1;
        cfg.hook_glow_target = HOOK_GLOW_TARGET_OWN;
        assert!(should_render_hook_glow(&cfg, 2, [2, -1], false, -1));
        assert!(!should_render_hook_glow(&cfg, 5, [2, -1], false, -1));
        assert!(should_render_hook_glow(&cfg, 7, [2, -1], true, 7));

        cfg.hook_glow_target = HOOK_GLOW_TARGET_ALL;
        assert!(should_render_hook_glow(&cfg, 5, [2, -1], false, -1));
    }

    #[test]
    fn resolve_hook_color_modes_work() {
        let mut cfg = ExtentedConfig::default();
        let tee = ColorRgba::new(0.2, 0.8, 0.4, 1.0);
        cfg.hook_glow_color_mode = TEE_TAIL_COLOR_TEE;
        assert_eq!(resolve_hook_glow_color(&cfg, tee, 0.0, 1.0), tee);

        cfg.hook_glow_color_mode = crate::TEE_TAIL_COLOR_SOLID;
        let solid = resolve_hook_glow_color(&cfg, tee, 0.0, 1.0);
        assert!(solid.a > 0.9);
    }

    #[test]
    fn hook_glow_uses_vulkan_fx_shader_and_falls_back_on_opengl() {
        for vulkan_fx in [false, true] {
            let fx = Rc::new(RefCell::new(Vec::new()));
            let mut gfx = Graphics::new(
                GfxConfig::default(),
                Box::new(GlowTestBackend { vulkan_fx, fx_calls: Rc::clone(&fx) }),
                None,
            );
            assert_eq!(gfx.init(), 0);
            gfx.swap();
            fx.borrow_mut().clear();

            render_hook_glow_chain(
                &mut gfx,
                Vec2::new(0.0, 0.0),
                Vec2::new(150.0, 20.0),
                ColorRgba::new(0.2, 0.9, 1.0, 1.0),
                4.0,
                0.8,
                1.0,
            );
            gfx.swap();
            if vulkan_fx {
                assert_eq!(*fx.borrow(), vec![FxShaderId::HookGlow]);
            } else {
                assert!(fx.borrow().is_empty());
            }
        }
    }
}
