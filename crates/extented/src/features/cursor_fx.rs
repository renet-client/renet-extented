//! Game cursor trail and game/menu cursor click burst effects (`re_cursor_*`, `re_menu_cursor_*`).

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, distance, length, normalize};
use renet_graphics::{ColorRgba, FxShaderId, Graphics, QuadItem};
use renet_ui::color::{ColorHsla, hsl_to_rgb};

use super::info_panel::unpack_hsla_color;
use super::tee_tail::{
    TEE_TAIL_COLOR_RGB, TEE_TAIL_COLOR_SPEED, TEE_TAIL_COLOR_TEE, TEE_TAIL_STYLE_CONSTELLATION,
    TEE_TAIL_STYLE_HELIX, TEE_TAIL_STYLE_NEON_GLOW, TEE_TAIL_STYLE_NEW_YEAR,
    TEE_TAIL_STYLE_PLASMA_ORBS, TEE_TAIL_STYLE_SPARKLE_PIXELS, TrailNode, TrailRenderParams,
    compute_seamless_edges, render_trail_nodes_with_style, should_skip_segment,
};
use super::vector_fx::{
    draw_vector_snowflake, draw_vector_star, emit_diamond, emit_polygon_ring, emit_rotated_quad,
    emit_segment_quad, hash01, mix_white,
};
use crate::config::ExtentedConfig;

pub const CURSOR_CLICK_STYLE_RIPPLE: i32 = 0;
pub const CURSOR_CLICK_STYLE_NOVA: i32 = 1;
pub const CURSOR_CLICK_STYLE_SPARKLES: i32 = 2;
pub const CURSOR_CLICK_STYLE_MAGIC_CIRCLE: i32 = 3;
pub const CURSOR_CLICK_STYLE_STARS: i32 = 4;
pub const CURSOR_CLICK_STYLE_NEW_YEAR: i32 = 5;

pub const CURSOR_CLICK_COLOR_SOLID: i32 = 0;
pub const CURSOR_CLICK_COLOR_TEE: i32 = 1;
pub const CURSOR_CLICK_COLOR_RGB: i32 = 2;

pub const DEFAULT_CURSOR_FX_COLOR: u32 = (132 << 16) | (240 << 8) | 160;

/// Returns the calibrated effect origin offset relative to the centered game cursor sprite.
pub fn game_cursor_center_offset(cfg: &ExtentedConfig, sprite_w: f32, sprite_h: f32) -> Vec2 {
    Vec2::new(
        (cfg.cursor_center_x.clamp(-100, 100) as f32 / 200.0) * sprite_w,
        (cfg.cursor_center_y.clamp(-100, 100) as f32 / 200.0) * sprite_h,
    )
}

/// Returns the calibrated effect origin offset relative to the menu cursor anchor (`pos`).
///
/// The standard arrow cursor (`menu_tee_cursor == 0`) is anchored at its top-left corner,
/// whereas the tee cursor (`menu_tee_cursor != 0`) is anchored at its center.
pub fn menu_cursor_center_offset(cfg: &ExtentedConfig, size: f32) -> Vec2 {
    let nx = cfg.menu_cursor_center_x.clamp(-100, 100) as f32 / 200.0;
    let ny = cfg.menu_cursor_center_y.clamp(-100, 100) as f32 / 200.0;
    if cfg.menu_tee_cursor != 0 {
        Vec2::new(nx * size, ny * size)
    } else {
        Vec2::new((0.5 + nx) * size, (0.5 + ny) * size)
    }
}

const MAX_TRAIL_SAMPLES: usize = 96;
const MAX_SUBDIV_STEPS: usize = 12;
const TRAIL_SUBDIV_STEP: f32 = 18.0;
const TRAIL_TELEPORT_RESET_DIST: f32 = 900.0;
const TRAIL_MIN_RECORD_DIST: f32 = 2.0;
const MAX_CLICK_BURSTS: usize = 32;

#[derive(Clone, Copy, Debug)]
struct CursorTrailSample {
    offset: Vec2,
    age_s: f32,
    speed: f32,
    sample_id: i32,
}

/// Smooth frame-rate-independent cursor trail tracker for the in-game cursor.
#[derive(Clone, Debug, Default)]
pub struct GameCursorTrailTracker {
    samples: VecDeque<CursorTrailSample>,
    last_offset: Option<Vec2>,
    elapsed_s: f32,
    next_sample_id: i32,
}

impl GameCursorTrailTracker {
    pub fn reset(&mut self) {
        self.samples.clear();
        self.last_offset = None;
        self.elapsed_s = 0.0;
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    /// Advances trail lifetimes, records `offset`, and renders behind the cursor sprite.
    pub fn step_and_render(
        &mut self,
        gfx: &mut Graphics,
        cfg: &ExtentedConfig,
        center: Vec2,
        cursor_offset: Vec2,
        tee_color: ColorRgba,
        alpha_mul: f32,
        dt_s: f32,
    ) {
        if cfg.cursor_trail == 0 {
            if !self.samples.is_empty() || self.last_offset.is_some() {
                self.reset();
            }
            return;
        }

        let dt = dt_s.clamp(0.0, 0.05);
        self.elapsed_s += dt;
        let max_age_s = (cfg.cursor_trail_length.clamp(5, 100) as f32) * 0.01;
        for sample in &mut self.samples {
            sample.age_s += dt;
        }
        while self
            .samples
            .back()
            .is_some_and(|tail| tail.age_s >= max_age_s)
        {
            self.samples.pop_back();
        }

        self.push_offset(cursor_offset, dt);
        if self.samples.len() < 3 {
            return;
        }

        let mut nodes = self.build_nodes(cfg, center, cursor_offset, tee_color, alpha_mul, max_age_s);
        if nodes.len() < 3 {
            return;
        }

        let time_ticks = self.elapsed_s * 50.0;
        if cfg.cursor_fx_legacy_fx == 0 && gfx.supports_fx_shaders() {
            render_vulkan_cursor_trail(gfx, cfg, time_ticks, &mut nodes);
            return;
        }
        let spread_mul = cfg.cursor_trail_sparkle_spread.clamp(20, 250) as f32 / 100.0;
        let params = TrailRenderParams {
            style: cfg.cursor_trail_style,
            width: cfg.cursor_trail_width,
            taper: cfg.cursor_trail_taper != 0,
            sparkle_density: cfg.cursor_trail_sparkle_density,
            sparkle_size: cfg.cursor_trail_sparkle_size,
            sparkle_spread: cfg.cursor_trail_sparkle_spread,
            sparkle_speed: cfg.cursor_trail_sparkle_speed,
            helix_count: cfg.cursor_trail_helix_count,
            min_width_scale: 0.45,
            constellation_min_spacing: 11.0,
            constellation_max_link_dist: (86.0 * spread_mul).clamp(40.0, 190.0),
            use_vulkan_fx: false,
        };
        render_trail_nodes_with_style(gfx, &params, 97, time_ticks, &mut nodes);
    }

    fn push_offset(&mut self, offset: Vec2, dt: f32) {
        let Some(prev) = self.last_offset else {
            self.last_offset = Some(offset);
            self.push_single(offset, 0.0);
            return;
        };
        let dist = distance(prev, offset);
        if dist > TRAIL_TELEPORT_RESET_DIST {
            self.samples.clear();
            self.last_offset = Some(offset);
            self.push_single(offset, 0.0);
            return;
        }
        if dist < TRAIL_MIN_RECORD_DIST {
            return;
        }

        let speed = if dt > 1e-4 { dist / dt } else { 0.0 };
        let steps = ((dist / TRAIL_SUBDIV_STEP).ceil() as usize).clamp(1, MAX_SUBDIV_STEPS);
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let p = Vec2::new(prev.x + (offset.x - prev.x) * t, prev.y + (offset.y - prev.y) * t);
            self.push_single(p, speed);
        }
        self.last_offset = Some(offset);
    }

