//! World-space tee freeze animations (snowflakes, ice crystals, frost nova)
//! and translucent frozen ice block encasing frozen tees/ninjas.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, clamp_f32, mix_f32};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};
use renet_protocol::system::MAX_CLIENTS;

use super::info_panel::unpack_hsla_color;
use super::vector_fx::{
    draw_vector_snowflake, emit_diamond, emit_polygon_ring, emit_segment_quad, hash01, mix_white,
};
use crate::config::ExtentedConfig;

pub const FREEZE_ANIM_OFF: i32 = 0;
pub const FREEZE_ANIM_SNOWFLAKES: i32 = 1;
pub const FREEZE_ANIM_CRYSTALS: i32 = 2;
pub const FREEZE_ANIM_FROST_NOVA: i32 = 3;

pub const FREEZE_TARGET_OWN: i32 = 0;
pub const FREEZE_TARGET_ALL: i32 = 1;

pub const DEFAULT_ICE_BLOCK_COLOR: u32 = 9_103_560;

const MAX_FREEZE_PARTICLES: usize = 256;
const MAX_FROST_RINGS: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FreezeParticleKind {
    Snowflake,
    Crystal,
    FrostSpark,
}

#[derive(Clone, Copy)]
struct FreezeParticle {
    kind: FreezeParticleKind,
    pos: Vec2,
    vel: Vec2,
    rot: f32,
    spin: f32,
    size: f32,
    life: f32,
    life_span: f32,
    color: ColorRgba,
}

#[derive(Clone, Copy)]
struct FrostRing {
    pos: Vec2,
    life: f32,
    life_span: f32,
    max_radius: f32,
    color: ColorRgba,
}

#[derive(Clone, Copy, Default)]
struct ClientFreezeState {
    initialized: bool,
    was_frozen: bool,
    emit_accum: f32,
    ice_appear: f32,
}

/// Manages freeze/unfreeze particle transitions and ambient frozen tee effects.
pub struct FreezeWorldFxTracker {
    clients: Vec<ClientFreezeState>,
    particles: Vec<FreezeParticle>,
    rings: Vec<FrostRing>,
    seed: u32,
}

impl Default for FreezeWorldFxTracker {
    fn default() -> Self {
        Self {
            clients: vec![ClientFreezeState::default(); MAX_CLIENTS as usize],
            particles: Vec::with_capacity(MAX_FREEZE_PARTICLES),
            rings: Vec::with_capacity(MAX_FROST_RINGS),
            seed: 1,
        }
    }
}

impl FreezeWorldFxTracker {
    pub fn reset(&mut self) {
        self.clients.fill(ClientFreezeState::default());
        self.particles.clear();
        self.rings.clear();
    }

    pub fn clear_client(&mut self, client_id: usize) {
        if let Some(st) = self.clients.get_mut(client_id) {
            *st = ClientFreezeState::default();
        }
    }

