//! Vulkan-only procedural shader hook effects (Whirlwind, Magic, Rainbow, Lightning) and tee grab tether animations.

pub mod magic;
pub mod styles;
pub mod tether;
pub mod textures;

use renet_game::vmath::{Vec2, clamp_f32, distance, length, mix_f32};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};

use crate::config::ExtentedConfig;
use magic::MagicHookFx;
use styles::StyledHookFx;
use tether::HookTeeGrabFx;
pub use textures::HookMaskTextures;

pub const HOOK_STYLE_OFF: i32 = 0;
pub const HOOK_STYLE_WHIRLWIND: i32 = 1;
pub const HOOK_STYLE_MAGIC: i32 = 2;
pub const HOOK_STYLE_RAINBOW: i32 = 3;
pub const HOOK_STYLE_LIGHTNING: i32 = 4;

pub const HOOK_TARGET_OWN: i32 = 0;
pub const HOOK_TARGET_ALL: i32 = 1;

pub const DEFAULT_HOOK_WIND_COLOR: u32 = 8_343_024;
pub const DEFAULT_HOOK_MAGIC_COLOR: u32 = 12_896_411;
pub const DEFAULT_HOOK_BOLT_COLOR: u32 = 9_240_520;

pub const MAX_CLIENTS: usize = renet_protocol::system::MAX_CLIENTS as usize;
const RELEASE_DEBOUNCE_S: f32 = 0.06;
const FADE_TIME_S: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HookGripEvent {
    Grab,
    Charged,
    Release,
}

#[derive(Clone, Copy)]
pub struct HookGrip {
    pub holding: bool,
    pub released: bool,
    pub fully_charged: bool,
    pub pos: Vec2,
    pub dir: Vec2,
    pub tee_pos: Vec2,
    pub tee_distance: f32,
    pub charge: f32,
    pub hold_time: f32,
    pub fade: f32,
    pub release_time: f32,
    pub alpha: f32,
}

