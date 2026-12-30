//! Vulkan-only tee grab tether rings and lock-on corner brackets when hooking another player.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, mix_f32};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};

use super::{
    BurstStyle, GlowSparkPool, HOOK_STYLE_OFF, HookClientSample, MAX_CLIENTS, hash01,
    should_apply_hook_fx, theme_color, whiten,
};
use crate::config::ExtentedConfig;

const RELEASE_DURATION_S: f32 = 0.30;

#[derive(Clone, Copy)]
struct TetherSlot {
    active: bool,
    target_id: i32,
    target_pos: Vec2,
    hold_time: f32,
    release_age: f32,
    alpha: f32,
}

impl Default for TetherSlot {
    fn default() -> Self {
        Self {
            active: false,
            target_id: -1,
            target_pos: Vec2::new(0.0, 0.0),
            hold_time: 0.0,
            release_age: RELEASE_DURATION_S,
            alpha: 1.0,
        }
    }
}

/// Tracks active player-to-player hook tethers and renders theme-colored grab FX via Vulkan shaders.
pub struct HookTeeGrabFx {
    slots: [TetherSlot; MAX_CLIENTS],
    sparks: GlowSparkPool,
    seed: u32,
}

impl Default for HookTeeGrabFx {
    fn default() -> Self {
        Self {
            slots: [TetherSlot::default(); MAX_CLIENTS],
            sparks: GlowSparkPool::default(),
            seed: 1,
        }
    }
}

impl HookTeeGrabFx {
    pub fn reset(&mut self) {
        self.slots = [TetherSlot::default(); MAX_CLIENTS];
        self.sparks.clear();
    }

    pub fn has_active(&self) -> bool {
        self.sparks.has_any()
            || self
                .slots
                .iter()
                .any(|s| s.active || s.release_age < RELEASE_DURATION_S)
    }

    pub fn step_and_render(
        &mut self,
        gfx: &mut Graphics,
        cfg: &ExtentedConfig,
        samples: &[HookClientSample; MAX_CLIENTS],
        passed: f32,
        time_s: f32,
    ) {
        let enabled = cfg.hook_style != HOOK_STYLE_OFF
            && (cfg.hook_tee_grab != 0 || cfg.hook_tee_grab_box != 0);
        if !enabled {
            if self.has_active() {
                self.reset();
            }
            return;
        }

        let main_col = theme_color(cfg, time_s);
        let core_col = whiten(main_col, 0.35);

        for (cid, sample) in samples.iter().enumerate() {
            let slot = &mut self.slots[cid];
            let holding = sample.active
                && sample.hooked_player >= 0
                && should_apply_hook_fx(cfg.hook_target, sample.is_own);
            if holding {
                if !slot.active || slot.target_id != sample.hooked_player {
                    slot.hold_time = 0.0;
                    self.seed = self.seed.wrapping_add(17);
                    spawn_catch_fx(
                        &mut self.sparks,
                        sample.hook_pos,
                        sample.alpha,
                        main_col,
                        core_col,
                        self.seed,
                    );
                }
                slot.active = true;
                slot.target_id = sample.hooked_player;
                slot.target_pos = sample.hook_pos;
                slot.alpha = sample.alpha;
                slot.hold_time += passed;
                slot.release_age = RELEASE_DURATION_S;
            } else {
                if slot.active {
                    slot.release_age = 0.0;
                    self.seed = self.seed.wrapping_add(23);
                    spawn_letgo_fx(
                        &mut self.sparks,
                        slot.target_pos,
                        slot.alpha,
                        main_col,
                        core_col,
                        self.seed,
                    );
                }
                slot.active = false;
                slot.release_age = (slot.release_age + passed).min(RELEASE_DURATION_S);
            }
        }

        self.sparks.update(passed);
        if !self.has_active() {
            return;
        }

        self.sparks.draw(gfx);

        gfx.blend_additive();
        for slot in &self.slots {
            draw_tether_slot(gfx, slot, cfg, main_col, core_col, time_s);
        }
        gfx.blend_normal();
    }
}

fn ease_out(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    1.0 - (1.0 - u) * (1.0 - u)
}