    pub fn step(&mut self, dt_s: f32) {
        let dt = dt_s.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        for p in &mut self.particles {
            p.life += dt;
            p.pos += p.vel * dt;
            p.vel *= (1.0 - 1.8 * dt).max(0.2);
            if p.kind == FreezeParticleKind::Snowflake {
                p.vel.y += 28.0 * dt;
            }
            p.rot += p.spin * dt;
        }
        self.particles.retain(|p| p.life < p.life_span);

        for r in &mut self.rings {
            r.life += dt;
        }
        self.rings.retain(|r| r.life < r.life_span);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn observe_client(
        &mut self,
        client_id: usize,
        cfg: &ExtentedConfig,
        pos: Vec2,
        is_own: bool,
        alive: bool,
        frozen: bool,
        dt_s: f32,
    ) {
        if client_id >= self.clients.len() {
            return;
        }
        let any_enabled = cfg.freeze_anim_style != FREEZE_ANIM_OFF || cfg.frozen_ice_block != 0;
        if !alive || !any_enabled {
            self.clients[client_id] = ClientFreezeState::default();
            return;
        }
        let anim_target_ok = cfg.freeze_anim_style != FREEZE_ANIM_OFF
            && (cfg.freeze_anim_target == FREEZE_TARGET_ALL || is_own);
        let dt = dt_s.clamp(0.0, 0.1);
        let prev = self.clients[client_id];
        if !prev.initialized {
            self.clients[client_id].initialized = true;
            self.clients[client_id].was_frozen = frozen;
            self.clients[client_id].ice_appear = if frozen { 1.0 } else { 0.0 };
            return;
        }

        if frozen {
            if !prev.was_frozen {
                self.clients[client_id].ice_appear = if cfg.frozen_ice_block_anim != 0 {
                    0.0
                } else {
                    1.0
                };
            } else if cfg.frozen_ice_block_anim == 0 {
                self.clients[client_id].ice_appear = 1.0;
            } else {
                self.clients[client_id].ice_appear = (prev.ice_appear + dt * 3.6).min(1.0);
            }
        } else {
            self.clients[client_id].ice_appear = 0.0;
        }

        if !anim_target_ok {
            self.clients[client_id].was_frozen = frozen;
            self.clients[client_id].emit_accum = 0.0;
            return;
        }

        let inten = cfg.freeze_anim_intensity.clamp(30, 200) as f32 / 100.0;
        if !prev.was_frozen && frozen {
            self.emit_enter_burst(cfg.freeze_anim_style, pos, inten);
            self.clients[client_id].emit_accum = 0.0;
        } else if prev.was_frozen && !frozen {
            self.emit_exit_burst(cfg.freeze_anim_style, pos, inten);
            self.clients[client_id].emit_accum = 0.0;
        } else if frozen && dt > 0.0 {
            let rate = match cfg.freeze_anim_style {
                FREEZE_ANIM_SNOWFLAKES => 9.0,
                FREEZE_ANIM_CRYSTALS => 7.0,
                _ => 6.0,
            } * inten;
            let mut accum = prev.emit_accum + dt * rate;
            while accum >= 1.0 {
                accum -= 1.0;
                self.emit_ambient_particle(cfg.freeze_anim_style, pos, inten);
            }
            self.clients[client_id].emit_accum = accum;
        }
        self.clients[client_id].was_frozen = frozen;
    }

    pub fn ice_appear_for(&self, client_id: usize, cfg: &ExtentedConfig) -> f32 {
        if cfg.frozen_ice_block_anim == 0 {
            return 1.0;
        }
        self.clients
            .get(client_id)
            .map_or(1.0, |st| st.ice_appear.clamp(0.0, 1.0))
    }

    pub fn render(&self, gfx: &mut Graphics) {
        if self.particles.is_empty() && self.rings.is_empty() {
            return;
        }
        gfx.texture_clear();
        gfx.blend_additive();
        gfx.quads_begin();

        for r in &self.rings {
            let t = (r.life / r.life_span).clamp(0.0, 1.0);
            let fade = (1.0 - t) * (1.0 - t);
            let outer = mix_f32(12.0, r.max_radius, 1.0 - (1.0 - t) * (1.0 - t));
            let inner = (outer - mix_f32(5.0, 1.8, t)).max(1.0);
            emit_polygon_ring(
                gfx,
                r.pos,
                inner,
                outer,
                20,
                t * 1.4,
                ColorRgba::new(r.color.r, r.color.g, r.color.b, r.color.a * fade),
            );
        }

        for p in &self.particles {
            let t = (p.life / p.life_span).clamp(0.0, 1.0);
            let fade = if t < 0.12 {
                t / 0.12
            } else {
                1.0 - ((t - 0.12) / 0.88).powf(1.4)
            };
            let a = (p.color.a * fade).clamp(0.0, 1.0);
            if a <= 0.005 {
                continue;
            }
            match p.kind {
                FreezeParticleKind::Snowflake => {
                    let r = p.size * mix_f32(1.0, 0.78, t);
                    draw_vector_snowflake(
                        gfx,
                        p.pos,
                        r,
                        p.rot,
                        (r * 0.13).max(0.75),
                        ColorRgba::new(p.color.r, p.color.g, p.color.b, a * 0.48),
                        mix_white(p.color, 0.75, a),
                    );
                }
                FreezeParticleKind::Crystal => {
                    let len = p.size * mix_f32(1.05, 0.45, t);
                    gfx.set_color(ColorRgba::new(p.color.r, p.color.g, p.color.b, a * 0.55));
                    emit_diamond(gfx, p.pos, p.rot, len * 1.28, len * 0.46);
                    gfx.set_color(mix_white(p.color, 0.72, a));
                    emit_diamond(gfx, p.pos, p.rot, len, len * 0.28);
                }
                FreezeParticleKind::FrostSpark => {
                    let r = p.size * (1.0 - t * 0.5);
                    gfx.set_color(ColorRgba::new(p.color.r, p.color.g, p.color.b, a * 0.5));
                    gfx.draw_circle(p.pos.x, p.pos.y, r * 1.4, 8);
                    gfx.set_color(mix_white(p.color, 0.85, a));
                    gfx.draw_circle(p.pos.x, p.pos.y, r * 0.6, 8);
                }
            }
        }

        gfx.quads_end();
        gfx.blend_normal();
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    }

    fn next_rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(1);
        hash01(self.seed.wrapping_mul(16_645_25))
    }

