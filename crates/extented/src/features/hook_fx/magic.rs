//! Vulkan-only arcane Magic Hook effect driven by procedural SDF/nebula fragment shaders.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, clamp_f32, mix_f32};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};

use super::{BurstStyle, GlowSparkPool, HookGrip, HookGripEvent, MAX_CLIENTS, draw_fx_beam, whiten};
use crate::config::ExtentedConfig;

const NUM_RUNES: usize = 10;
const APPEAR_TIME_S: f32 = 0.36;
const MAX_FLYING_RUNES: usize = 96;
const TIP_QUAD_RATIO: f32 = 2.6;

#[derive(Clone, Copy)]
pub struct MagicPalette {
    pub main: ColorRgba,
    pub accent: ColorRgba,
    pub core: ColorRgba,
}

impl MagicPalette {
    pub fn from_config(cfg: &ExtentedConfig) -> Self {
        let hsla = renet_console::ColorHSLA::from_packed(cfg.hook_magic_color, false);
        let main_v = hsla.to_rgba();
        let main = ColorRgba::new(main_v.x, main_v.y, main_v.z, 1.0);

        let mut accent_hsla = hsla;
        accent_hsla.x = (accent_hsla.x + 0.14) % 1.0;
        accent_hsla.y = 1.0;
        accent_hsla.z = (accent_hsla.z.max(0.55) * 1.15).min(0.88);
        let acc_v = accent_hsla.to_rgba();
        let accent = ColorRgba::new(acc_v.x, acc_v.y, acc_v.z, 1.0);

        let core = whiten(main, 0.48);
        Self { main, accent, core }
    }
}

#[derive(Clone, Copy)]
struct MagicCircleState {
    angle: f32,
    spin: f32,
    appear: f32,
    empower_pulse: f32,
    mote_accum: f32,
    glyph_offset: u32,
}