    fn push_single(&mut self, offset: Vec2, speed: f32) {
        self.next_sample_id = self.next_sample_id.wrapping_add(1);
        self.samples.push_front(CursorTrailSample {
            offset,
            age_s: 0.0,
            speed,
            sample_id: self.next_sample_id,
        });
        while self.samples.len() > MAX_TRAIL_SAMPLES {
            self.samples.pop_back();
        }
    }

    fn build_nodes(
        &self,
        cfg: &ExtentedConfig,
        center: Vec2,
        cursor_offset: Vec2,
        tee_color: ColorRgba,
        alpha_mul: f32,
        max_age_s: f32,
    ) -> Vec<TrailNode> {
        let alpha_base = (cfg.cursor_trail_alpha.clamp(1, 100) as f32 / 100.0) * alpha_mul;
        let width_base = cfg.cursor_trail_width.clamp(0, 20) as f32;
        let solid_col = unpack_hsla_color(cfg.cursor_trail_color, 1.0);
        let fade_on = cfg.cursor_trail_fade != 0;
        let taper_on = cfg.cursor_trail_taper != 0;
        let color_mode = cfg.cursor_trail_color_mode.clamp(0, 3);
        let len_f = (self.samples.len().max(2) - 1) as f32;

        let mut nodes = Vec::with_capacity(self.samples.len());
        for (i, sample) in self.samples.iter().enumerate() {
            let age_progress = (sample.age_s / max_age_s.max(0.01)).clamp(0.0, 1.0);
            let idx_progress = (i as f32 / len_f).clamp(0.0, 1.0);
            let progress = age_progress.max(idx_progress * 0.85);

            let mut col = match color_mode {
                TEE_TAIL_COLOR_TEE => tee_color,
                TEE_TAIL_COLOR_RGB => {
                    let hue = (self.elapsed_s * 0.45 - sample.age_s * 1.1).rem_euclid(1.0);
                    hsl_to_rgb(ColorHsla::new(hue, 1.0, 0.55, 1.0))
                }
                TEE_TAIL_COLOR_SPEED => {
                    let norm = (sample.speed / 1600.0).clamp(0.0, 1.0);
                    let hue = (0.58 - norm * 0.55).rem_euclid(1.0);
                    hsl_to_rgb(ColorHsla::new(hue, 0.95, 0.55, 1.0))
                }
                _ => solid_col,
            };

            let fade_scale = if fade_on { 1.0 - progress } else { 1.0 };
            let taper_scale = if taper_on { 1.0 - progress } else { 1.0 };
            col.a = alpha_base * fade_scale;
            let pos = center + sample.offset;
            nodes.push(TrailNode {
                pos,
                unmoved_pos: pos,
                tick: sample.sample_id,
                col,
                width: width_base * taper_scale,
                base_width: width_base,
                taper_scale,
                top: pos,
                bot: pos,
                flip: false,
            });
        }

        if let Some(head) = nodes.first_mut() {
            let p = center + cursor_offset;
            head.pos = p;
            head.unmoved_pos = p;
        }
        nodes.dedup_by(|a, b| (a.pos.x - b.pos.x).abs() < 1e-3 && (a.pos.y - b.pos.y).abs() < 1e-3);
        nodes
    }
}

/// Visual parameters passed to [`CursorClickFxTracker::step_and_render`].
#[derive(Clone, Copy, Debug)]
pub struct CursorClickRenderConfig {
    pub enabled: bool,
    pub style: i32,
    pub color_mode: i32,
    pub custom_color: u32,
    pub size_pct: i32,
    pub alpha_pct: i32,
    pub duration_ms: i32,
    pub base_radius: f32,
    pub tee_color: ColorRgba,
    pub legacy_fx: bool,
}

impl CursorClickRenderConfig {
    pub fn for_game_cursor(cfg: &ExtentedConfig, tee_color: ColorRgba) -> Self {
        Self {
            enabled: cfg.cursor_click_fx != 0,
            style: cfg.cursor_click_style,
            color_mode: cfg.cursor_click_color_mode,
            custom_color: cfg.cursor_click_color,
            size_pct: cfg.cursor_click_size,
            alpha_pct: cfg.cursor_click_alpha,
            duration_ms: cfg.cursor_click_duration_ms,
            base_radius: 28.0,
            tee_color,
            legacy_fx: cfg.cursor_fx_legacy_fx != 0,
        }
    }