    fn push_particle(&mut self, p: FreezeParticle) {
        if self.particles.len() >= MAX_FREEZE_PARTICLES {
            self.particles.remove(0);
        }
        self.particles.push(p);
    }

    fn push_ring(&mut self, r: FrostRing) {
        if self.rings.len() >= MAX_FROST_RINGS {
            self.rings.remove(0);
        }
        self.rings.push(r);
    }

    fn emit_enter_burst(&mut self, style: i32, pos: Vec2, inten: f32) {
        let count = match style {
            FREEZE_ANIM_FROST_NOVA => (16.0 * inten).round() as usize,
            FREEZE_ANIM_CRYSTALS => (11.0 * inten).round() as usize,
            _ => (13.0 * inten).round() as usize,
        }
        .clamp(4, 28);

        if style == FREEZE_ANIM_FROST_NOVA || style == FREEZE_ANIM_CRYSTALS {
            self.push_ring(FrostRing {
                pos,
                life: 0.0,
                life_span: if style == FREEZE_ANIM_FROST_NOVA { 0.48 } else { 0.36 },
                max_radius: if style == FREEZE_ANIM_FROST_NOVA { 68.0 } else { 52.0 },
                color: ColorRgba::new(0.58, 0.90, 1.0, 0.78),
            });
        }

        for i in 0..count {
            let ang = (i as f32 / count as f32) * TAU + (self.next_rand() - 0.5) * 0.45;
            let spd = mix_f32(55.0, 155.0, self.next_rand());
            let kind = match style {
                FREEZE_ANIM_CRYSTALS => FreezeParticleKind::Crystal,
                FREEZE_ANIM_FROST_NOVA if i % 2 == 0 => FreezeParticleKind::Crystal,
                FREEZE_ANIM_FROST_NOVA => FreezeParticleKind::Snowflake,
                _ => FreezeParticleKind::Snowflake,
            };
            let r_off = mix_f32(4.0, 14.0, self.next_rand());
            let dir = Vec2::new(ang.cos(), ang.sin());
            let rot = if kind == FreezeParticleKind::Crystal { ang } else { self.next_rand() * TAU };
            let spin = (self.next_rand() - 0.5) * 4.5;
            let size = if kind == FreezeParticleKind::Crystal {
                mix_f32(6.5, 11.5, self.next_rand())
            } else {
                mix_f32(4.5, 8.0, self.next_rand())
            };
            let life_span = mix_f32(0.45, 0.85, self.next_rand());
            self.push_particle(FreezeParticle {
                kind,
                pos: pos + dir * r_off,
                vel: dir * spd,
                rot,
                spin,
                size,
                life: 0.0,
                life_span,
                color: ColorRgba::new(0.62, 0.92, 1.0, 0.92),
            });
        }
    }

    fn emit_exit_burst(&mut self, style: i32, pos: Vec2, inten: f32) {
        let count = (8.0 * inten).round().clamp(4.0, 16.0) as usize;
        for i in 0..count {
            let ang = (i as f32 / count as f32) * TAU + (self.next_rand() - 0.5) * 0.5;
            let dir = Vec2::new(ang.cos(), ang.sin());
            let spd = mix_f32(70.0, 175.0, self.next_rand());
            let kind = if style == FREEZE_ANIM_SNOWFLAKES {
                FreezeParticleKind::Snowflake
            } else {
                FreezeParticleKind::Crystal
            };
            let r = self.next_rand();
            let spin = (self.next_rand() - 0.5) * 5.0;
            let size = mix_f32(4.2, 8.2, self.next_rand());
            let life_span = mix_f32(0.28, 0.52, self.next_rand());
            self.push_particle(FreezeParticle {
                kind,
                pos: pos + dir * 10.0,
                vel: dir * spd,
                rot: if kind == FreezeParticleKind::Crystal { ang } else { r * TAU },
                spin,
                size,
                life: 0.0,
                life_span,
                color: ColorRgba::new(0.75, 0.96, 1.0, 0.95),
            });
        }
    }