impl Default for MagicCircleState {
    fn default() -> Self {
        Self {
            angle: 0.0,
            spin: 1.0,
            appear: 0.0,
            empower_pulse: 0.0,
            mote_accum: 0.0,
            glyph_offset: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct FlyingRune {
    pos: Vec2,
    vel: Vec2,
    angle: f32,
    angular_speed: f32,
    size: f32,
    life: f32,
    life_span: f32,
    alpha: f32,
    glyph: u32,
}

/// Renders both the enhanced magic grip spell circle and vivid arcane hook rope via Vulkan FX shaders.
pub struct MagicHookFx {
    circles: [MagicCircleState; MAX_CLIENTS],
    flying_runes: Vec<FlyingRune>,
    pub sparks: GlowSparkPool,
}

impl Default for MagicHookFx {
    fn default() -> Self {
        Self {
            circles: [MagicCircleState::default(); MAX_CLIENTS],
            flying_runes: Vec::with_capacity(MAX_FLYING_RUNES),
            sparks: GlowSparkPool::default(),
        }
    }
}

impl MagicHookFx {
    pub fn reset(&mut self) {
        self.circles = [MagicCircleState::default(); MAX_CLIENTS];
        self.flying_runes.clear();
        self.sparks.clear();
    }

    pub fn on_event(
        &mut self,
        cid: usize,
        ev: HookGripEvent,
        grip: &HookGrip,
        cfg: &ExtentedConfig,
        seed: u32,
    ) {
        let pal = MagicPalette::from_config(cfg);
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        let inten = cfg.hook_magic_intensity.clamp(50, 250) as f32 / 100.0;
        let radius = circle_radius(grip, scale);
        match ev {
            HookGripEvent::Grab => {
                self.circles[cid] = MagicCircleState {
                    spin: if seed & 1 == 0 { 1.0 } else { -1.0 },
                    angle: (seed as f32 * 0.618_034) % TAU,
                    glyph_offset: seed,
                    appear: 0.0,
                    empower_pulse: 0.2,
                    mote_accum: 0.0,
                };
                self.sparks.add_burst(
                    grip.pos,
                    0.34,
                    8.0 * scale,
                    68.0 * scale,
                    (0.75 * grip.alpha * inten).min(0.95),
                    pal.accent,
                    BurstStyle::Magic,
                    (seed as f32 * 0.4) % TAU,
                    1.2,
                    seed,
                );
                let count =
                    (22.0 * (cfg.hook_magic_sparkles.clamp(0, 300) as f32 / 100.0).max(0.35))
                        as usize;
                for i in 0..count {
                    let ang =
                        i as f32 * TAU / count as f32 + super::hash_signed(seed + i as u32) * 0.2;
                    let spd =
                        mix_f32(140.0, 300.0, super::hash01(seed + i as u32 * 13)) * scale;
                    self.sparks.spawn_spark(
                        grip.pos,
                        Vec2::new(ang.cos(), ang.sin()) * spd,
                        0.02,
                        0.0,
                        0.045,
                        mix_f32(0.32, 0.58, super::hash01(seed + i as u32 * 19)),
                        mix_f32(4.2, 6.8, super::hash01(seed + i as u32 * 23)) * scale,
                        1.0 * scale,
                        0.95 * grip.alpha,
                        0.0,
                        if i % 2 == 0 { pal.core } else { pal.accent },
                        None,
                    );
                }
            }
            HookGripEvent::Charged => {
                self.circles[cid].empower_pulse = 0.65;
                self.sparks.add_burst(
                    grip.pos,
                    0.44,
                    radius * 1.1,
                    radius * 3.1,
                    (0.78 * grip.alpha * inten).min(0.95),
                    pal.accent,
                    BurstStyle::Magic,
                    PI * 0.25,
                    -1.5,
                    seed,
                );
                for i in 0..(NUM_RUNES * 2) {
                    let ang = i as f32 * PI / NUM_RUNES as f32;
                    let out = Vec2::new(ang.cos(), ang.sin());
                    let spd = mix_f32(75.0, 175.0, super::hash01(seed + i as u32 * 31)) * scale;
                    self.sparks.spawn_spark(
                        grip.pos + out * radius * 0.92,
                        out * spd + Vec2::new(0.0, -32.0),
                        0.1,
                        0.0,
                        0.03,
                        mix_f32(0.5, 0.85, super::hash01(seed + i as u32 * 37)),
                        mix_f32(3.6, 6.0, super::hash01(seed + i as u32 * 41)) * scale,
                        1.0 * scale,
                        1.0 * grip.alpha,
                        0.0,
                        if i % 2 == 0 { pal.core } else { pal.accent },
                        None,
                    );
                }
            }
            HookGripEvent::Release => {
                let st = self.circles[cid];
                let alpha = grip.alpha * st.appear.max(0.35);
                if cfg.hook_magic_runes != 0 {
                    let ring_ang = st.angle * 0.35 * st.spin;
                    for i in 0..NUM_RUNES {
                        if self.flying_runes.len() >= MAX_FLYING_RUNES {
                            break;
                        }
                        let ang = ring_ang + i as f32 * TAU / NUM_RUNES as f32;
                        let out = Vec2::new(ang.cos(), ang.sin());
                        let s = seed.wrapping_add(i as u32 * 71);
                        self.flying_runes.push(FlyingRune {
                            pos: grip.pos + out * radius * 0.9,
                            vel: out * mix_f32(55.0, 130.0, super::hash01(s)) * scale
                                + Vec2::new(0.0, mix_f32(-48.0, -12.0, super::hash01(s + 1))),
                            angle: ang + PI * 0.5,
                            angular_speed: mix_f32(-4.5, 4.5, super::hash01(s + 2)),
                            size: radius * 0.24,
                            life: 0.0,
                            life_span: mix_f32(0.55, 0.9, super::hash01(s + 3)),
                            alpha: if grip.charge * NUM_RUNES as f32 > i as f32 {
                                1.0
                            } else {
                                0.65
                            } * alpha,
                            glyph: st.glyph_offset.wrapping_add(i as u32),
                        });
                    }
                }
                let count =
                    (18.0 * (cfg.hook_magic_sparkles.clamp(0, 300) as f32 / 100.0)) as usize;
                for i in 0..count {
                    let s = seed.wrapping_add(i as u32 * 53);
                    let ang = super::hash01(s) * TAU;
                    let out = Vec2::new(ang.cos(), ang.sin());
                    self.sparks.spawn_spark(
                        grip.pos + out * radius * mix_f32(0.3, 1.05, super::hash01(s + 1)),
                        out * mix_f32(45.0, 135.0, super::hash01(s + 2)) * scale,
                        0.2,
                        0.0,
                        0.02,
                        mix_f32(0.42, 0.72, super::hash01(s + 3)),
                        mix_f32(3.2, 5.2, super::hash01(s + 4)) * scale,
                        0.6 * scale,
                        0.85 * alpha,
                        0.0,
                        if i % 2 == 0 { pal.core } else { pal.accent },
                        None,
                    );
                }
            }
        }
    }

    pub fn step(
        &mut self,
        grips: &[HookGrip; MAX_CLIENTS],
        cfg: &ExtentedConfig,
        passed: f32,
        seed: u32,
    ) {
        let pal = MagicPalette::from_config(cfg);
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        let spin_mul = cfg.hook_magic_spin.clamp(25, 300) as f32 / 100.0;
        let sparkles = cfg.hook_magic_sparkles.clamp(0, 300) as f32 / 100.0;

        for (cid, grip) in grips.iter().enumerate() {
            let st = &mut self.circles[cid];
            st.empower_pulse = (st.empower_pulse - passed * 1.6).max(0.0);
            if grip.holding {
                st.appear = (st.appear + passed / APPEAR_TIME_S).min(1.0);
                let radius = circle_radius(grip, scale);
                st.mote_accum += passed * mix_f32(14.0, 34.0, grip.charge) * sparkles;
                while st.mote_accum >= 1.0 {
                    st.mote_accum -= 1.0;
                    let s = seed.wrapping_add(cid as u32 * 97 + (st.mote_accum * 100.0) as u32);
                    let ang = super::hash01(s) * TAU;
                    let r = radius * super::hash01(s + 1).sqrt() * 1.1;
                    self.sparks.spawn_spark(
                        grip.pos + Vec2::new(ang.cos(), ang.sin()) * r,
                        Vec2::new(
                            mix_f32(-14.0, 14.0, super::hash01(s + 2)),
                            mix_f32(-62.0, -24.0, super::hash01(s + 3)),
                        ) * scale,
                        0.55,
                        0.0,
                        0.0,
                        mix_f32(0.65, 1.25, super::hash01(s + 4)),
                        mix_f32(3.0, 5.2, super::hash01(s + 5)) * scale,
                        0.6 * scale,
                        0.92 * grip.alpha,
                        0.0,
                        if super::hash01(s + 6) < 0.6 {
                            pal.core
                        } else {
                            pal.accent
                        },
                        None,
                    );
                }
            }
            st.angle += passed * mix_f32(0.95, 2.5, grip.charge) * spin_mul;
        }

        self.flying_runes.retain_mut(|rune| {
            rune.life += passed;
            if rune.life >= rune.life_span {
                return false;
            }
            rune.vel *= 0.15_f32.powf(passed);
            rune.pos += rune.vel * passed;
            rune.angle += rune.angular_speed * passed;
            true
        });

        self.sparks.update(passed);
    }

    pub fn render_tips(
        &self,
        gfx: &mut Graphics,
        grips: &[HookGrip; MAX_CLIENTS],
        cfg: &ExtentedConfig,
        time_s: f32,
    ) {
        let any_circle = grips.iter().any(|g| g.fade > 0.0);
        if !any_circle && !self.sparks.has_any() && self.flying_runes.is_empty() {
            return;
        }

        let pal = MagicPalette::from_config(cfg);
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        let inten = cfg.hook_magic_intensity.clamp(50, 250) as f32 / 100.0;
        let runes_on = if cfg.hook_magic_runes != 0 { 1.0 } else { 0.0 };

        if any_circle {
            for (cid, grip) in grips.iter().enumerate() {
                if grip.fade <= 0.0 {
                    continue;
                }
                let st = &self.circles[cid];
                let near = clamp_f32((grip.tee_distance - 20.0) / 45.0, 0.4, 1.0);
                let radius = circle_radius(grip, scale);
                let quad_size = radius * 2.0 * TIP_QUAD_RATIO;
                let alpha = (grip.fade * grip.alpha * near).clamp(0.0, 1.0);

                // Contrast veil + razor-sharp SDF sigil seal via alpha blend
                gfx.blend_normal();
                let params = [
                    time_s,
                    grip.charge,
                    st.appear,
                    st.empower_pulse,
                    st.angle,
                    st.spin,
                    inten,
                    runes_on,
                    pal.accent.r,
                    pal.accent.g,
                    pal.accent.b,
                    TIP_QUAD_RATIO,
                    pal.core.r,
                    pal.core.g,
                    pal.core.b,
                    (st.glyph_offset % 1024) as f32,
                ];
                gfx.draw_fx_quad(
                    FxShaderId::HookMagicTip,
                    QuadItem::new(grip.pos.x, grip.pos.y, quad_size, quad_size),
                    0.0,
                    ColorRgba::new(pal.main.r, pal.main.g, pal.main.b, alpha),
                    params,
                );

                // Extra additive bloom halo when empowered or high intensity
                if grip.fully_charged || inten > 1.05 {
                    let boost = if grip.fully_charged { 0.55 } else { (inten - 1.0) * 0.45 };
                    gfx.blend_additive();
                    let glow_params = [
                        2.1,
                        inten * 0.9,
                        1.4,
                        0.0,
                        pal.accent.r,
                        pal.accent.g,
                        pal.accent.b,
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
                    let halo_sz = radius * 4.4 * (1.0 + 0.16 * st.empower_pulse);
                    gfx.draw_fx_quad(
                        FxShaderId::BaseGlow,
                        QuadItem::new(grip.pos.x, grip.pos.y, halo_sz, halo_sz),
                        0.0,
                        ColorRgba::new(pal.main.r, pal.main.g, pal.main.b, boost * alpha),
                        glow_params,
                    );
                }
            }
        }

        if !self.flying_runes.is_empty() {
            gfx.blend_additive();
            for rune in &self.flying_runes {
                let progress = (rune.life / rune.life_span).clamp(0.0, 1.0);
                let alpha = rune.alpha * (1.0 - progress * progress);
                let sz = rune.size * mix_f32(1.0, 1.45, progress) * 2.0;
                let params = [
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    inten,
                    1.0,
                    pal.accent.r,
                    pal.accent.g,
                    pal.accent.b,
                    1.0,
                    pal.core.r,
                    pal.core.g,
                    pal.core.b,
                    -1.0 - (rune.glyph % 1024) as f32,
                ];
                gfx.draw_fx_quad(
                    FxShaderId::HookMagicTip,
                    QuadItem::new(rune.pos.x, rune.pos.y, sz, sz),
                    rune.angle,
                    ColorRgba::new(pal.main.r, pal.main.g, pal.main.b, alpha),
                    params,
                );
            }
        }

        self.sparks.draw(gfx);
        gfx.blend_normal();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_rope(
        &mut self,
        gfx: &mut Graphics,
        cid: usize,
        tee_pos: Vec2,
        hook_pos: Vec2,
        pulling: bool,
        alpha: f32,
        passed: f32,
        cfg: &ExtentedConfig,
        time_s: f32,
    ) {
        let diff = tee_pos - hook_pos;
        let dist = (diff.x * diff.x + diff.y * diff.y).sqrt();
        if dist < 1.0 {
            return;
        }
        let pal = MagicPalette::from_config(cfg);
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        let spin = cfg.hook_magic_spin.clamp(25, 300) as f32 / 100.0;
        let inten = cfg.hook_magic_intensity.clamp(50, 250) as f32 / 100.0;
        let time = time_s + cid as f32 * 1.37;
        let flow = if pulling { 1.0 } else { -1.0 };
        let runes_and_cid = if cfg.hook_magic_runes != 0 {
            cid as f32
        } else {
            -(cid as f32 + 1.0)
        };

        let pad_px = 20.0 * scale;
        let half_w_px = 16.0 * scale;
        gfx.blend_normal();
        let params = [
            0.0,
            0.0,
            0.0,
            0.0,
            time,
            spin,
            flow,
            inten,
            pal.accent.r,
            pal.accent.g,
            pal.accent.b,
            scale,
            pal.core.r,
            pal.core.g,
            pal.core.b,
            runes_and_cid,
        ];
        draw_fx_beam(
            gfx,
            FxShaderId::HookMagicRope,
            hook_pos,
            tee_pos,
            pad_px,
            half_w_px,
            ColorRgba::new(pal.main.r, pal.main.g, pal.main.b, alpha),
            params,
        );

        if passed <= 0.0 {
            return;
        }
        let along = diff / dist;
        let normal = Vec2::new(-along.y, along.x);
        let amount = cfg.hook_magic_sparkles.clamp(0, 300) as f32 / 100.0;
        let spark_rate = passed * dist * 0.11 * amount;
        let count = spark_rate.floor() as usize
            + usize::from(super::hash01((time * 1000.0) as u32 + cid as u32) < spark_rate.fract());
        for i in 0..count.min(4) {
            let seed = ((time * 997.0) as u32).wrapping_add(cid as u32 * 31 + i as u32 * 17);
            let s = mix_f32(0.15, 0.95, super::hash01(seed)) * dist;
            let pos = hook_pos + along * s + normal * (super::hash_signed(seed + 1) * 4.5 * scale);
            // Stream mana motes toward the magic circle at hook_pos (`-along`)
            let drift = -along * mix_f32(85.0, 165.0, super::hash01(seed + 2)) * spin
                + normal * (super::hash_signed(seed + 3) * 14.0);
            self.sparks.spawn_spark(
                pos,
                drift * scale,
                0.25,
                0.0,
                0.032,
                mix_f32(0.35, 0.65, super::hash01(seed + 4)),
                mix_f32(2.0, 3.6, super::hash01(seed + 5)) * scale,
                0.5 * scale,
                0.88 * alpha,
                0.0,
                if i % 2 == 0 { pal.main } else { pal.accent },
                None,
            );
        }
    }
}

fn circle_radius(grip: &HookGrip, scale: f32) -> f32 {
    mix_f32(30.0, 46.0, grip.charge) * scale * (1.0 + (1.0 - grip.fade) * 0.45)
}