fn spawn_catch_fx(
    sparks: &mut GlowSparkPool,
    target: Vec2,
    alpha: f32,
    main_col: ColorRgba,
    core_col: ColorRgba,
    seed: u32,
) {
    sparks.add_burst(
        target,
        0.28,
        16.0,
        66.0,
        0.72 * alpha,
        core_col,
        BurstStyle::Tether,
        0.0,
        0.8,
        seed,
    );
    for i in 0..14 {
        let s = seed.wrapping_add(i * 31);
        let a = i as f32 * TAU / 14.0 + (hash01(s) - 0.5) * 0.3;
        let out = Vec2::new(a.cos(), a.sin());
        sparks.spawn_spark(
            target + out * 16.0,
            out * mix_f32(120.0, 220.0, hash01(s + 1)),
            0.02,
            0.0,
            0.045,
            mix_f32(0.20, 0.35, hash01(s + 2)),
            mix_f32(3.0, 4.2, hash01(s + 3)),
            0.6,
            0.88 * alpha,
            0.0,
            if i % 2 == 0 { core_col } else { main_col },
            None,
        );
    }
}

fn spawn_letgo_fx(
    sparks: &mut GlowSparkPool,
    target: Vec2,
    alpha: f32,
    main_col: ColorRgba,
    core_col: ColorRgba,
    seed: u32,
) {
    for i in 0..10 {
        let s = seed.wrapping_add(i * 41);
        let a = hash01(s) * TAU;
        let out = Vec2::new(a.cos(), a.sin());
        sparks.spawn_spark(
            target + Vec2::new(out.x * 24.0, out.y * 8.0),
            out * mix_f32(45.0, 110.0, hash01(s + 1)),
            0.10,
            0.0,
            0.03,
            mix_f32(0.25, 0.40, hash01(s + 2)),
            mix_f32(2.5, 3.6, hash01(s + 3)),
            0.5,
            0.78 * alpha,
            0.0,
            if i % 2 == 0 { core_col } else { main_col },
            None,
        );
    }
}

fn draw_tether_slot(
    gfx: &mut Graphics,
    slot: &TetherSlot,
    cfg: &ExtentedConfig,
    main_col: ColorRgba,
    core_col: ColorRgba,
    time_s: f32,
) {
    if slot.active {
        let target = slot.target_pos;
        let t = slot.hold_time;
        let a_mul = slot.alpha;

        if cfg.hook_tee_grab_box != 0 && t < 0.6 {
            let snap = ease_out(t / 0.18);
            let dist = mix_f32(48.0, 25.0, snap);
            let rot = mix_f32(PI * 0.25, 0.0, snap);
            let alpha = if t < 0.35 {
                1.0
            } else {
                1.0 - (t - 0.35) / 0.25
            } * a_mul;
            let quad_half = dist * 1.45;
            let params = [
                dist,
                rot,
                quad_half,
                1.0,
                core_col.r,
                core_col.g,
                core_col.b,
                2.0,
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
                FxShaderId::HookTether,
                QuadItem::new(target.x, target.y, quad_half * 2.0, quad_half * 2.0),
                0.0,
                ColorRgba::new(main_col.r, main_col.g, main_col.b, alpha),
                params,
            );
        }

        if cfg.hook_tee_grab != 0 {
            let tighten = ease_out(t / 0.22);
            let rx = mix_f32(40.0, 23.0, tighten);
            let ry = rx * 0.30;
            let tilt = 0.18 * (time_s * 1.7).sin();
            let waist = target + Vec2::new(0.0, 4.0);
            let quad_half = rx * 1.45;
            let params = [
                rx,
                ry,
                tilt,
                0.0,
                core_col.r,
                core_col.g,
                core_col.b,
                2.0,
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
                FxShaderId::HookTether,
                QuadItem::new(waist.x, waist.y, quad_half * 2.0, quad_half * 2.0),
                0.0,
                ColorRgba::new(main_col.r, main_col.g, main_col.b, 0.92 * a_mul),
                params,
            );
        }
    } else if cfg.hook_tee_grab != 0 && slot.release_age < RELEASE_DURATION_S {
        let age = slot.release_age / RELEASE_DURATION_S;
        let rx = mix_f32(23.0, 48.0, ease_out(age));
        let ry = rx * 0.30;
        let waist = slot.target_pos + Vec2::new(0.0, 4.0);
        let fade = (1.0 - age) * slot.alpha;
        let quad_half = rx * 1.45;
        let params = [
            rx,
            ry,
            0.0,
            0.0,
            core_col.r,
            core_col.g,
            core_col.b,
            1.4 * (1.0 - age),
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
            FxShaderId::HookTether,
            QuadItem::new(waist.x, waist.y, quad_half * 2.0, quad_half * 2.0),
            0.0,
            ColorRgba::new(main_col.r, main_col.g, main_col.b, fade),
            params,
        );
    }
}