    fn emit_ambient_particle(&mut self, style: i32, pos: Vec2, _inten: f32) {
        let ang = self.next_rand() * TAU;
        let dist = mix_f32(12.0, 26.0, self.next_rand());
        let dir = Vec2::new(ang.cos(), ang.sin());
        let kind = match style {
            FREEZE_ANIM_CRYSTALS => FreezeParticleKind::Crystal,
            FREEZE_ANIM_FROST_NOVA => {
                if self.next_rand() > 0.45 {
                    FreezeParticleKind::Snowflake
                } else {
                    FreezeParticleKind::FrostSpark
                }
            }
            _ => FreezeParticleKind::Snowflake,
        };
        let vel = Vec2::new((self.next_rand() - 0.5) * 26.0, mix_f32(-18.0, 12.0, self.next_rand()));
        let rot = if kind == FreezeParticleKind::Crystal {
            ang
        } else {
            self.next_rand() * TAU
        };
        let spin = (self.next_rand() - 0.5) * 3.2;
        let size = match kind {
            FreezeParticleKind::Snowflake => mix_f32(4.0, 6.8, self.next_rand()),
            FreezeParticleKind::Crystal => mix_f32(4.5, 7.5, self.next_rand()),
            FreezeParticleKind::FrostSpark => mix_f32(2.0, 3.8, self.next_rand()),
        };
        let life_span = mix_f32(0.55, 1.05, self.next_rand());
        self.push_particle(FreezeParticle {
            kind,
            pos: pos + dir * dist,
            vel,
            rot,
            spin,
            size,
            life: 0.0,
            life_span,
            color: ColorRgba::new(0.65, 0.92, 1.0, 0.78),
        });
    }
}

/// Returns true when vanilla `freezing_flakes` should be hidden because custom freeze FX is active.
pub fn should_hide_vanilla_freeze_flakes(cfg: &ExtentedConfig, is_own: bool) -> bool {
    cfg.freeze_anim_style != FREEZE_ANIM_OFF
        && cfg.freeze_anim_hide_vanilla != 0
        && (cfg.freeze_anim_target == FREEZE_TARGET_ALL || is_own)
}

