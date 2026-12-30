//! Vulkan-only procedural ropes & world grip tips for Whirlwind, Rainbow, and Lightning hook styles.

use std::f32::consts::TAU;

use renet_game::vmath::{Vec2, mix_f32, normalize};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};

use super::textures::HookMaskTextures;
use super::{
    BurstStyle, GlowSparkPool, HOOK_STYLE_LIGHTNING, HOOK_STYLE_RAINBOW, HOOK_STYLE_WHIRLWIND,
    HookGrip, HookGripEvent, MAX_CLIENTS, burst_style_for_hook, draw_fx_beam, fract, hash01,
    hash_signed, rainbow_color, whiten,
};
use crate::config::ExtentedConfig;

#[derive(Clone, Copy)]
struct Leaf {
    owner: Option<usize>,
    pos: Vec2,
    vel: Vec2,
    angle: f32,
    radius: f32,
    radial_speed: f32,
    rotation: f32,
    rotation_speed: f32,
    flutter_phase: f32,
    size: f32,
    life: f32,
    life_span: f32,
    color: ColorRgba,
}

#[derive(Clone, Copy)]
struct GripStyleState {
    spin: f32,
    angle: f32,
    accum_a: f32,
    accum_b: f32,
    accum_c: f32,
    hue: f32,
}

impl Default for GripStyleState {
    fn default() -> Self {
        Self {
            spin: 1.0,
            angle: 0.0,
            accum_a: 0.0,
            accum_b: 0.0,
            accum_c: 0.0,
            hue: 0.0,
        }
    }
}

/// Manages Whirlwind, Rainbow, and Lightning hook styles rendered via Vulkan FX shaders.
pub struct StyledHookFx {
    states: [GripStyleState; MAX_CLIENTS],
    pub sparks: GlowSparkPool,
    leaves: Vec<Leaf>,
}

impl Default for StyledHookFx {
    fn default() -> Self {
        Self {
            states: [GripStyleState::default(); MAX_CLIENTS],
            sparks: GlowSparkPool::default(),
            leaves: Vec::new(),
        }
    }
}

impl StyledHookFx {
    pub fn reset(&mut self) {
        self.states = [GripStyleState::default(); MAX_CLIENTS];
        self.sparks.clear();
        self.leaves.clear();
    }