impl Default for HookGrip {
    fn default() -> Self {
        Self {
            holding: false,
            released: true,
            fully_charged: false,
            pos: Vec2::new(0.0, 0.0),
            dir: Vec2::new(0.0, 1.0),
            tee_pos: Vec2::new(0.0, 0.0),
            tee_distance: 1000.0,
            charge: 0.0,
            hold_time: 0.0,
            fade: 0.0,
            release_time: 0.0,
            alpha: 1.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct HookClientSample {
    pub active: bool,
    pub is_own: bool,
    pub gripping_world: bool,
    pub hooked_player: i32,
    pub tee_pos: Vec2,
    pub hook_pos: Vec2,
    pub alpha: f32,
}

impl Default for HookClientSample {
    fn default() -> Self {
        Self {
            active: false,
            is_own: false,
            gripping_world: false,
            hooked_player: -1,
            tee_pos: Vec2::new(0.0, 0.0),
            hook_pos: Vec2::new(0.0, 0.0),
            alpha: 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Spark {
    pos: Vec2,
    vel: Vec2,
    drag: f32,
    gravity: f32,
    stretch: f32,
    life: f32,
    life_span: f32,
    start_size: f32,
    end_size: f32,
    start_alpha: f32,
    end_alpha: f32,
    color: ColorRgba,
    end_color: Option<ColorRgba>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BurstStyle {
    Magic = 0,
    Wind = 1,
    Rainbow = 2,
    Lightning = 3,
    Tether = 4,
}

#[derive(Clone, Copy)]
struct BurstFx {
    pos: Vec2,
    life: f32,
    life_span: f32,
    start_r: f32,
    end_r: f32,
    alpha: f32,
    color: ColorRgba,
    style: BurstStyle,
    rot: f32,
    spin_rate: f32,
    seed: u32,
}

#[derive(Default)]
pub struct GlowSparkPool {
    sparks: Vec<Spark>,
    bursts: Vec<BurstFx>,
}

impl GlowSparkPool {
    pub fn clear(&mut self) {
        self.sparks.clear();
        self.bursts.clear();
    }

    pub fn has_any(&self) -> bool {
        !self.sparks.is_empty() || !self.bursts.is_empty()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_spark(
        &mut self,
        pos: Vec2,
        vel: Vec2,
        drag: f32,
        gravity: f32,
        stretch: f32,
        life_span: f32,
        start_size: f32,
        end_size: f32,
        start_alpha: f32,
        end_alpha: f32,
        color: ColorRgba,
        end_color: Option<ColorRgba>,
    ) {
        if self.sparks.len() >= 192 {
            self.sparks.remove(0);
        }
        self.sparks.push(Spark {
            pos,
            vel,
            drag,
            gravity,
            stretch,
            life: 0.0,
            life_span: life_span.max(0.04),
            start_size,
            end_size,
            start_alpha,
            end_alpha,
            color,
            end_color,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_burst(
        &mut self,
        pos: Vec2,
        life_span: f32,
        start_r: f32,
        end_r: f32,
        alpha: f32,
        color: ColorRgba,
        style: BurstStyle,
        rot: f32,
        spin_rate: f32,
        seed: u32,
    ) {
        if self.bursts.len() >= 48 {
            self.bursts.remove(0);
        }
        self.bursts.push(BurstFx {
            pos,
            life: 0.0,
            life_span: life_span.max(0.05),
            start_r,
            end_r,
            alpha,
            color,
            style,
            rot,
            spin_rate,
            seed,
        });
    }

    pub fn update(&mut self, passed: f32) {
        self.sparks.retain_mut(|sp| {
            sp.life += passed;
            if sp.life >= sp.life_span {
                return false;
            }
            sp.vel.y += sp.gravity * passed;
            if sp.drag > 0.0 {
                sp.vel *= (1.0 - sp.drag.clamp(0.0, 0.99)).powf(passed);
            }
            sp.pos += sp.vel * passed;
            true
        });
        self.bursts.retain_mut(|b| {
            b.life += passed;
            b.life < b.life_span
        });
    }

    pub fn draw(&self, gfx: &mut Graphics) {
        if !gfx.supports_vulkan_fx() || !self.has_any() {
            return;
        }
        gfx.blend_additive();
        if !self.sparks.is_empty() {
            let mut spark_params = [0.0f32; 16];
            spark_params[0] = 2.6;
            spark_params[1] = 1.20;
            spark_params[2] = 1.65;
            spark_params[3] = 0.0;
            spark_params[4] = 1.0;
            spark_params[5] = 1.0;
            spark_params[6] = 1.0;
            for sp in &self.sparks {
                let p = (sp.life / sp.life_span).clamp(0.0, 1.0);
                let c = match sp.end_color {
                    Some(ec) => blend_color(sp.color, ec, p),
                    None => sp.color,
                };
                let a = mix_f32(sp.start_alpha, sp.end_alpha, p);
                let sz = mix_f32(sp.start_size, sp.end_size, p);
                let spd = length(sp.vel);
                let rot = if sp.stretch > 0.0 && spd > 2.0 {
                    sp.vel.y.atan2(sp.vel.x)
                } else {
                    0.0
                };
                let sx = sz * (1.0 + spd * sp.stretch);
                gfx.draw_fx_quad(
                    FxShaderId::BaseGlow,
                    QuadItem::new(sp.pos.x, sp.pos.y, sx, sz),
                    rot,
                    ColorRgba::new(c.r, c.g, c.b, a),
                    spark_params,
                );
            }
        }
        if !self.bursts.is_empty() {
            for b in &self.bursts {
                let p = (b.life / b.life_span).clamp(0.0, 1.0);
                let rad = mix_f32(b.start_r, b.end_r, 1.0 - (1.0 - p).powi(2));
                let sz = rad * 2.0 / 0.72;
                let a = b.alpha * (1.0 - p).powi(2);
                let core = whiten(b.color, 0.52);
                let rot = b.rot + b.spin_rate * p;
                let params = [
                    p,
                    (b.style as u32) as f32,
                    rot,
                    1.0,
                    core.r,
                    core.g,
                    core.b,
                    (b.seed % 1024) as f32,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                gfx.draw_fx_quad(
                    FxShaderId::HookBurst,
                    QuadItem::new(b.pos.x, b.pos.y, sz, sz),
                    0.0,
                    ColorRgba::new(b.color.r, b.color.g, b.color.b, a),
                    params,
                );
            }
        }
        gfx.blend_normal();
    }
}

/// Top-level hook VFX + tee grab tracker owned by `GameState`.
pub struct HookFxTracker {
    textures: HookMaskTextures,
    grips: [HookGrip; MAX_CLIENTS],
    magic: MagicHookFx,
    styled: StyledHookFx,
    tether: HookTeeGrabFx,
    last_style: i32,
    seed: u32,
}

impl Default for HookFxTracker {
    fn default() -> Self {
        Self {
            textures: HookMaskTextures::default(),
            grips: [HookGrip::default(); MAX_CLIENTS],
            magic: MagicHookFx::default(),
            styled: StyledHookFx::default(),
            tether: HookTeeGrabFx::default(),
            last_style: HOOK_STYLE_OFF,
            seed: 1,
        }
    }
}

impl HookFxTracker {
    pub fn reset(&mut self) {
        self.grips = [HookGrip::default(); MAX_CLIENTS];
        self.magic.reset();
        self.styled.reset();
        self.tether.reset();
        self.last_style = HOOK_STYLE_OFF;
    }

    pub fn unload(&mut self, gfx: &mut Graphics) {
        self.textures.unload(gfx);
    }

    pub fn step_and_render_tips(
        &mut self,
        gfx: &mut Graphics,
        cfg: &ExtentedConfig,
        samples: &[HookClientSample; MAX_CLIENTS],
        passed: f32,
        time_s: f32,
    ) {
        if !gfx.supports_vulkan_fx() || cfg.hook_style == HOOK_STYLE_OFF {
            if self.grips.iter().any(|g| g.fade > 0.0) || self.tether.has_active() {
                self.reset();
            }
            return;
        }
        if cfg.hook_style == HOOK_STYLE_WHIRLWIND && cfg.hook_wind_leaf_amount > 0 {
            self.textures.ensure(gfx);
        }
        if cfg.hook_style != self.last_style {
            self.grips = [HookGrip::default(); MAX_CLIENTS];
            self.magic.reset();
            self.styled.reset();
            self.tether.reset();
            self.last_style = cfg.hook_style;
        }

        self.tether.step_and_render(gfx, cfg, samples, passed, time_s);

        if cfg.hook_tip == 0 {
            if self.grips.iter().any(|g| g.fade > 0.0) {
                self.grips = [HookGrip::default(); MAX_CLIENTS];
                self.magic.reset();
                self.styled.reset();
            }
            return;
        }

        let charge_time = (cfg.hook_charge_time.clamp(200, 4000) as f32 / 1000.0).max(0.1);
        for (cid, sample) in samples.iter().enumerate() {
            let grip = &mut self.grips[cid];
            let gripping = sample.active
                && sample.gripping_world
                && should_apply_hook_fx(cfg.hook_target, sample.is_own);
            if gripping {
                let to_tee = sample.tee_pos - sample.hook_pos;
                let dist_to_tee = length(to_tee);
                if !grip.holding {
                    let flicker = !grip.released && distance(sample.hook_pos, grip.pos) < 12.0;
                    if !flicker {
                        if !grip.released {
                            self.seed = self.seed.wrapping_add(1);
                            emit_event(
                                &mut self.magic,
                                &mut self.styled,
                                cid,
                                HookGripEvent::Release,
                                grip,
                                cfg,
                                self.seed,
                            );
                        }
                        let prev_fade = grip.fade;
                        *grip = HookGrip {
                            fade: prev_fade,
                            pos: sample.hook_pos,
                            tee_pos: sample.tee_pos,
                            dir: if dist_to_tee > 0.001 {
                                to_tee / dist_to_tee
                            } else {
                                Vec2::new(0.0, 1.0)
                            },
                            tee_distance: dist_to_tee,
                            alpha: sample.alpha,
                            ..HookGrip::default()
                        };
                        self.seed = self.seed.wrapping_add(1);
                        emit_event(
                            &mut self.magic,
                            &mut self.styled,
                            cid,
                            HookGripEvent::Grab,
                            grip,
                            cfg,
                            self.seed,
                        );
                    }
                    grip.holding = true;
                    grip.released = false;
                }
                grip.pos = sample.hook_pos;
                grip.tee_pos = sample.tee_pos;
                grip.tee_distance = dist_to_tee;
                if dist_to_tee > 0.001 {
                    grip.dir = to_tee / dist_to_tee;
                }
                grip.release_time = 0.0;
                grip.fade = 1.0;
                grip.hold_time += passed;
                grip.charge = (grip.hold_time / charge_time).min(1.0);
                if grip.charge >= 1.0 && !grip.fully_charged {
                    grip.fully_charged = true;
                    self.seed = self.seed.wrapping_add(1);
                    emit_event(
                        &mut self.magic,
                        &mut self.styled,
                        cid,
                        HookGripEvent::Charged,
                        grip,
                        cfg,
                        self.seed,
                    );
                }
            } else if !grip.released {
                grip.holding = false;
                grip.release_time += passed;
                if grip.release_time >= RELEASE_DEBOUNCE_S {
                    grip.released = true;
                    self.seed = self.seed.wrapping_add(1);
                    emit_event(
                        &mut self.magic,
                        &mut self.styled,
                        cid,
                        HookGripEvent::Release,
                        grip,
                        cfg,
                        self.seed,
                    );
                }
            }
            if grip.released && grip.fade > 0.0 {
                grip.fade = (grip.fade - passed / FADE_TIME_S).max(0.0);
            }
        }

        self.seed = self.seed.wrapping_add(1);
        if cfg.hook_style == HOOK_STYLE_MAGIC {
            self.magic.step(&self.grips, cfg, passed, self.seed);
            self.magic.render_tips(gfx, &self.grips, cfg, time_s);
        } else {
            self.styled.step(&self.grips, cfg, passed, self.seed);
            self.styled
                .render_tips(gfx, &self.grips, cfg, &self.textures, time_s);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn try_render_rope(
        &mut self,
        gfx: &mut Graphics,
        cfg: &ExtentedConfig,
        cid: usize,
        is_own: bool,
        tee_pos: Vec2,
        hook_pos: Vec2,
        _hook_state: i32,
        pulling: bool,
        alpha: f32,
        passed: f32,
        time_s: f32,
    ) -> bool {
        if !gfx.supports_vulkan_fx()
            || cfg.hook_style == HOOK_STYLE_OFF
            || cfg.hook_rope == 0
            || !should_apply_hook_fx(cfg.hook_target, is_own)
        {
            return false;
        }
        if cfg.hook_style == HOOK_STYLE_MAGIC {
            self.magic
                .render_rope(gfx, cid, tee_pos, hook_pos, pulling, alpha, passed, cfg, time_s);
        } else {
            self.styled
                .render_rope(gfx, cid, tee_pos, hook_pos, pulling, alpha, cfg, time_s);
        }
        gfx.blend_normal();
        true
    }
}

pub fn should_apply_hook_fx(target: i32, is_own: bool) -> bool {
    target == HOOK_TARGET_ALL || is_own
}

/// Emits a rotated shader beam quad spanning `[hook_pos - pad, tee_pos + pad]`
/// and populates `params[0..=3]` (`u_hook`, `u_tee`, `dist_px`, `half_width_px`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_fx_beam(
    gfx: &mut Graphics,
    shader_id: FxShaderId,
    hook_pos: Vec2,
    tee_pos: Vec2,
    pad_px: f32,
    half_width_px: f32,
    color: ColorRgba,
    mut params: [f32; 16],
) {
    let diff = tee_pos - hook_pos;
    let dist = length(diff);
    if dist < 1.0 {
        return;
    }
    let total_len = dist + 2.0 * pad_px;
    let center = (hook_pos + tee_pos) * 0.5;
    let ang = diff.y.atan2(diff.x);
    params[0] = pad_px / total_len;
    params[1] = (pad_px + dist) / total_len;
    params[2] = dist;
    params[3] = half_width_px;
    gfx.draw_fx_quad(
        shader_id,
        QuadItem::new(center.x, center.y, total_len, half_width_px * 2.0),
        ang,
        color,
        params,
    );
}

fn emit_event(
    magic: &mut MagicHookFx,
    styled: &mut StyledHookFx,
    cid: usize,
    ev: HookGripEvent,
    grip: &HookGrip,
    cfg: &ExtentedConfig,
    seed: u32,
) {
    if cfg.hook_style == HOOK_STYLE_MAGIC {
        magic.on_event(cid, ev, grip, cfg, seed);
    } else {
        styled.on_event(cid, ev, grip, cfg, seed);
    }
}

pub(crate) fn packed_rgba(packed: u32) -> ColorRgba {
    let v = renet_console::ColorHSLA::from_packed(packed, false).to_rgba();
    ColorRgba::new(v.x, v.y, v.z, 1.0)
}

pub(crate) fn rainbow_color(hue: f32, lightness: f32) -> ColorRgba {
    let h = fract(hue);
    let hsla = renet_console::ColorHSLA::new(h, 1.0, lightness, 1.0);
    let v = hsla.to_rgba();
    ColorRgba::new(v.x, v.y, v.z, 1.0)
}

pub(crate) fn burst_style_for_hook(style: i32) -> BurstStyle {
    match style {
        HOOK_STYLE_WHIRLWIND => BurstStyle::Wind,
        HOOK_STYLE_MAGIC => BurstStyle::Magic,
        HOOK_STYLE_RAINBOW => BurstStyle::Rainbow,
        HOOK_STYLE_LIGHTNING => BurstStyle::Lightning,
        _ => BurstStyle::Tether,
    }
}

pub(crate) fn theme_color(cfg: &ExtentedConfig, time_s: f32) -> ColorRgba {
    match cfg.hook_style {
        HOOK_STYLE_WHIRLWIND => packed_rgba(cfg.hook_wind_color),
        HOOK_STYLE_MAGIC => packed_rgba(cfg.hook_magic_color),
        HOOK_STYLE_RAINBOW => rainbow_color(time_s * 0.25, 0.65),
        HOOK_STYLE_LIGHTNING => packed_rgba(cfg.hook_bolt_color),
        _ => ColorRgba::new(1.0, 1.0, 1.0, 1.0),
    }
}

pub(crate) fn whiten(c: ColorRgba, amt: f32) -> ColorRgba {
    let a = clamp_f32(amt, 0.0, 1.0);
    ColorRgba::new(
        c.r + (1.0 - c.r) * a,
        c.g + (1.0 - c.g) * a,
        c.b + (1.0 - c.b) * a,
        c.a,
    )
}

pub(crate) fn blend_color(a: ColorRgba, b: ColorRgba, t: f32) -> ColorRgba {
    let u = clamp_f32(t, 0.0, 1.0);
    ColorRgba::new(
        mix_f32(a.r, b.r, u),
        mix_f32(a.g, b.g, u),
        mix_f32(a.b, b.b, u),
        mix_f32(a.a, b.a, u),
    )
}

pub(crate) fn fract(x: f32) -> f32 {
    x - x.floor()
}

pub(crate) fn hash01(seed: u32) -> f32 {
    super::vector_fx::hash01(seed)
}

pub(crate) fn hash_signed(seed: u32) -> f32 {
    hash01(seed) * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use renet_graphics::{
        Backend, BackendCaps, BackendInit, Command, CommandBuffer, GfxConfig, VideoMode,
    };

    use super::*;

    struct HookFxTestBackend {
        vulkan_fx: bool,
        emitted: Rc<RefCell<Vec<FxShaderId>>>,
    }

    impl Backend for HookFxTestBackend {
        fn init(&mut self, init: &mut BackendInit) -> i32 {
            init.current_width = 1280;
            init.current_height = 720;
            0
        }
        fn shutdown(&mut self) -> i32 {
            0
        }
        fn texture_memory_usage(&self) -> u64 {
            0
        }
        fn buffer_memory_usage(&self) -> u64 {
            0
        }
        fn streamed_memory_usage(&self) -> u64 {
            0
        }
        fn staging_memory_usage(&self) -> u64 {
            0
        }
        fn video_modes(&mut self, _: usize, _: f32, _: i32, _: i32, _: i32) -> Vec<VideoMode> {
            Vec::new()
        }
        fn current_video_mode(&mut self, _: f32, _: i32, _: i32, _: i32) -> VideoMode {
            VideoMode::default()
        }
        fn num_screens(&self) -> i32 {
            1
        }
        fn screen_name(&self, _: i32) -> String {
            String::new()
        }
        fn minimize(&mut self) {}
        fn set_window_params(&mut self, _: i32, _: bool) {}
        fn set_window_screen(&mut self, _: i32, _: bool, _: &mut (i32, i32)) -> bool {
            false
        }
        fn update_display_mode(&mut self, _: i32, _: &mut (i32, i32)) -> bool {
            false
        }
        fn window_screen(&mut self) -> i32 {
            0
        }
        fn window_active(&mut self) -> i32 {
            1
        }
        fn window_open(&mut self) -> i32 {
            1
        }
        fn set_window_grab(&mut self, _: bool) {}
        fn resize_window(&mut self, _: i32, _: i32, _: i32) -> bool {
            false
        }
        fn viewport_size(&mut self) -> (i32, i32) {
            (1280, 720)
        }
        fn display_cutout_insets(&mut self) -> (i32, i32) {
            (0, 0)
        }
        fn notify_window(&mut self) {}
        fn is_screen_keyboard_shown(&mut self) -> bool {
            false
        }
        fn window_destroy_ntf(&mut self, _: u32) {}
        fn window_create_ntf(&mut self, _: u32) {}
        fn run_buffer(&mut self, buffer: &mut CommandBuffer) {
            let mut list = self.emitted.borrow_mut();
            for cmd in &buffer.commands {
                if let Command::RenderFxQuad { shader_id, .. } = cmd {
                    list.push(*shader_id);
                }
            }
        }
        fn is_idle(&self) -> bool {
            true
        }
        fn wait_for_idle(&mut self) {}
        fn caps(&self) -> BackendCaps {
            BackendCaps {
                vulkan_fx_shaders: self.vulkan_fx,
                ..BackendCaps::default()
            }
        }
        fn vendor_string(&self) -> String {
            String::new()
        }
        fn version_string(&self) -> String {
            String::new()
        }
        fn renderer_string(&self) -> String {
            String::new()
        }
        fn fatal_error(&self) -> String {
            String::new()
        }
        fn take_warnings(&mut self) -> Option<Vec<String>> {
            None
        }
    }

    fn make_gfx(vulkan_fx: bool) -> (Graphics, Rc<RefCell<Vec<FxShaderId>>>) {
        let emitted = Rc::new(RefCell::new(Vec::new()));
        let mut gfx = Graphics::new(
            GfxConfig::default(),
            Box::new(HookFxTestBackend {
                vulkan_fx,
                emitted: Rc::clone(&emitted),
            }),
            None,
        );
        assert_eq!(gfx.init(), 0);
        gfx.swap();
        emitted.borrow_mut().clear();
        (gfx, emitted)
    }

    #[test]
    fn hook_fx_target_filtering_respects_own_vs_all() {
        assert!(should_apply_hook_fx(HOOK_TARGET_OWN, true));
        assert!(!should_apply_hook_fx(HOOK_TARGET_OWN, false));
        assert!(should_apply_hook_fx(HOOK_TARGET_ALL, false));
    }

    #[test]
    fn magic_palette_produces_bright_saturated_tones() {
        let cfg = ExtentedConfig::default();
        let pal = magic::MagicPalette::from_config(&cfg);
        assert!(pal.core.r >= pal.main.r);
        assert!(pal.core.g >= pal.main.g);
        assert!(pal.core.b >= pal.main.b);
    }

    #[test]
    fn opengl_backend_skips_custom_hook_fx_and_falls_back_to_vanilla_rope() {
        let (mut gfx, emitted) = make_gfx(false);
        let mut tracker = HookFxTracker::default();
        let mut cfg = ExtentedConfig::default();
        cfg.hook_style = HOOK_STYLE_MAGIC;
        cfg.hook_rope = 1;
        cfg.hook_tip = 1;

        let mut samples = [HookClientSample::default(); MAX_CLIENTS];
        samples[0] = HookClientSample {
            active: true,
            is_own: true,
            gripping_world: true,
            hooked_player: -1,
            tee_pos: Vec2::new(100.0, 100.0),
            hook_pos: Vec2::new(220.0, 140.0),
            alpha: 1.0,
        };
        tracker.step_and_render_tips(&mut gfx, &cfg, &samples, 0.016, 1.0);
        let rendered = tracker.try_render_rope(
            &mut gfx,
            &cfg,
            0,
            true,
            samples[0].tee_pos,
            samples[0].hook_pos,
            1,
            true,
            1.0,
            0.016,
            1.0,
        );
        gfx.swap();
        assert!(!rendered);
        assert!(emitted.borrow().is_empty());
    }

    #[test]
    fn vulkan_backend_emits_dedicated_fx_shaders_for_all_hook_styles() {
        let (mut gfx, emitted) = make_gfx(true);
        let mut tracker = HookFxTracker::default();
        let mut cfg = ExtentedConfig::default();
        cfg.hook_rope = 1;
        cfg.hook_tip = 1;
        cfg.hook_tee_grab = 1;
        cfg.hook_tee_grab_box = 1;
        cfg.hook_wind_leaf_amount = 0;

        let mut samples = [HookClientSample::default(); MAX_CLIENTS];
        samples[0] = HookClientSample {
            active: true,
            is_own: true,
            gripping_world: true,
            hooked_player: 1,
            tee_pos: Vec2::new(100.0, 100.0),
            hook_pos: Vec2::new(260.0, 160.0),
            alpha: 1.0,
        };

        for (style, expected_rope) in [
            (HOOK_STYLE_MAGIC, FxShaderId::HookMagicRope),
            (HOOK_STYLE_WHIRLWIND, FxShaderId::HookWind),
            (HOOK_STYLE_RAINBOW, FxShaderId::HookRainbow),
            (HOOK_STYLE_LIGHTNING, FxShaderId::HookLightning),
        ] {
            cfg.hook_style = style;
            emitted.borrow_mut().clear();
            tracker.step_and_render_tips(&mut gfx, &cfg, &samples, 0.016, 1.5);
            let ok = tracker.try_render_rope(
                &mut gfx,
                &cfg,
                0,
                true,
                samples[0].tee_pos,
                samples[0].hook_pos,
                1,
                true,
                1.0,
                0.016,
                1.5,
            );
            gfx.swap();
            assert!(ok, "style {style} should render on Vulkan");
            let shaders = emitted.borrow();
            assert!(
                shaders.contains(&expected_rope),
                "style {style} should emit {expected_rope:?}, got {shaders:?}"
            );
            assert!(shaders.contains(&FxShaderId::HookTether));
            if style == HOOK_STYLE_MAGIC {
                assert!(shaders.contains(&FxShaderId::HookMagicTip));
            }
        }

        // Stylized bursts replace plain expanding circles
        let mut pool = GlowSparkPool::default();
        pool.add_burst(
            Vec2::new(50.0, 50.0),
            0.35,
            10.0,
            60.0,
            0.8,
            ColorRgba::new(0.8, 0.4, 1.0, 1.0),
            BurstStyle::Magic,
            0.0,
            1.2,
            7,
        );
        emitted.borrow_mut().clear();
        pool.draw(&mut gfx);
        gfx.swap();
        assert!(emitted.borrow().contains(&FxShaderId::HookBurst));
    }
}