/// Renders a translucent ice cube around a frozen tee (works for both ninja and kept player skins).
#[allow(clippy::too_many_arguments)]
pub fn render_frozen_ice_block(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    client_id: i32,
    is_own: bool,
    pos: Vec2,
    tee_size: f32,
    alpha: f32,
    crack_progress: f32,
    appear: f32,
    time_s: f32,
) {
    if cfg.frozen_ice_block == 0 {
        return;
    }
    if cfg.frozen_ice_block_target != FREEZE_TARGET_ALL && !is_own {
        return;
    }

    let appear_t = clamp_f32(appear, 0.0, 1.0);
    if appear_t <= 0.002 {
        return;
    }

    let ice_alpha = (alpha * (cfg.frozen_ice_block_alpha.clamp(25, 95) as f32 / 100.0)).clamp(0.0, 1.0);
    if ice_alpha <= 0.01 {
        return;
    }

    let size_mul = cfg.frozen_ice_block_size.clamp(85, 140) as f32 / 100.0;
    let block_size = tee_size * 0.92 * size_mul;
    let col = unpack_hsla_color(cfg.frozen_ice_block_color, ice_alpha);
    let cracks_on = cfg.frozen_ice_block_cracks != 0;

    if gfx.supports_fx_shaders() {
        gfx.blend_normal();
        let params = [
            time_s,
            if cracks_on { 1.0 } else { 0.0 },
            clamp_f32(crack_progress, 0.0, 1.0),
            (client_id.max(0) as f32) * 1.37 + 0.5,
            appear_t,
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
            0.0,
        ];
        gfx.draw_fx_quad(
            FxShaderId::IceBlock,
            QuadItem::new(pos.x, pos.y, block_size * 1.18, block_size * 1.20),
            0.0,
            col,
            params,
        );
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
        return;
    }

    // OpenGL procedural translucent faceted ice cube fallback expanding outward from tee center
    let ease = 1.0 - (1.0 - appear_t).powi(2);
    let half = block_size * 0.48 * mix_f32(0.18, 1.0, ease);
    let left = pos.x - half;
    let top = pos.y - half;
    let side = half * 2.0;
    let vis_alpha = ice_alpha * (0.35 + 0.65 * ease);

    gfx.texture_clear();
    gfx.blend_normal();
    gfx.quads_begin();
    // Translucent ice body
    gfx.set_color_rgba(col.r, col.g, col.b, vis_alpha * 0.52);
    gfx.quads_draw_tl(&[QuadItem::new(left, top, side, side)]);

    // Diagonal specular shine band + top/left frost bevel
    let shine = mix_white(col, 0.78, vis_alpha * 0.65);
    emit_segment_quad(
        gfx,
        Vec2::new(left + side * 0.14, top + side * 0.24),
        Vec2::new(left + side * 0.56, top + side * 0.68),
        side * 0.14,
        ColorRgba::new(shine.r, shine.g, shine.b, shine.a * 0.55),
    );
    emit_segment_quad(
        gfx,
        Vec2::new(left, top + 1.0),
        Vec2::new(left + side, top + 1.0),
        2.2,
        shine,
    );
    emit_segment_quad(
        gfx,
        Vec2::new(left + 1.0, top),
        Vec2::new(left + 1.0, top + side),
        2.2,
        shine,
    );
    let deep = ColorRgba::new(col.r * 0.55, col.g * 0.78, col.b, vis_alpha * 0.85);
    emit_segment_quad(
        gfx,
        Vec2::new(left, top + side - 1.0),
        Vec2::new(left + side, top + side - 1.0),
        2.2,
        deep,
    );
    emit_segment_quad(
        gfx,
        Vec2::new(left + side - 1.0, top),
        Vec2::new(left + side - 1.0, top + side),
        2.2,
        deep,
    );

    if cracks_on {
        let crack_col = ColorRgba::new(0.95, 0.99, 1.0, vis_alpha * (0.45 + 0.45 * crack_progress));
        emit_segment_quad(
            gfx,
            Vec2::new(left + side * 0.08, top + side * 0.14),
            Vec2::new(left + side * 0.34, top + side * 0.32),
            1.4,
            crack_col,
        );
        emit_segment_quad(
            gfx,
            Vec2::new(left + side * 0.88, top + side * 0.84),
            Vec2::new(left + side * 0.62, top + side * 0.64),
            1.4,
            crack_col,
        );
    }

    gfx.quads_end();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    let _ = PI;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freeze_world_fx_spawns_on_enter_and_exit_for_target() {
        let mut tracker = FreezeWorldFxTracker::default();
        let cfg = ExtentedConfig {
            freeze_anim_style: FREEZE_ANIM_CRYSTALS,
            freeze_anim_target: FREEZE_TARGET_OWN,
            ..ExtentedConfig::default()
        };
        tracker.observe_client(0, &cfg, Vec2::new(100.0, 100.0), true, true, false, 0.016);
        assert!(tracker.particles.is_empty());

        tracker.observe_client(0, &cfg, Vec2::new(100.0, 100.0), true, true, true, 0.016);
        assert!(!tracker.particles.is_empty());
        assert_eq!(tracker.rings.len(), 1);

        let before_exit = tracker.particles.len();
        tracker.observe_client(0, &cfg, Vec2::new(100.0, 100.0), true, true, false, 0.016);
        assert!(tracker.particles.len() > before_exit);

        // Other player ignored when target is OWN
        let prev_len = tracker.particles.len();
        tracker.observe_client(1, &cfg, Vec2::new(200.0, 100.0), false, true, false, 0.016);
        tracker.observe_client(1, &cfg, Vec2::new(200.0, 100.0), false, true, true, 0.016);
        assert_eq!(tracker.particles.len(), prev_len);
    }

    #[test]
    fn ice_cube_appear_animates_outward_when_enabled() {
        let mut tracker = FreezeWorldFxTracker::default();
        let mut cfg = ExtentedConfig {
            frozen_ice_block: 1,
            frozen_ice_block_anim: 1,
            ..ExtentedConfig::default()
        };
        tracker.observe_client(0, &cfg, Vec2::new(50.0, 50.0), true, true, false, 0.016);
        tracker.observe_client(0, &cfg, Vec2::new(50.0, 50.0), true, true, true, 0.016);
        assert_eq!(tracker.ice_appear_for(0, &cfg), 0.0);

        tracker.observe_client(0, &cfg, Vec2::new(50.0, 50.0), true, true, true, 0.1);
        let mid = tracker.ice_appear_for(0, &cfg);
        assert!(mid > 0.2 && mid < 0.8);

        for _ in 0..5 {
            tracker.observe_client(0, &cfg, Vec2::new(50.0, 50.0), true, true, true, 0.1);
        }
        assert_eq!(tracker.ice_appear_for(0, &cfg), 1.0);

        cfg.frozen_ice_block_anim = 0;
        assert_eq!(tracker.ice_appear_for(0, &cfg), 1.0);
    }

    #[test]
    fn hide_vanilla_flakes_respects_style_and_target() {
        let mut cfg = ExtentedConfig::default();
        assert!(!should_hide_vanilla_freeze_flakes(&cfg, true));
        cfg.freeze_anim_style = FREEZE_ANIM_SNOWFLAKES;
        cfg.freeze_anim_hide_vanilla = 1;
        cfg.freeze_anim_target = FREEZE_TARGET_OWN;
        assert!(should_hide_vanilla_freeze_flakes(&cfg, true));
        assert!(!should_hide_vanilla_freeze_flakes(&cfg, false));
    }
}