    pub fn on_event(
        &mut self,
        cid: usize,
        ev: HookGripEvent,
        grip: &HookGrip,
        cfg: &ExtentedConfig,
        seed: u32,
    ) {
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        let style = cfg.hook_style;
        match ev {
            HookGripEvent::Grab => {
                self.states[cid] = GripStyleState {
                    spin: if seed & 1 == 0 { 1.0 } else { -1.0 },
                    angle: hash01(seed) * TAU,
                    accum_a: 0.0,
                    accum_b: 0.0,
                    accum_c: 0.0,
                    hue: hash01(seed + 7),
                };
                if style == HOOK_STYLE_WHIRLWIND && cfg.hook_wind_burst != 0 {
                    let col = super::packed_rgba(cfg.hook_wind_color);
                    push_leaves(&mut self.leaves, cid, grip, cfg, 4, scale, seed);
                    self.sparks.add_burst(
                        grip.pos,
                        0.32,
                        10.0 * scale,
                        58.0 * scale,
                        0.55 * grip.alpha,
                        whiten(col, 0.25),
                        BurstStyle::Wind,
                        hash01(seed) * TAU,
                        self.states[cid].spin * 3.2,
                        seed,
                    );
                } else if style == HOOK_STYLE_LIGHTNING {
                    let col = super::packed_rgba(cfg.hook_bolt_color);
                    let cnt =
                        (10.0 * (cfg.hook_bolt_sparks.clamp(0, 300) as f32 / 100.0)) as usize;
                    for i in 0..cnt {
                        let s = seed.wrapping_add(i as u32 * 29);
                        let a = hash01(s) * TAU;
                        self.sparks.spawn_spark(
                            grip.pos,
                            Vec2::new(a.cos(), a.sin())
                                * mix_f32(90.0, 240.0, hash01(s + 1))
                                * scale,
                            0.12,
                            0.0,
                            0.025,
                            mix_f32(0.2, 0.45, hash01(s + 2)),
                            mix_f32(2.5, 4.4, hash01(s + 3)) * scale,
                            0.6 * scale,
                            0.90 * grip.alpha,
                            0.0,
                            whiten(col, 0.28),
                            None,
                        );
                    }
                    self.sparks.add_burst(
                        grip.pos,
                        0.28,
                        10.0 * scale,
                        66.0 * scale,
                        0.68 * grip.alpha,
                        whiten(col, 0.25),
                        BurstStyle::Lightning,
                        hash01(seed) * TAU,
                        0.0,
                        seed,
                    );
                } else if style == HOOK_STYLE_RAINBOW {
                    let col = rainbow_color(self.states[cid].hue, 0.65);
                    self.sparks.add_burst(
                        grip.pos,
                        0.34,
                        8.0 * scale,
                        62.0 * scale,
                        0.72 * grip.alpha,
                        col,
                        BurstStyle::Rainbow,
                        self.states[cid].angle,
                        1.8,
                        seed,
                    );
                }
            }
            HookGripEvent::Charged => {
                let ring_col = super::theme_color(cfg, 0.0);
                self.sparks.add_burst(
                    grip.pos,
                    0.38,
                    14.0 * scale,
                    92.0 * scale,
                    0.72 * grip.alpha,
                    whiten(ring_col, 0.25),
                    burst_style_for_hook(style),
                    self.states[cid].angle,
                    self.states[cid].spin * 2.0,
                    seed,
                );
            }
            HookGripEvent::Release => {
                for l in &mut self.leaves {
                    if l.owner == Some(cid) {
                        l.owner = None;
                        l.vel = Vec2::new(l.angle.cos(), l.angle.sin()) * 90.0;
                    }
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
        let style = cfg.hook_style;
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;

        for (cid, grip) in grips.iter().enumerate() {
            let st = &mut self.states[cid];
            if grip.fade <= 0.0 {
                continue;
            }
            match style {
                HOOK_STYLE_WHIRLWIND => {
                    let spin_mul = cfg.hook_wind_spin.clamp(25, 300) as f32 / 100.0;
                    st.angle += st.spin * passed * mix_f32(3.2, 8.5, grip.charge) * spin_mul;
                    if grip.holding {
                        st.accum_b += passed
                            * 2.8
                            * (cfg.hook_wind_leaf_amount.clamp(0, 300) as f32 / 100.0);
                        if st.accum_b >= 1.0 {
                            st.accum_b -= 1.0;
                            push_leaves(
                                &mut self.leaves,
                                cid,
                                grip,
                                cfg,
                                1,
                                scale,
                                seed.wrapping_add(cid as u32 * 71),
                            );
                        }
                        st.accum_c +=
                            passed * 12.0 * (cfg.hook_wind_dust.clamp(0, 300) as f32 / 100.0);
                        while st.accum_c >= 1.0 {
                            st.accum_c -= 1.0;
                            let s = seed.wrapping_add(cid as u32 * 89 + (st.accum_c * 100.0) as u32);
                            let a = hash01(s) * TAU;
                            self.sparks.spawn_spark(
                                grip.pos
                                    + Vec2::new(a.cos(), a.sin())
                                        * mix_f32(8.0, 26.0, hash01(s + 1))
                                        * scale,
                                Vec2::new(-a.sin(), a.cos()) * st.spin * 75.0 * scale,
                                0.3,
                                0.0,
                                0.0,
                                mix_f32(0.4, 0.75, hash01(s + 2)),
                                2.8 * scale,
                                0.5 * scale,
                                0.6 * grip.alpha,
                                0.0,
                                whiten(super::packed_rgba(cfg.hook_wind_color), 0.3),
                                None,
                            );
                        }
                    }
                }
                HOOK_STYLE_RAINBOW => {
                    let speed = cfg.hook_rainbow_speed.clamp(25, 300) as f32 / 100.0;
                    st.angle += passed * mix_f32(1.5, 4.0, grip.charge) * speed;
                    st.hue = fract(st.hue + passed * 0.25 * speed);
                    if grip.holding {
                        let gl = cfg.hook_rainbow_glitter.clamp(0, 300) as f32 / 100.0;
                        st.accum_a += passed * mix_f32(10.0, 22.0, grip.charge) * gl;
                        while st.accum_a >= 1.0 {
                            st.accum_a -= 1.0;
                            let s = seed.wrapping_add(cid as u32 * 83 + (st.accum_a * 100.0) as u32);
                            let a = hash01(s) * TAU;
                            let c = rainbow_color(st.hue + hash01(s + 1), 0.68);
                            self.sparks.spawn_spark(
                                grip.pos
                                    + Vec2::new(a.cos(), a.sin())
                                        * mix_f32(6.0, 28.0, hash01(s + 2))
                                        * scale,
                                Vec2::new(
                                    hash_signed(s + 3) * 35.0,
                                    hash_signed(s + 4) * 35.0,
                                ) * scale,
                                0.35,
                                15.0,
                                0.015,
                                mix_f32(0.4, 0.8, hash01(s + 5)),
                                3.4 * scale,
                                0.6 * scale,
                                0.92 * grip.alpha,
                                0.0,
                                c,
                                None,
                            );
                        }
                    }
                }
                HOOK_STYLE_LIGHTNING => {
                    if grip.holding {
                        let col = super::packed_rgba(cfg.hook_bolt_color);
                        let sp = cfg.hook_bolt_sparks.clamp(0, 300) as f32 / 100.0;
                        st.accum_a += passed * mix_f32(6.0, 22.0, grip.charge) * sp;
                        while st.accum_a >= 1.0 {
                            st.accum_a -= 1.0;
                            let s = seed.wrapping_add(cid as u32 * 47 + (st.accum_a * 100.0) as u32);
                            let a = hash01(s) * TAU;
                            let dir = normalize(Vec2::new(a.cos(), a.sin()) * 0.7 + grip.dir);
                            self.sparks.spawn_spark(
                                grip.pos + Vec2::new(a.cos(), a.sin()) * hash01(s + 1) * 10.0 * scale,
                                dir * mix_f32(40.0, 155.0, hash01(s + 2)) * scale,
                                0.15,
                                0.0,
                                0.025,
                                mix_f32(0.2, 0.45, hash01(s + 3)),
                                mix_f32(2.2, 4.0, hash01(s + 4)) * scale,
                                0.5 * scale,
                                0.88 * grip.alpha,
                                0.0,
                                col,
                                None,
                            );
                        }
                    }
                }
                _ => {}
            }
        }

        self.leaves.retain_mut(|l| {
            l.life += passed;
            if l.life >= l.life_span {
                return false;
            }
            l.flutter_phase += passed * 7.0;
            if let Some(cid) = l.owner {
                let grip = &grips[cid];
                let spin = self.states[cid].spin;
                let orbit = mix_f32(26.0, 16.0, grip.charge) * scale;
                l.radius = orbit.max(l.radius + l.radial_speed * passed);
                let orbit_spin =
                    spin * mix_f32(3.0, 8.5, grip.charge) * (1.0 + 15.0 / (l.radius + 10.0));
                l.angle += orbit_spin * passed;
                l.pos = grip.pos
                    + Vec2::new(l.angle.cos(), l.angle.sin()) * l.radius
                    + Vec2::new(0.0, l.flutter_phase.sin() * 2.0 * scale);
                l.rotation += l.rotation_speed * passed;
            } else {
                l.vel.y += 240.0 * passed;
                l.vel *= 0.3_f32.powf(passed);
                l.pos += l.vel * passed;
                l.rotation += l.rotation_speed * passed;
            }
            true
        });

        self.sparks.update(passed);
    }

    pub fn render_tips(
        &self,
        gfx: &mut Graphics,
        grips: &[HookGrip; MAX_CLIENTS],
        cfg: &ExtentedConfig,
        textures: &HookMaskTextures,
        time_s: f32,
    ) {
        let style = cfg.hook_style;
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        let any_active = grips.iter().any(|g| g.fade > 0.0)
            || !self.leaves.is_empty()
            || self.sparks.has_any();
        if !any_active {
            return;
        }

        match style {
            HOOK_STYLE_WHIRLWIND => render_wind_tips(
                gfx,
                grips,
                &self.states,
                &self.leaves,
                &self.sparks,
                cfg,
                textures,
                scale,
                time_s,
            ),
            HOOK_STYLE_RAINBOW => {
                render_rainbow_tips(gfx, grips, &self.states, &self.sparks, cfg, scale, time_s);
            }
            HOOK_STYLE_LIGHTNING => {
                render_lightning_tips(gfx, grips, &self.sparks, cfg, scale, time_s);
            }
            _ => {}
        }
        gfx.blend_normal();
        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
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
        cfg: &ExtentedConfig,
        time_s: f32,
    ) {
        let style = cfg.hook_style;
        let scale = cfg.hook_size.clamp(50, 200) as f32 / 100.0;
        match style {
            HOOK_STYLE_WHIRLWIND => {
                render_wind_rope(gfx, cid, tee_pos, hook_pos, pulling, alpha, cfg, scale, time_s);
            }
            HOOK_STYLE_RAINBOW => {
                render_rainbow_rope(gfx, cid, tee_pos, hook_pos, pulling, alpha, cfg, scale, time_s);
            }
            HOOK_STYLE_LIGHTNING => {
                render_lightning_rope(gfx, cid, tee_pos, hook_pos, alpha, cfg, scale, time_s);
            }
            _ => {}
        }
        gfx.blend_normal();
    }
}

fn push_leaves(
    leaves: &mut Vec<Leaf>,
    cid: usize,
    grip: &HookGrip,
    cfg: &ExtentedConfig,
    count: usize,
    scale: f32,
    seed: u32,
) {
    let base = super::packed_rgba(cfg.hook_wind_color);
    for i in 0..count {
        if leaves.len() >= 40 {
            break;
        }
        let s = seed.wrapping_add(i as u32 * 37);
        let ang = hash01(s) * TAU;
        let rad = mix_f32(22.0, 42.0, hash01(s + 1)) * scale;
        leaves.push(Leaf {
            owner: Some(cid),
            pos: grip.pos + Vec2::new(ang.cos(), ang.sin()) * rad,
            vel: Vec2::new(0.0, 0.0),
            angle: ang,
            radius: rad,
            radial_speed: -mix_f32(8.0, 22.0, hash01(s + 2)) * scale,
            rotation: hash01(s + 3) * TAU,
            rotation_speed: hash_signed(s + 4) * 5.0,
            flutter_phase: hash01(s + 5) * TAU,
            size: mix_f32(7.0, 12.0, hash01(s + 6)) * scale,
            life: 0.0,
            life_span: mix_f32(0.8, 1.4, hash01(s + 7)),
            color: whiten(base, 0.25),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn render_wind_tips(
    gfx: &mut Graphics,
    grips: &[HookGrip; MAX_CLIENTS],
    states: &[GripStyleState; MAX_CLIENTS],
    leaves: &[Leaf],
    dust: &GlowSparkPool,
    cfg: &ExtentedConfig,
    textures: &HookMaskTextures,
    scale: f32,
    time_s: f32,
) {
    let tint = super::packed_rgba(cfg.hook_wind_color);
    let opacity = cfg.hook_wind_opacity.clamp(10, 100) as f32 / 100.0;
    let density = cfg.hook_wind_density.clamp(25, 300) as f32 / 100.0;
    let spin_spd = cfg.hook_wind_spin.clamp(25, 300) as f32 / 100.0;
    let thick = cfg.hook_wind_thickness.clamp(25, 300) as f32 / 100.0;
    let eye_on = if cfg.hook_wind_eye != 0 { 1.0 } else { 0.0 };
    let quad_ratio = 2.0f32;

    gfx.blend_normal();
    for (i, g) in grips.iter().enumerate() {
        if g.fade <= 0.0 {
            continue;
        }
        let rad = mix_f32(28.0, 44.0, g.charge) * scale;
        let sz = rad * 2.0 * quad_ratio;
        let params = [
            time_s,
            g.charge,
            g.fade * opacity,
            eye_on,
            spin_spd,
            density,
            thick,
            0.0,
            states[i].angle,
            states[i].spin,
            quad_ratio,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        gfx.draw_fx_quad(
            FxShaderId::HookWind,
            QuadItem::new(g.pos.x, g.pos.y, sz, sz),
            0.0,
            ColorRgba::new(tint.r, tint.g, tint.b, g.alpha),
            params,
        );
    }

    dust.draw(gfx);

    if !leaves.is_empty() && textures.leaf.is_valid() {
        gfx.blend_normal();
        gfx.texture_set(textures.leaf);
        gfx.quads_begin();
        gfx.quads_set_subset(0.0, 0.0, 1.0, 1.0);
        for l in leaves {
            let fi = (l.life / 0.2).min(1.0);
            let fo = ((l.life_span - l.life) / 0.3).min(1.0);
            let flip = 0.35 + 0.65 * l.flutter_phase.cos().abs();
            gfx.set_color_rgba(l.color.r, l.color.g, l.color.b, fi * fo);
            gfx.quads_set_rotation(l.rotation);
            gfx.quads_draw(&mut [QuadItem::new(l.pos.x, l.pos.y, l.size, l.size * flip)]);
        }
        gfx.quads_end();
        gfx.quads_set_rotation(0.0);
    }
}

fn render_rainbow_tips(
    gfx: &mut Graphics,
    grips: &[HookGrip; MAX_CLIENTS],
    states: &[GripStyleState; MAX_CLIENTS],
    glitter: &GlowSparkPool,
    cfg: &ExtentedConfig,
    scale: f32,
    time_s: f32,
) {
    let rays_on = if cfg.hook_rainbow_rays != 0 { 1.0 } else { 0.0 };
    let quad_ratio = 2.4f32;

    gfx.blend_additive();
    for (i, g) in grips.iter().enumerate() {
        if g.fade <= 0.0 {
            continue;
        }
        let st = &states[i];
        let open = (g.hold_time / 0.18).min(1.0);
        let rad = mix_f32(22.0, 34.0, g.charge) * scale;
        let sz = rad * 2.0 * quad_ratio;
        let params = [
            time_s,
            g.charge,
            g.fade,
            rays_on,
            st.angle,
            st.hue,
            open,
            0.0,
            quad_ratio,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        gfx.draw_fx_quad(
            FxShaderId::HookRainbow,
            QuadItem::new(g.pos.x, g.pos.y, sz, sz),
            0.0,
            ColorRgba::new(1.0, 1.0, 1.0, g.alpha),
            params,
        );
    }

    glitter.draw(gfx);
}

fn render_lightning_tips(
    gfx: &mut Graphics,
    grips: &[HookGrip; MAX_CLIENTS],
    sparks: &GlowSparkPool,
    cfg: &ExtentedConfig,
    scale: f32,
    time_s: f32,
) {
    let col = super::packed_rgba(cfg.hook_bolt_color);
    let jitter = cfg.hook_bolt_jitter.clamp(25, 300) as f32 / 100.0;
    let arcs_on = if cfg.hook_bolt_arc != 0 { 1.0 } else { 0.0 };
    let quad_ratio = 2.2f32;

    gfx.blend_additive();
    for g in grips {
        if g.fade <= 0.0 {
            continue;
        }
        let rad = mix_f32(26.0, 46.0, g.charge) * scale;
        let sz = rad * 2.0 * quad_ratio;
        let params = [
            time_s,
            g.charge,
            g.fade,
            arcs_on,
            jitter,
            quad_ratio,
            scale,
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
        gfx.draw_fx_quad(
            FxShaderId::HookLightning,
            QuadItem::new(g.pos.x, g.pos.y, sz, sz),
            0.0,
            ColorRgba::new(col.r, col.g, col.b, g.alpha),
            params,
        );
    }

    sparks.draw(gfx);
}

#[allow(clippy::too_many_arguments)]
fn render_wind_rope(
    gfx: &mut Graphics,
    cid: usize,
    tee_pos: Vec2,
    hook_pos: Vec2,
    pulling: bool,
    alpha: f32,
    cfg: &ExtentedConfig,
    scale: f32,
    time_s: f32,
) {
    let tint = super::packed_rgba(cfg.hook_wind_color);
    let spin_spd = cfg.hook_wind_spin.clamp(25, 300) as f32 / 100.0;
    let density = cfg.hook_wind_density.clamp(25, 300) as f32 / 100.0;
    let thick = cfg.hook_wind_thickness.clamp(25, 300) as f32 / 100.0;
    let opacity = cfg.hook_wind_opacity.clamp(10, 100) as f32 / 100.0;
    let flow = if pulling { 1.0 } else { -1.0 };

    gfx.blend_normal();
    let params = [
        0.0,
        0.0,
        0.0,
        0.0,
        time_s + cid as f32 * 1.13,
        spin_spd,
        flow,
        1.0,
        density,
        thick,
        scale,
        opacity,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    draw_fx_beam(
        gfx,
        FxShaderId::HookWind,
        hook_pos,
        tee_pos,
        24.0 * scale,
        26.0 * scale * thick.max(0.75),
        ColorRgba::new(tint.r, tint.g, tint.b, alpha),
        params,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_rainbow_rope(
    gfx: &mut Graphics,
    cid: usize,
    tee_pos: Vec2,
    hook_pos: Vec2,
    pulling: bool,
    alpha: f32,
    cfg: &ExtentedConfig,
    scale: f32,
    time_s: f32,
) {
    let speed = cfg.hook_rainbow_speed.clamp(25, 300) as f32 / 100.0;
    let ribbon_w = cfg.hook_rainbow_width.clamp(50, 250) as f32 / 100.0;
    let flow = if pulling { 1.0 } else { -1.0 };

    gfx.blend_additive();
    let params = [
        0.0,
        0.0,
        0.0,
        0.0,
        time_s + cid as f32 * 1.37,
        speed,
        flow,
        1.0,
        ribbon_w,
        scale,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    draw_fx_beam(
        gfx,
        FxShaderId::HookRainbow,
        hook_pos,
        tee_pos,
        28.0 * scale,
        24.0 * scale * ribbon_w.max(0.8),
        ColorRgba::new(1.0, 1.0, 1.0, alpha),
        params,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_lightning_rope(
    gfx: &mut Graphics,
    cid: usize,
    tee_pos: Vec2,
    hook_pos: Vec2,
    alpha: f32,
    cfg: &ExtentedConfig,
    scale: f32,
    time_s: f32,
) {
    let col = super::packed_rgba(cfg.hook_bolt_color);
    let jitter = cfg.hook_bolt_jitter.clamp(25, 300) as f32 / 100.0;
    let forks = cfg.hook_bolt_branches.clamp(0, 6) as f32;

    gfx.blend_additive();
    let params = [
        0.0,
        0.0,
        0.0,
        0.0,
        time_s,
        jitter,
        forks,
        1.0,
        scale,
        cid as f32,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    draw_fx_beam(
        gfx,
        FxShaderId::HookLightning,
        hook_pos,
        tee_pos,
        16.0 * scale,
        (22.0 + 11.5 * jitter) * scale,
        ColorRgba::new(col.r, col.g, col.b, alpha),
        params,
    );
}