    pub fn for_menu_cursor(cfg: &ExtentedConfig, tee_color: ColorRgba) -> Self {
        Self {
            enabled: cfg.menu_cursor_click_fx != 0,
            style: cfg.menu_cursor_click_style,
            color_mode: cfg.menu_cursor_click_color_mode,
            custom_color: cfg.menu_cursor_click_color,
            size_pct: cfg.menu_cursor_click_size,
            alpha_pct: cfg.menu_cursor_click_alpha,
            duration_ms: cfg.menu_cursor_click_duration_ms,
            base_radius: 17.0,
            tee_color,
            legacy_fx: cfg.menu_cursor_fx_legacy_fx != 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ActiveClickBurst {
    pos: Vec2,
    age_s: f32,
    duration_s: f32,
    style: i32,
    seed: u32,
    hue_seed: f32,
}

/// Pool of expanding click burst animations around either the game cursor or the menu cursor.
#[derive(Clone, Debug, Default)]
pub struct CursorClickFxTracker {
    bursts: VecDeque<ActiveClickBurst>,
    elapsed_s: f32,
    next_seed: u32,
}

impl CursorClickFxTracker {
    pub fn reset(&mut self) {
        self.bursts.clear();
    }

    pub fn active_count(&self) -> usize {
        self.bursts.len()
    }

    pub fn spawn(&mut self, pos: Vec2, style: i32, duration_ms: i32) {
        if self.bursts.len() >= MAX_CLICK_BURSTS {
            self.bursts.pop_front();
        }
        self.next_seed = self.next_seed.wrapping_add(0x9E37_79B9);
        let duration_s = duration_ms.clamp(120, 1500) as f32 / 1000.0;
        let seed = self.next_seed
            ^ ((pos.x as i32 as u32).wrapping_mul(73_856_093))
            ^ ((pos.y as i32 as u32).wrapping_mul(19_349_663));
        self.bursts.push_back(ActiveClickBurst {
            pos,
            age_s: 0.0,
            duration_s,
            style: style.clamp(0, 5),
            seed,
            hue_seed: (self.elapsed_s * 0.85).rem_euclid(1.0),
        });
    }

    /// Steps animations and renders bursts around `origin + burst.pos`.
    pub fn step_and_render(
        &mut self,
        gfx: &mut Graphics,
        rc: &CursorClickRenderConfig,
        origin: Vec2,
        dt_s: f32,
    ) {
        let dt = dt_s.clamp(0.0, 0.1);
        self.elapsed_s += dt;
        if !rc.enabled {
            self.bursts.clear();
            return;
        }
        for burst in &mut self.bursts {
            burst.age_s += dt;
        }
        self.bursts.retain(|b| b.age_s < b.duration_s);
        if self.bursts.is_empty() {
            return;
        }

        let custom_col = unpack_hsla_color(rc.custom_color, 1.0);
        let scale = rc.base_radius * (rc.size_pct.clamp(40, 220) as f32 / 100.0);
        let alpha_base = rc.alpha_pct.clamp(10, 100) as f32 / 100.0;
        let use_vk_fx = !rc.legacy_fx && gfx.supports_fx_shaders();

        for burst in &self.bursts {
            let t = (burst.age_s / burst.duration_s).clamp(0.0, 1.0);
            let is_rgb = rc.color_mode.clamp(0, 2) == CURSOR_CLICK_COLOR_RGB;
            let hue = (burst.hue_seed + t * 0.70).rem_euclid(1.0);
            let base = match rc.color_mode.clamp(0, 2) {
                CURSOR_CLICK_COLOR_TEE => rc.tee_color,
                CURSOR_CLICK_COLOR_RGB => hsl_to_rgb(ColorHsla::new(hue, 1.0, 0.50, 1.0)),
                _ => custom_col,
            };
            let col = ColorRgba::new(base.r, base.g, base.b, alpha_base);
            let pos = origin + burst.pos;
            if use_vk_fx {
                render_vulkan_cursor_click(gfx, pos, burst.style, burst.seed, t, scale, col, is_rgb, hue);
                continue;
            }
            match burst.style {
                CURSOR_CLICK_STYLE_NOVA => render_click_nova(gfx, pos, burst.seed, t, scale, col),
                CURSOR_CLICK_STYLE_SPARKLES => {
                    render_click_sparkles(gfx, pos, burst.seed, t, scale, col);
                }
                CURSOR_CLICK_STYLE_MAGIC_CIRCLE => {
                    render_click_magic_circle(gfx, pos, burst.seed, t, scale, col);
                }
                CURSOR_CLICK_STYLE_STARS => render_click_stars(gfx, pos, burst.seed, t, scale, col),
                CURSOR_CLICK_STYLE_NEW_YEAR => {
                    render_click_new_year(gfx, pos, burst.seed, t, scale, col);
                }
                _ => render_click_ripple(gfx, pos, t, scale, col),
            }
        }
        gfx.blend_normal();
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    }
}

fn fx_params4(p0: [f32; 4], p1: [f32; 4]) -> [f32; 16] {
    [
        p0[0], p0[1], p0[2], p0[3], p1[0], p1[1], p1[2], p1[3], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0,
    ]
}

fn render_vulkan_cursor_click(
    gfx: &mut Graphics,
    pos: Vec2,
    style: i32,
    seed: u32,
    t: f32,
    scale: f32,
    col: ColorRgba,
    is_rgb: bool,
    hue_base: f32,
) {
    let seed_norm = hash01(seed);
    let quad_ratio = 1.45;
    let quad_size = scale * 2.0 * quad_ratio;
    let rot_offset = seed_norm * TAU;
    let params = fx_params4(
        [t, style.clamp(0, 5) as f32, rot_offset, quad_ratio],
        [seed_norm, f32::from(u8::from(is_rgb)), hue_base, 0.0],
    );
    gfx.texture_clear();
    gfx.blend_additive();
    gfx.draw_fx_quad(
        FxShaderId::CursorClick,
        QuadItem::new(pos.x, pos.y, quad_size, quad_size),
        0.0,
        col,
        params,
    );
}

fn draw_cursor_trail_ribbon(
    gfx: &mut Graphics,
    nodes: &mut [TrailNode],
    width_scale: f32,
    min_width: f32,
    soft_taper_pow: f32,
    alpha_scale: f32,
    core_sharp: f32,
    aura_falloff: f32,
    white_mix: f32,
) {
    compute_seamless_edges(nodes, width_scale, min_width, soft_taper_pow);
    let to_gfx = |v: Vec2| renet_graphics::Vec2::new(v.x, v.y);
    let uvs = [
        renet_graphics::Vec2::new(0.0, 0.0),
        renet_graphics::Vec2::new(1.0, 0.0),
        renet_graphics::Vec2::new(1.0, 1.0),
        renet_graphics::Vec2::new(0.0, 1.0),
    ];
    let params = fx_params4([core_sharp, aura_falloff, white_mix, 0.0], [0.0; 4]);
    for i in 0..(nodes.len() - 1) {
        if should_skip_segment(nodes, i) {
            continue;
        }
        let cur = &nodes[i];
        let next = &nodes[i + 1];
        let cross = (cur.top.x - cur.pos.x) * (next.top.x - next.pos.x)
            + (cur.top.y - cur.pos.y) * (next.top.y - next.pos.y);
        let (ntop, nbot) = if cross < 0.0 {
            (next.bot, next.top)
        } else {
            (next.top, next.bot)
        };
        let mut c_cur = cur.col;
        c_cur.a *= alpha_scale;
        let mut c_next = next.col;
        c_next.a *= alpha_scale;
        gfx.draw_fx_freeform(
            FxShaderId::CursorTrail,
            [
                to_gfx(cur.top),
                to_gfx(ntop),
                to_gfx(nbot),
                to_gfx(cur.bot),
            ],
            uvs,
            [c_cur, c_next, c_next, c_cur],
            params,
        );
    }
}

fn cursor_node_tangent(nodes: &[TrailNode], idx: usize) -> Vec2 {
    let len = nodes.len();
    let raw = if idx == 0 {
        nodes[0].pos - nodes[1].pos
    } else if idx + 1 >= len {
        nodes[idx - 1].pos - nodes[idx].pos
    } else {
        nodes[idx - 1].pos - nodes[idx + 1].pos
    };
    let n = normalize(raw);
    if n.x == 0.0 && n.y == 0.0 {
        Vec2::new(1.0, 0.0)
    } else {
        n
    }
}

fn render_cursor_laser_trace(gfx: &mut Graphics, nodes: &mut [TrailNode]) {
    draw_cursor_trail_ribbon(gfx, nodes, 0.62, 1.35, 1.0, 0.86, 16.0, 3.4, 0.88);
    if let Some(head) = nodes.first() {
        let head_sz = (head.base_width.max(2.0) * 1.65).clamp(6.0, 22.0);
        let params = fx_params4([12.0, 2.8, 0.92, 1.0], [0.0; 4]);
        gfx.draw_fx_quad(
            FxShaderId::CursorTrail,
            QuadItem::new(head.pos.x, head.pos.y, head_sz, head_sz),
            0.0,
            mix_white(head.col, 0.72, (head.col.a * 1.15).min(1.0)),
            params,
        );
    }
}

fn render_cursor_comet_streak(gfx: &mut Graphics, nodes: &mut [TrailNode]) {
    draw_cursor_trail_ribbon(gfx, nodes, 0.95, 1.9, 1.45, 0.56, 4.5, 2.1, 0.35);
    draw_cursor_trail_ribbon(gfx, nodes, 0.42, 0.95, 1.15, 0.94, 18.0, 3.8, 0.90);
    if let Some(head) = nodes.first() {
        let head_sz = (head.base_width.max(2.5) * 2.4).clamp(9.0, 34.0);
        let params = fx_params4([10.0, 2.6, 0.88, 1.0], [0.0; 4]);
        gfx.draw_fx_quad(
            FxShaderId::CursorTrail,
            QuadItem::new(head.pos.x, head.pos.y, head_sz, head_sz),
            0.0,
            mix_white(head.col, 0.65, head.col.a),
            params,
        );
    }
}

fn render_cursor_pixel_dust(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    time_ticks: f32,
    nodes: &mut [TrailNode],
) {
    draw_cursor_trail_ribbon(gfx, nodes, 0.30, 0.65, 1.1, 0.38, 14.0, 3.0, 0.55);
    let density = cfg.cursor_trail_sparkle_density.clamp(1, 8) as usize;
    let size_mul = cfg.cursor_trail_sparkle_size.clamp(50, 250) as f32 / 100.0;
    let spread_mul = cfg.cursor_trail_sparkle_spread.clamp(20, 250) as f32 / 100.0;
    let speed_mul = cfg.cursor_trail_sparkle_speed.clamp(0, 300) as f32 / 100.0;
    let params = fx_params4([9.0, 15.0, 0.85, 2.0], [0.0; 4]);

    for (i, node) in nodes.iter().enumerate() {
        if i + 1 < nodes.len() && should_skip_segment(nodes, i) {
            continue;
        }
        let taper = if cfg.cursor_trail_taper != 0 {
            node.taper_scale.max(0.18)
        } else {
            1.0
        };
        let count = ((density + usize::from(i % 2 == 0)) / 2).max(1);
        for k in 0..count {
            let s = (node.tick as u32)
                .wrapping_mul(747_796_405)
                .wrapping_add((k as u32).wrapping_mul(2_891_336_453))
                ^ 97u32.wrapping_mul(265_443_576);
            let h0 = hash01(s ^ 0xA1B2_C3D4);
            let h1 = hash01(s ^ 0x9E37_79B9);
            let h2 = hash01(s ^ 0x517C_C1B7);
            let angle = h0 * TAU + (time_ticks * 0.045 * speed_mul) * (h2 - 0.5);
            let radius = (1.5 + h1 * 11.0) * spread_mul * (0.45 + 0.55 * taper);
            let center = Vec2::new(
                node.pos.x + angle.cos() * radius,
                node.pos.y + angle.sin() * radius,
            );
            let twinkle = if speed_mul > 0.0 {
                (0.55 + 0.45 * (time_ticks * 0.34 * speed_mul + h0 * 19.0 + k as f32 * 2.0).sin())
                    .powi(2)
            } else {
                0.80
            };
            let sz = ((4.8 + h2 * 5.2) * size_mul * (0.40 + 0.60 * taper) * (0.75 + 0.35 * twinkle))
                .clamp(3.0, 28.0);
            let rot = h1 * TAU + time_ticks * 0.03 * (h0 - 0.5) * speed_mul;
            gfx.draw_fx_quad(
                FxShaderId::CursorTrail,
                QuadItem::new(center.x, center.y, sz, sz),
                rot,
                mix_white(node.col, 0.65 * twinkle, node.col.a * (0.45 + 0.55 * twinkle)),
                params,
            );
        }
    }
}

fn render_cursor_orbital_stream(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    time_ticks: f32,
    nodes: &mut [TrailNode],
) {
    let strand_count = cfg.cursor_trail_helix_count.clamp(2, 4) as usize;
    let speed_mul = cfg.cursor_trail_sparkle_speed.clamp(0, 300) as f32 / 100.0;
    let spread_mul = cfg.cursor_trail_sparkle_spread.clamp(20, 250) as f32 / 100.0;

    let mut base_core = nodes.to_vec();
    draw_cursor_trail_ribbon(gfx, &mut base_core, 0.28, 0.6, 1.0, 0.42, 16.0, 3.2, 0.72);

    let mut strand = Vec::with_capacity(nodes.len());
    for s in 0..strand_count {
        strand.clear();
        let phase_offset = (s as f32) * (TAU / strand_count as f32);
        let hue_shift = (s as f32) * 0.14;
        for (i, node) in nodes.iter().enumerate() {
            let tan = cursor_node_tangent(nodes, i);
            let perp = Vec2::new(-tan.y, tan.x);
            let phase = (i as f32) * 0.34 - time_ticks * 0.20 * speed_mul.max(0.5) + phase_offset;
            let amp = (node.base_width.max(2.0) * 1.15 * spread_mul).clamp(2.5, 22.0)
                * node.taper_scale;
            let pos = node.pos + perp * (phase.sin() * amp);
            let mut copy = *node;
            copy.pos = pos;
            copy.col = mix_white(node.col, hue_shift.min(0.45), node.col.a);
            strand.push(copy);
        }
        draw_cursor_trail_ribbon(gfx, &mut strand, 0.36, 0.75, 1.1, 0.85, 14.0, 3.1, 0.82);
    }
}

fn render_cursor_photon_pulse(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    time_ticks: f32,
    nodes: &mut [TrailNode],
) {
    draw_cursor_trail_ribbon(gfx, nodes, 0.28, 0.65, 1.1, 0.52, 14.0, 3.2, 0.70);
    let size_mul = cfg.cursor_trail_sparkle_size.clamp(50, 250) as f32 / 100.0;
    let speed_mul = cfg.cursor_trail_sparkle_speed.clamp(0, 300) as f32 / 100.0;
    let params = fx_params4([12.0, 2.8, 0.85, 1.0], [0.0; 4]);
    let mut i = 0usize;
    while i < nodes.len() {
        if i + 1 < nodes.len() && should_skip_segment(nodes, i) {
            i += 2;
            continue;
        }
        let node = &nodes[i];
        let wave = 0.65
            + 0.35 * (time_ticks * 0.28 * speed_mul.max(0.4) - (i as f32) * 0.65).sin().max(0.0);
        let sz = ((node.base_width.max(2.0) * 1.45 * node.taper_scale.max(0.25) + 3.2)
            * size_mul
            * wave)
            .clamp(4.0, 30.0);
        gfx.draw_fx_quad(
            FxShaderId::CursorTrail,
            QuadItem::new(node.pos.x, node.pos.y, sz, sz),
            0.0,
            mix_white(node.col, 0.55 * wave, node.col.a * (0.55 + 0.45 * wave)),
            params,
        );
        i += 2;
    }
}

fn render_cursor_cyber_trace(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    time_ticks: f32,
    nodes: &mut [TrailNode],
) {
    draw_cursor_trail_ribbon(gfx, nodes, 0.24, 0.55, 1.0, 0.42, 16.0, 3.6, 0.65);
    let size_mul = cfg.cursor_trail_sparkle_size.clamp(50, 250) as f32 / 100.0;
    let speed_mul = cfg.cursor_trail_sparkle_speed.clamp(0, 300) as f32 / 100.0;
    let stride = (9usize - cfg.cursor_trail_sparkle_density.clamp(1, 8) as usize).clamp(2, 6);
    let to_gfx = |v: Vec2| renet_graphics::Vec2::new(v.x, v.y);
    let uvs = [
        renet_graphics::Vec2::new(0.0, 0.0),
        renet_graphics::Vec2::new(1.0, 0.0),
        renet_graphics::Vec2::new(1.0, 1.0),
        renet_graphics::Vec2::new(0.0, 1.0),
    ];
    let params = fx_params4([0.11, 0.62, 0.88, 3.0], [0.0; 4]);

    let mut i = 1usize;
    while i + 1 < nodes.len() {
        if should_skip_segment(nodes, i) {
            i += stride;
            continue;
        }
        let node = &nodes[i];
        let fwd = cursor_node_tangent(nodes, i);
        let right = Vec2::new(-fwd.y, fwd.x);
        let pulse =
            0.70 + 0.30 * (time_ticks * 0.28 * speed_mul.max(0.4) - (i as f32) * 0.55).sin();
        let half = ((node.base_width.max(2.0) * 1.15 + 4.5) * size_mul * node.taper_scale.max(0.28))
            .clamp(5.0, 24.0);
        let col = mix_white(node.col, 0.72 * pulse, node.col.a * (0.60 + 0.40 * pulse));
        let tl = node.pos - fwd * half + right * half;
        let tr = node.pos + fwd * half + right * half;
        let br = node.pos + fwd * half - right * half;
        let bl = node.pos - fwd * half - right * half;
        gfx.draw_fx_freeform(
            FxShaderId::CursorTrail,
            [to_gfx(tl), to_gfx(tr), to_gfx(br), to_gfx(bl)],
            uvs,
            [col, col, col, col],
            params,
        );
        i += stride;
    }
}

fn render_cursor_constellation(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    time_ticks: f32,
    nodes: &mut [TrailNode],
) {
    let density = cfg.cursor_trail_sparkle_density.clamp(1, 8) as usize;
    let size_mul = cfg.cursor_trail_sparkle_size.clamp(50, 250) as f32 / 100.0;
    let spread_mul = cfg.cursor_trail_sparkle_spread.clamp(20, 250) as f32 / 100.0;
    let speed_mul = cfg.cursor_trail_sparkle_speed.clamp(0, 300) as f32 / 100.0;

    let mut anchors: Vec<(Vec2, ColorRgba, f32, u32)> = Vec::new();
    let min_spacing = 10.0;
    for (i, node) in nodes.iter().enumerate() {
        let s = (node.tick as u32).wrapping_mul(16_645_251) ^ 0x7A21_4D93;
        let h0 = hash01(s ^ 0xA3C5_9AC3);
        let h1 = hash01(s ^ 0x1F2E_3D4C);
        let radius = (2.0 + h1 * 12.0) * spread_mul * node.taper_scale.max(0.22);
        let ang = h0 * TAU + time_ticks * 0.03 * speed_mul * (h1 - 0.5);
        let p = Vec2::new(node.pos.x + ang.cos() * radius, node.pos.y + ang.sin() * radius);
        let far_enough = anchors
            .last()
            .is_none_or(|(prev, _, _, _)| length(p - *prev) >= min_spacing);
        if far_enough && (i % ((9 - density).max(1)) == 0 || anchors.is_empty()) {
            anchors.push((p, node.col, node.taper_scale.max(0.25), s));
        }
    }

    let max_link_dist = (72.0 * spread_mul).clamp(32.0, 150.0);
    let to_gfx = |v: Vec2| renet_graphics::Vec2::new(v.x, v.y);
    let uvs = [
        renet_graphics::Vec2::new(0.0, 0.0),
        renet_graphics::Vec2::new(1.0, 0.0),
        renet_graphics::Vec2::new(1.0, 1.0),
        renet_graphics::Vec2::new(0.0, 1.0),
    ];
    let line_params = fx_params4([16.0, 3.6, 0.78, 0.0], [0.0; 4]);
    let star_params = fx_params4([10.0, 16.0, 0.90, 2.0], [0.0; 4]);

    for i in 0..anchors.len() {
        let (a, col_a, _, _) = anchors[i];
        let mut links = 0usize;
        for (b, col_b, _, _) in anchors.iter().skip(i + 1) {
            let d = distance(a, *b);
            if d > 2.0 && d <= max_link_dist {
                let dir = normalize(*b - a);
                let perp = Vec2::new(-dir.y, dir.x) * 1.65;
                let link_alpha = (1.0 - d / max_link_dist) * 0.55;
                let ca = ColorRgba::new(col_a.r, col_a.g, col_a.b, col_a.a * link_alpha);
                let cb = ColorRgba::new(col_b.r, col_b.g, col_b.b, col_b.a * link_alpha);
                gfx.draw_fx_freeform(
                    FxShaderId::CursorTrail,
                    [
                        to_gfx(a + perp),
                        to_gfx(*b + perp),
                        to_gfx(*b - perp),
                        to_gfx(a - perp),
                    ],
                    uvs,
                    [ca, cb, cb, ca],
                    line_params,
                );
                links += 1;
                if links >= 2 {
                    break;
                }
            }
        }
    }

    for (pos, col, taper, s) in anchors {
        let h0 = hash01(s);
        let twinkle = 0.65 + 0.35 * (time_ticks * 0.32 * speed_mul + h0 * 14.0).sin();
        let sz = ((5.5 + 4.5 * h0) * size_mul * (0.45 + 0.55 * taper)).clamp(3.5, 22.0);
        gfx.draw_fx_quad(
            FxShaderId::CursorTrail,
            QuadItem::new(pos.x, pos.y, sz, sz),
            h0 * PI + time_ticks * 0.02 * speed_mul,
            mix_white(col, 0.72 * twinkle, col.a * (0.60 + 0.40 * twinkle)),
            star_params,
        );
    }
}

fn render_vulkan_cursor_trail(
    gfx: &mut Graphics,
    cfg: &ExtentedConfig,
    time_ticks: f32,
    nodes: &mut [TrailNode],
) {
    gfx.texture_clear();
    gfx.blend_additive();
    match cfg.cursor_trail_style.clamp(0, 6) {
        TEE_TAIL_STYLE_SPARKLE_PIXELS => render_cursor_pixel_dust(gfx, cfg, time_ticks, nodes),
        TEE_TAIL_STYLE_NEON_GLOW => render_cursor_comet_streak(gfx, nodes),
        TEE_TAIL_STYLE_HELIX => render_cursor_orbital_stream(gfx, cfg, time_ticks, nodes),
        TEE_TAIL_STYLE_PLASMA_ORBS => render_cursor_photon_pulse(gfx, cfg, time_ticks, nodes),
        TEE_TAIL_STYLE_NEW_YEAR => render_cursor_cyber_trace(gfx, cfg, time_ticks, nodes),
        TEE_TAIL_STYLE_CONSTELLATION => render_cursor_constellation(gfx, cfg, time_ticks, nodes),
        _ => render_cursor_laser_trace(gfx, nodes),
    }
    gfx.blend_normal();
    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
}

fn render_click_ripple(gfx: &mut Graphics, pos: Vec2, t: f32, scale: f32, col: ColorRgba) {
    let ease = 1.0 - (1.0 - t).powi(3);
    let fade = (1.0 - t).powf(1.55);
    let r_out = scale * (0.22 + 0.92 * ease);
    let thick = (scale * 0.14 * (1.0 - t * 0.55)).max(1.1);

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    // Soft outer halo + crisp inner core ring
    emit_polygon_ring(
        gfx,
        pos,
        (r_out - thick * 1.9).max(0.4),
        r_out + thick * 0.4,
        32,
        0.0,
        mix_white(col, 0.20, fade * 0.34),
    );
    emit_polygon_ring(
        gfx,
        pos,
        (r_out - thick * 0.65).max(0.4),
        r_out,
        32,
        0.0,
        mix_white(col, 0.72, fade * 0.92),
    );

    if t < 0.55 {
        let f2 = 1.0 - t / 0.55;
        let r2 = scale * (0.10 + 0.68 * (1.0 - (1.0 - t / 0.55).powi(2)));
        emit_polygon_ring(
            gfx,
            pos,
            (r2 - thick * 0.45).max(0.3),
            r2,
            24,
            0.0,
            mix_white(col, 0.85, f2 * f2 * 0.75),
        );
        gfx.set_color(mix_white(col, 0.90, f2 * f2 * 0.55));
        gfx.draw_circle(pos.x, pos.y, scale * 0.20 * f2, 14);
    }

    gfx.quads_end();
}

fn render_click_nova(
    gfx: &mut Graphics,
    pos: Vec2,
    seed: u32,
    t: f32,
    scale: f32,
    col: ColorRgba,
) {
    let ease = 1.0 - (1.0 - t).powi(3);
    let fade = (1.0 - t).powf(1.6);
    let base_rot = hash01(seed) * TAU + t * 1.1;

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    if t < 0.45 {
        let f = 1.0 - t / 0.45;
        gfx.set_color(mix_white(col, 0.86, f * 0.72));
        gfx.draw_circle(pos.x, pos.y, scale * 0.32 * f, 14);
    }

    let r_out = scale * (0.18 + 0.96 * ease);
    emit_polygon_ring(
        gfx,
        pos,
        (r_out - scale * 0.14 * (1.0 - t * 0.5)).max(0.6),
        r_out,
        28,
        0.0,
        mix_white(col, 0.30, fade * 0.76),
    );

    for i in 0..8usize {
        let ang = base_rot + (i as f32) * (TAU / 8.0);
        let len_mul = if i % 2 == 0 { 1.05 } else { 0.62 };
        let dist = scale * (0.25 + 0.82 * ease) * len_mul;
        let tip_center = pos + Vec2::new(ang.cos(), ang.sin()) * dist;
        let ray_len = scale * (0.24 + 0.18 * len_mul) * fade;
        let half_w = (scale * 0.045 * fade).max(0.7);
        gfx.set_color(mix_white(col, 0.70, fade * 0.90));
        emit_diamond(gfx, tip_center, ang, ray_len, half_w);
    }

    gfx.quads_end();
}

fn render_click_sparkles(
    gfx: &mut Graphics,
    pos: Vec2,
    seed: u32,
    t: f32,
    scale: f32,
    col: ColorRgba,
) {
    let ease = 1.0 - (1.0 - t).powf(2.4);
    let fade = (1.0 - t).powf(1.3);

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    if t < 0.42 {
        let rf = 1.0 - t / 0.42;
        let r = scale * (0.15 + 0.72 * ease);
        emit_polygon_ring(
            gfx,
            pos,
            (r - scale * 0.08 * rf).max(0.4),
            r,
            24,
            0.0,
            mix_white(col, 0.55, rf * 0.48),
        );
    }

    for i in 0..14u32 {
        let s = seed ^ i.wrapping_mul(83_492_791);
        let h0 = hash01(s ^ 0xA1B2_C3D4);
        let h1 = hash01(s ^ 0x9E37_79B9);
        let h2 = hash01(s ^ 0x517C_C1B7);
        let ang = (i as f32 / 14.0) * TAU + (h0 - 0.5) * 0.45;
        let dist = scale * (0.24 + 0.96 * h1) * ease;
        let center = pos + Vec2::new(ang.cos(), ang.sin()) * dist;
        let twinkle = 0.65 + 0.35 * (t * TAU * 3.0 + h2 * 10.0).sin();
        let sz = (scale * (0.09 + 0.09 * h2) * (0.35 + 0.65 * fade)).max(1.2);
        let rot = h1 * TAU + t * (h0 - 0.5) * 5.0;

        gfx.set_color(mix_white(col, 0.65 * twinkle, fade * 0.90));
        emit_rotated_quad(gfx, center, sz, sz, rot);
        if i % 2 == 0 {
            let glint_len = sz * (2.1 + 0.7 * twinkle);
            let glint_w = (sz * 0.34).max(0.7);
            gfx.set_color(mix_white(col, 0.85, fade * 0.75 * twinkle));
            emit_rotated_quad(gfx, center, glint_len, glint_w, rot);
            emit_rotated_quad(gfx, center, glint_w, glint_len, rot);
        }
    }

    gfx.quads_end();
}

fn render_click_magic_circle(
    gfx: &mut Graphics,
    pos: Vec2,
    seed: u32,
    t: f32,
    scale: f32,
    col: ColorRgba,
) {
    let reveal = (t / 0.24).min(1.0);
    let ease = 0.30 + 0.70 * (1.0 - (1.0 - reveal).powi(3));
    let drift = 1.0 + t * 0.16;
    let fade = if t < 0.65 {
        1.0
    } else {
        1.0 - ((t - 0.65) / 0.35).powi(2)
    };
    let r_out = scale * 0.96 * ease * drift;
    let r_mid = r_out * 0.78;
    let r_in = r_out * 0.44;
    let rot_cw = hash01(seed) * TAU + t * 1.45;
    let rot_ccw = -rot_cw * 1.35;
    let line_w = (scale * 0.036).max(0.9);

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    emit_polygon_ring(
        gfx,
        pos,
        (r_out - line_w * 1.5).max(0.5),
        r_out,
        32,
        0.0,
        mix_white(col, 0.40, fade * 0.85),
    );
    emit_polygon_ring(
        gfx,
        pos,
        (r_mid - line_w).max(0.4),
        r_mid,
        28,
        0.0,
        mix_white(col, 0.65, fade * 0.65),
    );
    emit_polygon_ring(
        gfx,
        pos,
        (r_in - line_w * 0.9).max(0.3),
        r_in,
        24,
        0.0,
        mix_white(col, 0.82, fade * 0.75),
    );

    let seal_col = mix_white(col, 0.70, fade * 0.85);
    for tri in 0..2usize {
        let base_a = if tri == 0 { rot_cw } else { rot_ccw + PI / 3.0 };
        for v in 0..3usize {
            let a0 = base_a + (v as f32) * (TAU / 3.0);
            let a1 = base_a + ((v + 1) as f32) * (TAU / 3.0);
            let p0 = pos + Vec2::new(a0.cos(), a0.sin()) * r_mid;
            let p1 = pos + Vec2::new(a1.cos(), a1.sin()) * r_mid;
            emit_segment_quad(gfx, p0, p1, line_w * 0.95, seal_col);
        }
    }

    for i in 0..8usize {
        let a = rot_cw + (i as f32) * (TAU / 8.0);
        let dir = Vec2::new(a.cos(), a.sin());
        emit_segment_quad(
            gfx,
            pos + dir * r_mid,
            pos + dir * r_out,
            line_w * 0.85,
            mix_white(col, 0.80, fade * 0.78),
        );
    }

    gfx.quads_end();
}

fn render_click_stars(
    gfx: &mut Graphics,
    pos: Vec2,
    seed: u32,
    t: f32,
    scale: f32,
    col: ColorRgba,
) {
    let ease = 1.0 - (1.0 - t).powf(2.4);
    let fade = (1.0 - t).powf(1.3);

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    if t < 0.45 {
        let rf = 1.0 - t / 0.45;
        let r = scale * (0.14 + 0.82 * ease);
        emit_polygon_ring(
            gfx,
            pos,
            (r - scale * 0.06 * rf).max(0.4),
            r,
            24,
            0.0,
            mix_white(col, 0.55, rf * 0.45),
        );
    }

    let mut star_pts = [Vec2::default(); 8];
    for i in 0..8usize {
        let s = seed.wrapping_add((i as u32).wrapping_mul(26_544_357));
        let h0 = hash01(s ^ 0xA1B2_C3D4);
        let h1 = hash01(s ^ 0x9E37_79B9);
        let ang = (i as f32 / 8.0) * TAU + (h0 - 0.5) * 0.25 + t * 0.4;
        let dist = scale * (0.28 + 0.74 * (0.45 + 0.55 * h1)) * ease;
        star_pts[i] = pos + Vec2::new(ang.cos(), ang.sin()) * dist;
    }

    let link_w = (scale * 0.032).max(0.8);
    for i in 0..8usize {
        let a = star_pts[i];
        let b = star_pts[(i + 1) % 8];
        emit_segment_quad(gfx, a, b, link_w * 1.8, mix_white(col, 0.40, fade * 0.22));
        emit_segment_quad(gfx, a, b, link_w, mix_white(col, 0.80, fade * 0.55));
    }

    for (i, &center) in star_pts.iter().enumerate() {
        let s = seed.wrapping_add((i as u32).wrapping_mul(83_492_791));
        let h0 = hash01(s);
        let radius = scale * (0.10 + 0.07 * h0) * (0.40 + 0.60 * fade);
        let twinkle = 0.68 + 0.32 * (t * TAU * 3.0 + h0 * 12.0).sin();
        draw_vector_star(
            gfx,
            center,
            radius,
            h0 * PI + t * 1.6,
            mix_white(col, 0.50, fade * 0.32 * twinkle),
            mix_white(col, 0.88, fade * 0.92 * twinkle),
        );
    }

    gfx.quads_end();
}

fn render_click_new_year(
    gfx: &mut Graphics,
    pos: Vec2,
    seed: u32,
    t: f32,
    scale: f32,
    col: ColorRgba,
) {
    let ease = 1.0 - (1.0 - t).powf(2.4);
    let pop = if t < 0.16 { t / 0.16 } else { 1.0 };
    let fade = (1.0 - t).powf(1.35);

    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();

    if t < 0.45 {
        let rf = 1.0 - t / 0.45;
        let ring_r = scale * (0.16 + 0.86 * ease);
        emit_polygon_ring(
            gfx,
            pos,
            (ring_r - scale * 0.07 * rf).max(0.4),
            ring_r,
            24,
            0.0,
            mix_white(col, 0.78, rf * 0.50),
        );
    }

    for i in 0..8usize {
        let s = seed.wrapping_add((i as u32).wrapping_mul(16_645_251));
        let h0 = hash01(s ^ 0xA3C5_9AC3);
        let h1 = hash01(s ^ 0x1F2E_3D4C);
        let h2 = hash01(s ^ 0x7711_2233);
        let ang = ((i as f32 + h0 * 0.55) / 8.0) * TAU;
        let speed = scale * (0.50 + 0.62 * h1);
        let gravity = Vec2::new(0.0, scale * 0.22 * t * t);
        let center = pos + Vec2::new(ang.cos(), ang.sin()) * (speed * ease) + gravity;
        let radius = scale * (0.13 + 0.11 * h2) * pop * (0.40 + 0.60 * fade);
        let rot = h1 * TAU + (h0 - 0.5) * 4.0 * t;
        let stroke_w = (radius * 0.16).clamp(0.8, 2.0);
        let glow = mix_white(col, 0.55, fade * 0.36);
        let core = mix_white(col, 0.88, fade * 0.92);
        draw_vector_snowflake(gfx, center, radius, rot, stroke_w, glow, core);
    }

    gfx.quads_end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_trail_records_subdivided_path_and_expires_on_idle() {
        let mut tracker = GameCursorTrailTracker::default();
        let cfg = ExtentedConfig {
            cursor_trail: 1,
            cursor_trail_length: 20, // 200ms
            ..ExtentedConfig::default()
        };

        tracker.push_offset(Vec2::new(0.0, 0.0), 0.016);
        tracker.push_offset(Vec2::new(72.0, 0.0), 0.016);
        assert!(tracker.sample_count() >= 4);

        // Teleport jump clears prior trail cleanly.
        tracker.push_offset(Vec2::new(1500.0, 0.0), 0.016);
        assert_eq!(tracker.sample_count(), 1);

        let nodes = tracker.build_nodes(
            &cfg,
            Vec2::new(100.0, 200.0),
            Vec2::new(1500.0, 0.0),
            ColorRgba::new(0.2, 0.8, 1.0, 1.0),
            1.0,
            0.20,
        );
        assert_eq!(nodes.len(), 1);
        assert!((nodes[0].pos.x - 1600.0).abs() < 1e-3);

        tracker.reset();
        assert_eq!(tracker.sample_count(), 0);
    }

    #[test]
    fn click_fx_tracker_spawns_caps_and_resets_cleanly() {
        let mut tracker = CursorClickFxTracker::default();
        for i in 0..(MAX_CLICK_BURSTS + 8) {
            tracker.spawn(Vec2::new(i as f32 * 5.0, 12.0), (i % 6) as i32, 350);
        }
        assert_eq!(tracker.active_count(), MAX_CLICK_BURSTS);
        tracker.reset();
        assert_eq!(tracker.active_count(), 0);
    }

    #[test]
    fn center_calibration_offsets_map_sprite_and_menu_anchors() {
        let mut cfg = ExtentedConfig::default();
        assert_eq!(game_cursor_center_offset(&cfg, 64.0, 64.0), Vec2::new(0.0, 0.0));
        // Default menu arrow cursor (24x24 anchored top-left) centers effects at (12, 12).
        assert_eq!(menu_cursor_center_offset(&cfg, 24.0), Vec2::new(12.0, 12.0));

        cfg.cursor_center_x = -50;
        cfg.cursor_center_y = 100;
        assert_eq!(
            game_cursor_center_offset(&cfg, 64.0, 64.0),
            Vec2::new(-16.0, 32.0)
        );

        // Tip of arrow cursor (-100%, -100%) maps to (0, 0) from top-left anchor.
        cfg.menu_cursor_center_x = -100;
        cfg.menu_cursor_center_y = -100;
        assert_eq!(menu_cursor_center_offset(&cfg, 24.0), Vec2::new(0.0, 0.0));

        // Tee cursor is already centered at anchor.
        cfg.menu_tee_cursor = 1;
        assert_eq!(
            menu_cursor_center_offset(&cfg, 28.0),
            Vec2::new(-14.0, -14.0)
        );
    }
}
