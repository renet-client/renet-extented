//! Tee death (shatter/dissolve) and respawn (divine beam / white flash) visual effects.

use std::f32::consts::{PI, TAU};

use renet_game::vmath::{Vec2, clamp_f32, distance, mix, mix_f32};
use renet_graphics::{ColorRgba, FreeformItem, FxShaderId, Graphics, QuadItem, TextureHandle};
use renet_map::collision::Collision;

use super::hook_fx::BurstStyle;
use super::info_panel::unpack_hsla_color;
use super::vector_fx::{draw_vector_star, emit_polygon_ring, emit_segment_quad, hash01, mix_white};
use crate::config::ExtentedConfig;

pub const DEATH_ANIM_OFF: i32 = 0;
pub const DEATH_ANIM_SHATTER: i32 = 1;
pub const DEATH_ANIM_DISSOLVE: i32 = 2;

pub const SPAWN_ANIM_OFF: i32 = 0;
pub const SPAWN_ANIM_DIVINE_BEAM: i32 = 1;
pub const SPAWN_ANIM_WHITE_FLASH: i32 = 2;

pub const ANIM_TARGET_OWN: i32 = 0;
pub const ANIM_TARGET_ALL: i32 = 1;

pub const DEFAULT_SPAWN_ANIM_COLOR: u32 = 2_633_973;

const MAX_SHATTER_EFFECTS: usize = 32;
const MAX_SPAWN_EFFECTS: usize = 32;
const NUM_SHARDS: usize = 13;
const SHATTER_STEPS: usize = 120;
const SHARD_GRAVITY: f32 = 610.0;

#[derive(Clone, Copy, Debug)]
pub struct CapturedTeeLayer {
    pub texture: TextureHandle,
    pub color: ColorRgba,
    pub center: Vec2,
    pub size: Vec2,
    pub angle: f32,
    pub uv_start: Vec2,
    pub uv_size: Vec2,
    pub is_body: bool,
}

#[derive(Clone, Default)]
pub struct CapturedTeePose {
    pub layers: Vec<CapturedTeeLayer>,
    pub size: f32,
    pub body_color: ColorRgba,
    pub alpha: f32,
    pub frame: u64,
    pub seed: u32,
}

#[derive(Clone, Copy)]
struct Shard {
    center: Vec2,
    prev_center: Vec2,
    vel: Vec2,
    size: Vec2,
    angle: f32,
    prev_angle: f32,
    spin: f32,
    drag: f32,
}

#[derive(Clone, Copy)]
struct ShardVertex {
    rel_pos: Vec2,
    uv: Vec2,
    shard: usize,
}

struct ShatterLayer {
    texture: TextureHandle,
    color: ColorRgba,
    vertices: Vec<ShardVertex>,
}

struct ShatterEffect {
    origin: Vec2,
    alpha: f32,
    time_s: f32,
    duration_s: f32,
    step: usize,
    shards: [Shard; NUM_SHARDS],
    layers: Vec<ShatterLayer>,
}

#[derive(Clone, Copy)]
struct DissolveMote {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    life: f32,
    life_span: f32,
    rot: f32,
    spin: f32,
    color: ColorRgba,
}

struct DissolveEffect {
    motes: Vec<DissolveMote>,
    flash_pos: Vec2,
    flash_color: ColorRgba,
    time_s: f32,
    duration_s: f32,
    alpha: f32,
}

#[derive(Clone, Copy)]
struct SpawnMote {
    offset_x: f32,
    height_y: f32,
    speed_y: f32,
    size: f32,
    phase: f32,
}

struct SpawnEffect {
    pos: Vec2,
    mode: i32,
    color: ColorRgba,
    alpha: f32,
    time_s: f32,
    duration_s: f32,
    motes: Vec<SpawnMote>,
}

#[derive(Clone, Copy)]
struct MaskTex {
    glow: TextureHandle,
    beam_v: TextureHandle,
    ring: TextureHandle,
}

impl Default for MaskTex {
    fn default() -> Self {
        Self {
            glow: TextureHandle::default(),
            beam_v: TextureHandle::default(),
            ring: TextureHandle::default(),
        }
    }
}

fn mask_falloff(d: f32) -> f32 {
    if d >= 1.0 {
        return 0.0;
    }
    let inv = 1.0 - d;
    inv.powf(1.4) * (0.4 + 0.6 * inv)
}

fn build_mask_tex(
    gfx: &mut Graphics,
    width: usize,
    height: usize,
    name: &str,
    alpha_fn: impl Fn(f32, f32) -> f32,
) -> TextureHandle {
    let mut data = vec![255u8; width * height * 4];
    for y in 0..height {
        let dy = (y as f32 + 0.5) / height as f32 * 2.0 - 1.0;
        for x in 0..width {
            let dx = (x as f32 + 0.5) / width as f32 * 2.0 - 1.0;
            let a = (alpha_fn(dx, dy).clamp(0.0, 1.0) * 255.0).round() as u8;
            data[(y * width + x) * 4 + 3] = a;
        }
    }
    let info = renet_image::ImageInfo {
        width,
        height,
        format: renet_image::ImageFormat::Rgba,
        data,
    };
    gfx.load_texture_raw_move(info, 0, Some(name))
}

impl MaskTex {
    fn ensure(&mut self, gfx: &mut Graphics) {
        if !self.glow.is_valid() {
            self.glow = build_mask_tex(gfx, 64, 64, "re_spawn_glow", |dx, dy| {
                mask_falloff((dx * dx + dy * dy).sqrt())
            });
        }
        if !self.beam_v.is_valid() {
            self.beam_v = build_mask_tex(gfx, 64, 8, "re_spawn_beam_v", |dx, _dy| {
                mask_falloff(dx.abs())
            });
        }
        if !self.ring.is_valid() {
            self.ring = build_mask_tex(gfx, 128, 128, "re_spawn_ring", |dx, dy| {
                let d = (dx * dx + dy * dy).sqrt();
                if d >= 1.0 {
                    0.0
                } else {
                    let band = (d - 0.78) / 0.085;
                    (-band * band).exp() * ((1.0 - d) / 0.1).clamp(0.0, 1.0)
                }
            });
        }
    }

    fn unload(&mut self, gfx: &mut Graphics) {
        for t in [&mut self.glow, &mut self.beam_v, &mut self.ring] {
            if t.is_valid() {
                gfx.unload_texture(t);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnTeeVisual {
    pub scale_mul: f32,
    pub white_aura_alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct MaterializeState {
    pub progress: f32,
    pub color: ColorRgba,
    pub alpha: f32,
}

/// Manages active death shatter/dissolve and respawn beam/materialize effects.
pub struct DeathSpawnFxTracker {
    frame: u64,
    poses: Vec<CapturedTeePose>,
    shatters: Vec<ShatterEffect>,
    dissolves: Vec<DissolveEffect>,
    spawns: Vec<SpawnEffect>,
    masks: MaskTex,
    event_counter: u32,
}

impl Default for DeathSpawnFxTracker {
    fn default() -> Self {
        Self {
            frame: 1,
            poses: (0..renet_protocol::system::MAX_CLIENTS as usize)
                .map(|_| CapturedTeePose::default())
                .collect(),
            shatters: Vec::new(),
            dissolves: Vec::new(),
            spawns: Vec::new(),
            masks: MaskTex::default(),
            event_counter: 1,
        }
    }
}

pub fn is_target_client(target_mode: i32, client_id: i32, local_ids: [i32; 2]) -> bool {
    if target_mode == ANIM_TARGET_ALL {
        return true;
    }
    client_id >= 0 && (client_id == local_ids[0] || client_id == local_ids[1])
}

pub fn should_hide_vanilla_death_particles(
    cfg: &ExtentedConfig,
    client_id: i32,
    local_ids: [i32; 2],
    has_pose: bool,
) -> bool {
    if cfg.death_anim == DEATH_ANIM_OFF || cfg.death_anim_hide_particles == 0 {
        return false;
    }
    if !is_target_client(cfg.death_anim_target, client_id, local_ids) {
        return false;
    }
    cfg.death_anim != DEATH_ANIM_SHATTER || has_pose
}

pub fn should_hide_vanilla_spawn_particles(cfg: &ExtentedConfig, is_own: bool) -> bool {
    cfg.spawn_anim != SPAWN_ANIM_OFF
        && cfg.spawn_anim_hide_particles != 0
        && (cfg.spawn_anim_target == ANIM_TARGET_ALL || is_own)
}

impl DeathSpawnFxTracker {
    pub fn reset(&mut self) {
        self.shatters.clear();
        self.dissolves.clear();
        self.spawns.clear();
        for pose in &mut self.poses {
            *pose = CapturedTeePose::default();
        }
    }

    pub fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    pub fn capture_pose(&mut self, client_id: usize, mut pose: CapturedTeePose) {
        if client_id >= self.poses.len() {
            return;
        }
        pose.frame = self.frame;
        self.poses[client_id] = pose;
    }

    pub fn has_recent_pose(&self, client_id: i32) -> bool {
        if !(0..self.poses.len() as i32).contains(&client_id) {
            return false;
        }
        let p = &self.poses[client_id as usize];
        !p.layers.is_empty() && p.frame.saturating_add(3) >= self.frame
    }

    pub fn spawn_death(
        &mut self,
        cfg: &ExtentedConfig,
        collision: &Collision,
        pos: Vec2,
        client_id: i32,
        local_ids: [i32; 2],
        alpha: f32,
        fallback_color: ColorRgba,
    ) -> bool {
        if cfg.death_anim == DEATH_ANIM_OFF
            || !is_target_client(cfg.death_anim_target, client_id, local_ids)
        {
            return false;
        }
        let dur_s = cfg.death_anim_duration.clamp(200, 2000) as f32 / 1000.0;
        let idx = usize::try_from(client_id).ok().filter(|&i| i < self.poses.len());
        let seed_base = self.event_counter.wrapping_mul(2_654_435_761);
        self.event_counter = self.event_counter.wrapping_add(1);

        if cfg.death_anim == DEATH_ANIM_SHATTER {
            let Some(ci) = idx else {
                return false;
            };
            let pose = &mut self.poses[ci];
            if pose.layers.is_empty() || pose.frame.saturating_add(3) < self.frame {
                return false;
            }
            let captured = std::mem::take(pose);
            if self.shatters.len() >= MAX_SHATTER_EFFECTS {
                self.shatters.remove(0);
            }
            self.shatters.push(build_shatter(
                pos,
                alpha * captured.alpha,
                dur_s,
                &captured,
                collision,
                seed_base,
            ));
            return true;
        }

        let body_col = idx
            .and_then(|ci| {
                let p = &self.poses[ci];
                (!p.layers.is_empty()).then_some(p.body_color)
            })
            .unwrap_or(fallback_color);
        if self.dissolves.len() >= MAX_SHATTER_EFFECTS {
            self.dissolves.remove(0);
        }
        self.dissolves.push(build_dissolve(
            pos,
            alpha,
            dur_s,
            body_col,
            seed_base,
        ));
        true
    }

    pub fn spawn_respawn(
        &mut self,
        cfg: &ExtentedConfig,
        pos: Vec2,
        is_own: bool,
        alpha: f32,
    ) -> bool {
        if cfg.spawn_anim == SPAWN_ANIM_OFF {
            return false;
        }
        if cfg.spawn_anim_target == ANIM_TARGET_OWN && !is_own {
            return false;
        }
        if self.spawns.len() >= MAX_SPAWN_EFFECTS {
            self.spawns.remove(0);
        }
        let dur_s = if cfg.spawn_anim == SPAWN_ANIM_DIVINE_BEAM {
            0.88
        } else {
            0.56
        };
        let seed_base = self.event_counter.wrapping_mul(1_597_334_677);
        self.event_counter = self.event_counter.wrapping_add(1);
        let col = unpack_hsla_color(cfg.spawn_anim_color, 1.0);
        let mote_count = if cfg.spawn_anim == SPAWN_ANIM_DIVINE_BEAM {
            34
        } else {
            16
        };
        let mut motes = Vec::with_capacity(mote_count);
        for i in 0..mote_count {
            let s = seed_base.wrapping_add(i as u32 * 97);
            motes.push(SpawnMote {
                offset_x: (hash01(s) - 0.5) * 58.0,
                height_y: hash01(s.wrapping_add(1)) * 44.0 - 20.0,
                speed_y: 100.0 + hash01(s.wrapping_add(2)) * 280.0,
                size: 2.0 + hash01(s.wrapping_add(3)) * 4.2,
                phase: hash01(s.wrapping_add(4)) * TAU,
            });
        }
        self.spawns.push(SpawnEffect {
            pos,
            mode: cfg.spawn_anim,
            color: col,
            alpha,
            time_s: 0.0,
            duration_s: dur_s,
            motes,
        });
        true
    }

    pub fn unload(&mut self, gfx: &mut Graphics) {
        self.masks.unload(gfx);
    }

    /// Returns temporary scale/glow hint for a tee that just respawned under Divine beam.
    pub fn spawn_tee_visual(&self, pos: Vec2) -> SpawnTeeVisual {
        let mut best = SpawnTeeVisual {
            scale_mul: 1.0,
            white_aura_alpha: 0.0,
        };
        for s in &self.spawns {
            if s.mode != SPAWN_ANIM_DIVINE_BEAM || distance(pos, s.pos) > 56.0 {
                continue;
            }
            let p = (s.time_s / 0.34).clamp(0.0, 1.0);
            if p >= 1.0 {
                continue;
            }
            let aura = (1.0 - p) * (1.0 - p) * 0.55 * s.alpha;
            let pop = 1.0 + 0.10 * (1.0 - p) * (p * PI).sin();
            if aura > best.white_aura_alpha {
                best.white_aura_alpha = aura;
                best.scale_mul = pop;
            }
        }
        best
    }

    /// Returns active futuristic bottom-to-top scanline materialization state if a tee spawned nearby.
    pub fn materialize_state(&self, pos: Vec2) -> Option<MaterializeState> {
        let mut best: Option<MaterializeState> = None;
        for s in &self.spawns {
            if s.mode != SPAWN_ANIM_WHITE_FLASH || distance(pos, s.pos) > 96.0 {
                continue;
            }
            let p = (s.time_s / s.duration_s).clamp(0.0, 1.0);
            if p < 1.0 {
                best = Some(MaterializeState {
                    progress: p,
                    color: s.color,
                    alpha: s.alpha,
                });
            }
        }
        best
    }

    /// Draws the unmaterialized upper portion as a crisp pure-white silhouette matching `AnimState`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_tee_white_silhouette(
        gfx: &mut Graphics,
        body_pos: Vec2,
        back_foot: (Vec2, f32),
        front_foot: (Vec2, f32),
        size: f32,
        stretch: Vec2,
        alpha: f32,
    ) {
        gfx.texture_clear();
        gfx.blend_normal();
        gfx.quads_begin();
        gfx.set_color_rgba(1.0, 1.0, 1.0, alpha);

        // Back foot capsule/oval
        draw_filled_ellipse(
            gfx,
            back_foot.0,
            size * 0.24 * stretch.x,
            size * 0.125 * stretch.y,
            back_foot.1,
            16,
        );
        // Main tee body sphere
        draw_filled_ellipse(
            gfx,
            body_pos,
            size * 0.44 * stretch.x,
            size * 0.44 * stretch.y,
            0.0,
            28,
        );
        // Front foot capsule/oval
        draw_filled_ellipse(
            gfx,
            front_foot.0,
            size * 0.24 * stretch.x,
            size * 0.125 * stretch.y,
            front_foot.1,
            16,
        );
        gfx.quads_end();
        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    }

    /// Renders the futuristic glowing scanline laser across `scan_y` right over the cutoff.
    pub fn render_materialize_scanline(
        &mut self,
        gfx: &mut Graphics,
        tee_pos: Vec2,
        size: f32,
        scan_y: f32,
        st: MaterializeState,
        legacy_fx: bool,
    ) {
        let p = st.progress.clamp(0.0, 1.0);
        let fade = ((1.0 - p) / 0.16).clamp(0.0, 1.0) * (p / 0.06).clamp(0.0, 1.0);
        if fade <= 0.005 {
            return;
        }
        let span = size * 0.62;
        if gfx.supports_fx_shaders() && !legacy_fx {
            gfx.blend_additive();
            let half_h = 10.0;
            let params = [
                p,
                span,
                half_h,
                0.0,
                st.progress * 2.5,
                fade,
                0.0,
                1.0,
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
                FxShaderId::SpawnFx,
                QuadItem::new(tee_pos.x, scan_y, span * 2.9, half_h * 2.0),
                0.0,
                ColorRgba::new(st.color.r, st.color.g, st.color.b, st.alpha),
                params,
            );
            gfx.blend_normal();
            return;
        }
        self.masks.ensure(gfx);
        let scan_col = mix_white(st.color, 0.55, 1.0);

        gfx.blend_additive();
        gfx.texture_set(self.masks.glow);
        gfx.quads_begin();
        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(scan_col.r, scan_col.g, scan_col.b, 0.65 * fade * st.alpha);
        gfx.quads_draw(&mut [QuadItem::new(tee_pos.x, scan_y, span * 2.3, 14.0)]);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 0.85 * fade * st.alpha);
        gfx.quads_draw(&mut [QuadItem::new(tee_pos.x, scan_y, span * 1.9, 4.5)]);
        gfx.quads_end();

        gfx.texture_clear();
        gfx.quads_begin();
        emit_segment_quad(
            gfx,
            Vec2::new(tee_pos.x - span, scan_y),
            Vec2::new(tee_pos.x + span, scan_y),
            2.2,
            ColorRgba::new(1.0, 1.0, 1.0, 0.96 * fade * st.alpha),
        );
        gfx.quads_end();
        gfx.blend_normal();
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    }

    pub fn active_count(&self) -> usize {
        self.shatters.len() + self.dissolves.len() + self.spawns.len()
    }

    pub fn step_and_render(
        &mut self,
        gfx: &mut Graphics,
        collision: &Collision,
        screen_top_y: f32,
        dt: f32,
        legacy_fx: bool,
    ) {
        if self.active_count() == 0 {
            return;
        }
        let use_vulkan_fx = gfx.supports_fx_shaders() && !legacy_fx;
        if !use_vulkan_fx {
            self.masks.ensure(gfx);
        }
        for sh in &mut self.shatters {
            sh.time_s += dt;
            render_shatter(gfx, sh, collision, use_vulkan_fx);
        }
        self.shatters.retain(|sh| sh.time_s < sh.duration_s);

        for ds in &mut self.dissolves {
            ds.time_s += dt;
            step_and_render_dissolve(gfx, ds, dt, use_vulkan_fx);
        }
        self.dissolves.retain(|ds| ds.time_s < ds.duration_s);

        for sp in &mut self.spawns {
            sp.time_s += dt;
            render_spawn_effect(gfx, sp, &self.masks, screen_top_y, use_vulkan_fx);
        }
        self.spawns.retain(|sp| sp.time_s < sp.duration_s);

        gfx.wrap_normal();
        gfx.blend_normal();
        gfx.texture_clear();
        gfx.quads_set_subset(0.0, 0.0, 1.0, 1.0);
        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
    }
}

fn rotate_vec(p: Vec2, axis: Vec2) -> Vec2 {
    Vec2::new(p.x * axis.x - p.y * axis.y, p.x * axis.y + p.y * axis.x)
}

fn build_shatter(
    pos: Vec2,
    alpha: f32,
    duration_s: f32,
    pose: &CapturedTeePose,
    collision: &Collision,
    seed: u32,
) -> ShatterEffect {
    let base = pose.size.max(32.0);
    let start_ang = hash01(seed) * TAU;
    let mut shards = [Shard {
        center: Vec2::new(0.0, 0.0),
        prev_center: Vec2::new(0.0, 0.0),
        vel: Vec2::new(0.0, 0.0),
        size: Vec2::new(8.0, 8.0),
        angle: 0.0,
        prev_angle: 0.0,
        spin: 0.0,
        drag: 1.0,
    }; NUM_SHARDS];

    for (i, shard) in shards.iter_mut().enumerate() {
        let s = seed.wrapping_add(i as u32 * 37);
        let inner = i < 4;
        let step = if inner {
            i as f32 / 4.0
        } else {
            (i - 4) as f32 / 9.0
        };
        let ang = start_ang + step * TAU + (hash01(s) - 0.5) * 0.4;
        let dir = Vec2::new(ang.cos(), ang.sin());
        let rad = base
            * if inner {
                0.06 + hash01(s + 1) * 0.09
            } else {
                0.24 + hash01(s + 1) * 0.12
            };
        let spd = if inner {
            95.0 + hash01(s + 2) * 80.0
        } else {
            170.0 + hash01(s + 2) * 120.0
        };
        shard.center = dir * rad;
        shard.vel = dir * spd + Vec2::new(0.0, -(45.0 + hash01(s + 3) * 65.0));
        shard.spin = (3.0 + hash01(s + 4) * 7.0) * if hash01(s + 5) < 0.5 { -1.0 } else { 1.0 };
    }

    let mut layers = Vec::with_capacity(pose.layers.len());
    let mut areas = [0.0f32; NUM_SHARDS];
    for src in &pose.layers {
        let vertices = clip_layer_to_shards(src, &shards, src.is_body.then_some(&mut areas));
        if !vertices.is_empty() {
            layers.push(ShatterLayer {
                texture: src.texture,
                color: src.color,
                vertices,
            });
        }
    }

    let mean_area = (base * base / NUM_SHARDS as f32).max(1.0);
    for (i, shard) in shards.iter_mut().enumerate() {
        let rel_area = (areas[i] / mean_area).max(0.1);
        shard.drag = (1.0 / rel_area).clamp(0.55, 2.2);
        let side = (areas[i].sqrt() * 0.65).clamp(5.0, 14.0);
        shard.size = Vec2::new(side, side);
        let mut offset = shard.center;
        let mut world = pos;
        collision.move_box(&mut world, &mut offset, shard.size, Vec2::new(0.0, 0.0), None);
        shard.center = world;
        shard.prev_center = world;
    }

    ShatterEffect {
        origin: pos,
        alpha,
        time_s: 0.0,
        duration_s,
        step: 0,
        shards,
        layers,
    }
}

fn clip_layer_to_shards(
    layer: &CapturedTeeLayer,
    shards: &[Shard; NUM_SHARDS],
    mut body_areas: Option<&mut [f32; NUM_SHARDS]>,
) -> Vec<ShardVertex> {
    if !layer.texture.is_valid() || layer.size.x.abs() < 0.01 || layer.size.y.abs() < 0.01 {
        return Vec::new();
    }
    let axis = Vec2::new(layer.angle.cos(), layer.angle.sin());
    let inv_axis = Vec2::new(axis.x, -axis.y);
    let x = rotate_vec(Vec2::new(layer.size.x * 0.5, 0.0), axis);
    let y = rotate_vec(Vec2::new(0.0, layer.size.y * 0.5), axis);
    let c = layer.center;

    let mut out = Vec::with_capacity(NUM_SHARDS * 8);
    for (si, shard) in shards.iter().enumerate() {
        let mut poly = [Vec2::new(0.0, 0.0); 4 + NUM_SHARDS];
        poly[0] = c - x - y;
        poly[1] = c + x - y;
        poly[2] = c + x + y;
        poly[3] = c - x + y;
        let mut count = 4usize;

        for (oi, other) in shards.iter().enumerate() {
            if oi == si {
                continue;
            }
            let normal = other.center - shard.center;
            let mid = (other.center + shard.center) * 0.5;
            let mut clipped = [Vec2::new(0.0, 0.0); 4 + NUM_SHARDS];
            let mut num = 0usize;
            let mut prev = poly[count - 1];
            let mut prev_dist = (prev.x - mid.x) * normal.x + (prev.y - mid.y) * normal.y;
            for cur in poly.iter().copied().take(count) {
                let dist = (cur.x - mid.x) * normal.x + (cur.y - mid.y) * normal.y;
                if (prev_dist < 0.0) != (dist < 0.0) {
                    let denom = prev_dist - dist;
                    let t = if denom.abs() > 1e-6 { prev_dist / denom } else { 0.5 };
                    clipped[num] = mix(prev, cur, t);
                    num += 1;
                }
                if dist < 0.0 {
                    clipped[num] = cur;
                    num += 1;
                }
                prev = cur;
                prev_dist = dist;
            }
            count = num;
            if count < 3 {
                break;
            }
            poly[..count].copy_from_slice(&clipped[..count]);
        }
        if count < 3 {
            continue;
        }
        let mut j = 1usize;
        while j + 1 < count {
            let indices = [0, j, (j + 2).min(count - 1), j + 1];
            let mut pts = [Vec2::new(0.0, 0.0); 4];
            for (k, &idx) in indices.iter().enumerate() {
                let p = poly[idx];
                pts[k] = p;
                let local = rotate_vec(p - c, inv_axis);
                let uv_norm = Vec2::new(local.x / layer.size.x + 0.5, local.y / layer.size.y + 0.5);
                let uv = Vec2::new(
                    layer.uv_start.x + uv_norm.x * layer.uv_size.x,
                    layer.uv_start.y + uv_norm.y * layer.uv_size.y,
                );
                out.push(ShardVertex {
                    rel_pos: p - shard.center,
                    uv,
                    shard: si,
                });
            }
            if let Some(areas) = body_areas.as_deref_mut() {
                let a = pts[3] - pts[0];
                let b = pts[2] - pts[1];
                areas[si] += 0.5 * (a.x * b.y - a.y * b.x).abs();
            }
            j += 2;
        }
    }
    out
}

fn step_shard(shard: &mut Shard, collision: &Collision, delta: f32) {
    shard.prev_center = shard.center;
    shard.prev_angle = shard.angle;
    if shard.vel == Vec2::new(0.0, 0.0) {
        return;
    }
    let travel = -(-shard.drag * delta).exp_m1() / shard.drag;
    let mut movement = shard.vel * travel
        + Vec2::new(0.0, SHARD_GRAVITY * (delta - travel) / shard.drag);
    shard.vel += (Vec2::new(0.0, SHARD_GRAVITY) - shard.vel * shard.drag) * travel;
    let spin_drag = shard.drag * 0.5;
    let rot = -shard.spin * (-spin_drag * delta).exp_m1() / spin_drag;
    shard.angle += rot;
    shard.spin -= rot * spin_drag;

    let orig_mov = movement;
    let bounce = 0.32 + 0.14 * shard.drag;
    collision.move_box(
        &mut shard.center,
        &mut movement,
        shard.size,
        Vec2::new(bounce, bounce),
        None,
    );
    let hit_x = (movement.x - orig_mov.x).abs() > 1e-4;
    let hit_y = (movement.y - orig_mov.y).abs() > 1e-4;
    if !hit_x && !hit_y {
        return;
    }
    shard.vel.x *= if hit_x { -bounce } else { 0.78 };
    shard.vel.y *= if hit_y { -bounce } else { 0.85 };
    shard.spin *= -0.65;
    if hit_y && orig_mov.y > 0.0 && shard.vel.y.abs() < 24.0 {
        shard.vel.y = 0.0;
        shard.spin = shard.vel.x / shard.size.x.max(1.0);
        if shard.vel.x.abs() < 8.0 {
            shard.vel.x = 0.0;
            shard.spin = 0.0;
        }
    }
}

fn render_shatter(
    gfx: &mut Graphics,
    effect: &mut ShatterEffect,
    collision: &Collision,
    use_vulkan_fx: bool,
) {
    let t = clamp_f32(mix_f32(0.02, 1.0, effect.time_s / effect.duration_s), 0.0, 1.0);
    let fade = clamp_f32((1.0 - t) / 0.45, 0.0, 1.0);
    let alpha = effect.alpha * fade * fade * (3.0 - 2.0 * fade);
    if alpha <= 0.002 {
        return;
    }

    let target = t * SHATTER_STEPS as f32;
    let max_substeps = 8;
    let mut advanced = 0;
    while (effect.step as f32) < target && advanced < max_substeps {
        for shard in &mut effect.shards {
            step_shard(shard, collision, 1.0 / SHATTER_STEPS as f32);
        }
        effect.step += 1;
        advanced += 1;
    }
    let blend = clamp_f32(target - (effect.step.saturating_sub(1)) as f32, 0.0, 1.0);
    let mut positions = [Vec2::new(0.0, 0.0); NUM_SHARDS];
    let mut axes = [Vec2::new(1.0, 0.0); NUM_SHARDS];
    for i in 0..NUM_SHARDS {
        let s = &effect.shards[i];
        positions[i] = mix(s.prev_center, s.center, blend);
        let a = s.prev_angle + (s.angle - s.prev_angle) * blend;
        axes[i] = Vec2::new(a.cos(), a.sin());
    }

    gfx.blend_normal();
    gfx.quads_set_rotation(0.0);
    for layer in &effect.layers {
        gfx.texture_set(layer.texture);
        gfx.quads_begin();
        gfx.set_color_rgba(
            layer.color.r,
            layer.color.g,
            layer.color.b,
            alpha * layer.color.a,
        );
        for chunk in layer.vertices.chunks_exact(4) {
            let si = chunk[0].shard;
            let pos = positions[si];
            let axis = axes[si];
            let pt = |k: usize| pos + rotate_vec(chunk[k].rel_pos, axis);
            let p0 = pt(0);
            let p1 = pt(1);
            let p2 = pt(2);
            let p3 = pt(3);
            gfx.quads_set_subset_free(
                chunk[0].uv.x,
                chunk[0].uv.y,
                chunk[1].uv.x,
                chunk[1].uv.y,
                chunk[2].uv.x,
                chunk[2].uv.y,
                chunk[3].uv.x,
                chunk[3].uv.y,
                0,
            );
            gfx.quads_draw_freeform(&[FreeformItem::new(
                p0.x, p0.y, p1.x, p1.y, p2.x, p2.y, p3.x, p3.y,
            )]);
        }
        gfx.quads_end();
    }
    if use_vulkan_fx {
        gfx.blend_additive();
        if t < 0.28 {
            let fp = t / 0.28;
            let rad = mix_f32(12.0, 86.0, 1.0 - (1.0 - fp).powi(2));
            let sz = rad * 2.0 / 0.72;
            let mut b_params = [0.0f32; 16];
            b_params[0] = fp;
            b_params[1] = (BurstStyle::Lightning as u32) as f32;
            b_params[2] = fp * 1.4;
            b_params[3] = 1.0;
            b_params[4] = 1.0;
            b_params[5] = 0.95;
            b_params[6] = 0.9;
            b_params[7] = (effect.origin.x as i32 as u32 % 512) as f32;
            gfx.draw_fx_quad(
                FxShaderId::HookBurst,
                QuadItem::new(effect.origin.x, effect.origin.y, sz, sz),
                0.0,
                ColorRgba::new(0.85, 0.92, 1.0, (1.0 - fp) * 0.75 * alpha),
                b_params,
            );
            let mut glow_p = [0.0f32; 16];
            glow_p[0] = 2.4;
            glow_p[1] = 1.25;
            glow_p[2] = 1.4;
            gfx.draw_fx_quad(
                FxShaderId::BaseGlow,
                QuadItem::new(
                    effect.origin.x,
                    effect.origin.y,
                    110.0 * (1.0 - fp * 0.4),
                    110.0 * (1.0 - fp * 0.4),
                ),
                0.0,
                ColorRgba::new(0.85, 0.94, 1.0, (1.0 - fp).powi(2) * 0.55 * alpha),
                glow_p,
            );
        }
        if t < 0.72 {
            let mut ember_p = [0.0f32; 16];
            ember_p[0] = 2.6;
            ember_p[1] = 1.15;
            ember_p[2] = 1.6;
            let e_fade = (1.0 - t / 0.72) * alpha * 0.58;
            for (si, pos) in positions.iter().enumerate() {
                if si % 2 != 0 {
                    continue;
                }
                let v = effect.shards[si].vel;
                let spd = ((v.x * v.x + v.y * v.y).sqrt() * 0.05).min(26.0);
                let sz = (8.0 + spd * 0.2) * (1.0 - t * 0.5);
                gfx.draw_fx_quad(
                    FxShaderId::BaseGlow,
                    QuadItem::new(pos.x, pos.y, sz, sz),
                    0.0,
                    ColorRgba::new(0.92, 0.96, 1.0, e_fade),
                    ember_p,
                );
            }
        }
        gfx.blend_normal();
    }
    let _ = effect.origin;
}

fn build_dissolve(
    pos: Vec2,
    alpha: f32,
    duration_s: f32,
    body_col: ColorRgba,
    seed: u32,
) -> DissolveEffect {
    let mut motes = Vec::with_capacity(42);
    for i in 0..42 {
        let s = seed.wrapping_add(i as u32 * 53);
        let a = hash01(s) * TAU;
        let rad = hash01(s + 1).sqrt() * 24.0;
        let offset = Vec2::new(a.cos(), a.sin()) * rad;
        let out_dir = Vec2::new(a.cos(), a.sin());
        let mix_w = hash01(s + 2) * 0.45;
        motes.push(DissolveMote {
            pos: pos + offset,
            vel: out_dir * (35.0 + hash01(s + 3) * 140.0)
                + Vec2::new(0.0, -(40.0 + hash01(s + 4) * 110.0)),
            size: 3.5 + hash01(s + 5) * 6.0,
            life: 0.0,
            life_span: duration_s * (0.55 + hash01(s + 6) * 0.45),
            rot: hash01(s + 7) * TAU,
            spin: (hash01(s + 8) - 0.5) * 10.0,
            color: mix_white(body_col, mix_w, 1.0),
        });
    }
    DissolveEffect {
        motes,
        flash_pos: pos,
        flash_color: body_col,
        time_s: 0.0,
        duration_s,
        alpha,
    }
}

fn step_and_render_dissolve(
    gfx: &mut Graphics,
    ds: &mut DissolveEffect,
    dt: f32,
    use_vulkan_fx: bool,
) {
    let p = (ds.time_s / ds.duration_s).clamp(0.0, 1.0);
    if use_vulkan_fx {
        gfx.blend_additive();
        if p < 0.36 {
            let fp = p / 0.36;
            let rad = mix_f32(14.0, 92.0, 1.0 - (1.0 - fp).powi(2));
            let sz = rad * 2.0 / 0.72;
            let core = mix_white(ds.flash_color, 0.65, 1.0);
            let mut b_params = [0.0f32; 16];
            b_params[0] = fp;
            b_params[1] = (BurstStyle::Magic as u32) as f32;
            b_params[2] = fp * 1.6;
            b_params[3] = 1.0;
            b_params[4] = core.r;
            b_params[5] = core.g;
            b_params[6] = core.b;
            b_params[7] = (ds.flash_pos.x as i32 as u32 % 512) as f32;
            gfx.draw_fx_quad(
                FxShaderId::HookBurst,
                QuadItem::new(ds.flash_pos.x, ds.flash_pos.y, sz, sz),
                0.0,
                ColorRgba::new(ds.flash_color.r, ds.flash_color.g, ds.flash_color.b, (1.0 - fp) * ds.alpha),
                b_params,
            );
            let mut glow_p = [0.0f32; 16];
            glow_p[0] = 2.2;
            glow_p[1] = 1.2;
            glow_p[2] = 1.4;
            gfx.draw_fx_quad(
                FxShaderId::BaseGlow,
                QuadItem::new(
                    ds.flash_pos.x,
                    ds.flash_pos.y,
                    120.0 * (1.0 - fp * 0.3),
                    120.0 * (1.0 - fp * 0.3),
                ),
                0.0,
                ColorRgba::new(core.r, core.g, core.b, (1.0 - fp).powi(2) * 0.65 * ds.alpha),
                glow_p,
            );
        }
        let mut mote_p = [0.0f32; 16];
        mote_p[0] = 2.5;
        mote_p[1] = 1.25;
        mote_p[2] = 1.5;
        for m in &mut ds.motes {
            m.life += dt;
            if m.life >= m.life_span {
                continue;
            }
            let drag = 0.25_f32.powf(dt);
            m.vel = m.vel * drag + Vec2::new(0.0, -55.0 * dt);
            m.pos += m.vel * dt;
            m.rot += m.spin * dt;
            let mp = m.life / m.life_span;
            let fade = (1.0 - mp) * (1.0 - mp);
            let sz = m.size * 2.6 * (1.0 - mp * 0.55);
            gfx.draw_fx_quad(
                FxShaderId::BaseGlow,
                QuadItem::new(m.pos.x, m.pos.y, sz * 1.35, sz),
                m.rot,
                ColorRgba::new(m.color.r, m.color.g, m.color.b, 0.92 * fade * ds.alpha),
                mote_p,
            );
        }
        gfx.blend_normal();
        return;
    }
    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();
    if p < 0.35 {
        let f = 1.0 - p / 0.35;
        emit_polygon_ring(
            gfx,
            ds.flash_pos,
            10.0 + p * 75.0,
            14.0 + p * 86.0,
            24,
            0.0,
            mix_white(ds.flash_color, 0.65, 0.7 * f * f * ds.alpha),
        );
    }
    for m in &mut ds.motes {
        m.life += dt;
        if m.life >= m.life_span {
            continue;
        }
        let drag = 0.25_f32.powf(dt);
        m.vel = m.vel * drag + Vec2::new(0.0, -55.0 * dt);
        m.pos += m.vel * dt;
        m.rot += m.spin * dt;
        let mp = m.life / m.life_span;
        let fade = (1.0 - mp) * (1.0 - mp);
        let sz = m.size * (1.0 - mp * 0.65);
        gfx.set_color(ColorRgba::new(
            m.color.r,
            m.color.g,
            m.color.b,
            0.9 * fade * ds.alpha,
        ));
        gfx.quads_set_rotation(m.rot);
        gfx.quads_draw(&mut [QuadItem::new(m.pos.x, m.pos.y, sz, sz)]);
    }
    gfx.quads_end();
}

fn draw_filled_ellipse(
    gfx: &mut Graphics,
    center: Vec2,
    rx: f32,
    ry: f32,
    angle: f32,
    segs: usize,
) {
    let n = segs.max(8);
    let (s, c) = angle.sin_cos();
    let ax = Vec2::new(c * rx, s * rx);
    let ay = Vec2::new(-s * ry, c * ry);
    let mut tris = Vec::with_capacity(n);
    for i in 0..n {
        let a0 = i as f32 * TAU / n as f32;
        let a1 = (i + 1) as f32 * TAU / n as f32;
        let p0 = center + ax * a0.cos() + ay * a0.sin();
        let p1 = center + ax * a1.cos() + ay * a1.sin();
        tris.push(FreeformItem::new(
            center.x, center.y, p0.x, p0.y, p1.x, p1.y, p1.x, p1.y,
        ));
    }
    gfx.quads_draw_freeform(&tris);
}

fn render_spawn_effect(
    gfx: &mut Graphics,
    sp: &SpawnEffect,
    masks: &MaskTex,
    screen_top_y: f32,
    use_vulkan_fx: bool,
) {
    let p = (sp.time_s / sp.duration_s).clamp(0.0, 1.0);
    if use_vulkan_fx {
        render_spawn_effect_vulkan(gfx, sp, p, screen_top_y);
        return;
    }
    if sp.mode == SPAWN_ANIM_WHITE_FLASH {
        // Futuristic materialization floor holo pad + ascending tech sparks
        let fade_in = (p / 0.10).clamp(0.0, 1.0);
        let fade_out = ((1.0 - p) / 0.30).clamp(0.0, 1.0);
        let env = fade_in * fade_out * sp.alpha;
        if env <= 0.002 {
            return;
        }
        gfx.texture_set(masks.glow);
        gfx.blend_additive();
        gfx.quads_begin();
        gfx.quads_set_rotation(0.0);
        let base_c = mix_white(sp.color, 0.55, 1.0);
        gfx.set_color_rgba(base_c.r, base_c.g, base_c.b, 0.42 * env);
        gfx.quads_draw(&mut [QuadItem::new(sp.pos.x, sp.pos.y + 18.0, 78.0, 22.0)]);
        for m in &sp.motes {
            let y = sp.pos.y + 16.0 - p * 46.0 - m.height_y * 0.4;
            let x = sp.pos.x + m.offset_x * 0.65;
            let sz = m.size * 0.75 * (1.0 - p * 0.5);
            gfx.set_color_rgba(1.0, 1.0, 1.0, 0.75 * env);
            gfx.quads_draw(&mut [QuadItem::new(x, y, sz, sz * 1.6)]);
        }
        gfx.quads_end();
        return;
    }

    // Divine beam extending offscreen above top edge of viewport
    let fade_in = (p / 0.10).clamp(0.0, 1.0);
    let fade_out = ((1.0 - p) / 0.62).clamp(0.0, 1.0);
    let env = fade_in * fade_out * fade_out * sp.alpha;
    if env <= 0.002 {
        return;
    }

    let base_col = sp.color;
    let mid_col = mix_white(base_col, 0.52, 1.0);
    let white_core = mix_white(base_col, 0.90, 1.0);
    let top_y = (screen_top_y - 360.0).min(sp.pos.y - 1600.0);
    let bot_y = sp.pos.y + 22.0;
    let pillar_h = (bot_y - top_y).max(240.0);
    let pillar_mid_y = (top_y + bot_y) * 0.5;
    let width_scale = mix_f32(1.42, 0.22, p.powf(1.4));

    // Soft-feathered offscreen vertical light columns
    gfx.blend_additive();
    gfx.texture_set(masks.beam_v);
    gfx.wrap_clamp();
    gfx.quads_begin();
    gfx.quads_set_rotation(0.0);

    gfx.set_color_rgba(base_col.r, base_col.g, base_col.b, 0.22 * env);
    gfx.quads_draw(&mut [QuadItem::new(
        sp.pos.x,
        pillar_mid_y,
        190.0 * width_scale,
        pillar_h,
    )]);
    gfx.set_color_rgba(mid_col.r, mid_col.g, mid_col.b, 0.48 * env);
    gfx.quads_draw(&mut [QuadItem::new(
        sp.pos.x,
        pillar_mid_y,
        88.0 * width_scale,
        pillar_h,
    )]);
    gfx.set_color_rgba(white_core.r, white_core.g, white_core.b, 0.86 * env);
    gfx.quads_draw(&mut [QuadItem::new(
        sp.pos.x,
        pillar_mid_y,
        28.0 * width_scale,
        pillar_h,
    )]);
    gfx.set_color_rgba(1.0, 1.0, 1.0, 0.94 * env);
    gfx.quads_draw(&mut [QuadItem::new(
        sp.pos.x,
        pillar_mid_y,
        9.0 * width_scale,
        pillar_h,
    )]);

    // Subtle flanking crepuscular god-rays fanning down from above
    for side in [-1.0f32, 1.0] {
        let ray_ang = side * 0.055;
        gfx.quads_set_rotation(ray_ang);
        gfx.set_color_rgba(mid_col.r, mid_col.g, mid_col.b, 0.20 * env);
        gfx.quads_draw(&mut [QuadItem::new(
            sp.pos.x + side * 42.0 * (1.0 - p * 0.35),
            pillar_mid_y,
            24.0 * width_scale,
            pillar_h * 1.02,
        )]);
    }
    gfx.quads_set_rotation(0.0);
    gfx.quads_end();

    // Elliptical ground radiance puddle & impact bloom
    gfx.wrap_normal();
    gfx.texture_set(masks.glow);
    gfx.quads_begin();
    gfx.set_color_rgba(base_col.r, base_col.g, base_col.b, 0.42 * env);
    gfx.quads_draw(&mut [QuadItem::new(sp.pos.x, sp.pos.y + 18.0, 145.0, 42.0)]);
    gfx.set_color_rgba(white_core.r, white_core.g, white_core.b, 0.72 * env);
    gfx.quads_draw(&mut [QuadItem::new(sp.pos.x, sp.pos.y + 18.0, 74.0, 22.0)]);
    gfx.set_color_rgba(mid_col.r, mid_col.g, mid_col.b, 0.46 * env);
    gfx.quads_draw(&mut [QuadItem::new(sp.pos.x, sp.pos.y, 115.0 * fade_in, 115.0 * fade_in)]);

    // Downward entry light streaks + ascending radiant motes
    for (i, m) in sp.motes.iter().enumerate() {
        let is_falling = i < 10 && p < 0.32;
        if is_falling {
            let fall_p = p / 0.32;
            let y = mix_f32(sp.pos.y - 420.0 - m.height_y * 6.0, sp.pos.y + 16.0, fall_p);
            let x = sp.pos.x + m.offset_x * 0.7;
            let a = (1.0 - fall_p) * 0.90 * sp.alpha;
            gfx.set_color_rgba(white_core.r, white_core.g, white_core.b, a);
            gfx.quads_draw(&mut [QuadItem::new(x, y, 3.2, 26.0)]);
        } else {
            let y = sp.pos.y + m.height_y - sp.time_s * m.speed_y;
            let x = sp.pos.x
                + m.offset_x * (1.0 - p * 0.30)
                + (sp.time_s * 4.5 + m.phase).sin() * 5.0;
            let sz = m.size * (1.0 - p * 0.50);
            gfx.set_color_rgba(white_core.r, white_core.g, white_core.b, 0.85 * env);
            gfx.quads_draw(&mut [QuadItem::new(x, y, sz, sz * 2.2)]);
        }
    }
    gfx.quads_end();

    // Expanding ground impact shockwave rings + central vector burst
    gfx.texture_set(masks.ring);
    gfx.quads_begin();
    let ring_r = mix_f32(12.0, 96.0, p.powf(0.55));
    let sz_w = ring_r * 2.0 / 0.78;
    gfx.set_color_rgba(white_core.r, white_core.g, white_core.b, 0.82 * env);
    gfx.quads_draw(&mut [QuadItem::new(sp.pos.x, sp.pos.y + 17.0, sz_w, sz_w * 0.36)]);
    if p < 0.52 {
        let fp = p / 0.52;
        let inner_sz = mix_f32(10.0, 62.0, fp) * 2.0 / 0.78;
        gfx.set_color_rgba(1.0, 1.0, 1.0, 0.88 * (1.0 - fp) * sp.alpha);
        gfx.quads_draw(&mut [QuadItem::new(sp.pos.x, sp.pos.y + 17.0, inner_sz, inner_sz * 0.36)]);
    }
    gfx.quads_end();

    gfx.texture_clear();
    gfx.quads_begin();
    let star_r = mix_f32(42.0, 8.0, p) * fade_in;
    draw_vector_star(
        gfx,
        sp.pos,
        star_r,
        p * 1.4,
        mix_white(base_col, 0.55, 0.45 * env),
        ColorRgba::new(1.0, 1.0, 1.0, 0.92 * env),
    );
    gfx.quads_end();
}

fn render_spawn_effect_vulkan(
    gfx: &mut Graphics,
    sp: &SpawnEffect,
    p: f32,
    screen_top_y: f32,
) {
    if sp.mode == SPAWN_ANIM_WHITE_FLASH {
        let fade_in = (p / 0.10).clamp(0.0, 1.0);
        let fade_out = ((1.0 - p) / 0.30).clamp(0.0, 1.0);
        let env = fade_in * fade_out * sp.alpha;
        if env <= 0.002 {
            return;
        }
        let base_c = mix_white(sp.color, 0.55, 1.0);
        gfx.blend_additive();
        let mut glow_p = [0.0f32; 16];
        glow_p[0] = 2.4;
        glow_p[1] = 1.15;
        glow_p[2] = 1.5;
        gfx.draw_fx_quad(
            FxShaderId::BaseGlow,
            QuadItem::new(sp.pos.x, sp.pos.y + 18.0, 88.0, 26.0),
            0.0,
            ColorRgba::new(base_c.r, base_c.g, base_c.b, 0.52 * env),
            glow_p,
        );
        for m in &sp.motes {
            let y = sp.pos.y + 16.0 - p * 50.0 - m.height_y * 0.45;
            let x = sp.pos.x + m.offset_x * 0.65;
            let sz = m.size * 1.45 * (1.0 - p * 0.45);
            gfx.draw_fx_quad(
                FxShaderId::BaseGlow,
                QuadItem::new(x, y, sz, sz * 1.9),
                0.0,
                ColorRgba::new(1.0, 1.0, 1.0, 0.85 * env),
                glow_p,
            );
        }
        gfx.blend_normal();
        return;
    }

    let fade_in = (p / 0.10).clamp(0.0, 1.0);
    let fade_out = ((1.0 - p) / 0.62).clamp(0.0, 1.0);
    let env = fade_in * fade_out * fade_out * sp.alpha;
    if env <= 0.002 {
        return;
    }

    let base_col = sp.color;
    let white_core = mix_white(base_col, 0.90, 1.0);
    let top_y = (screen_top_y - 360.0).min(sp.pos.y - 1600.0);
    let bot_y = sp.pos.y + 48.0;
    let pillar_h = (bot_y - top_y).max(240.0);
    let pillar_mid_y = (top_y + bot_y) * 0.5;
    let width_scale = mix_f32(1.42, 0.22, p.powf(1.4));
    let half_w = (150.0 * width_scale).max(115.0);

    gfx.blend_additive();
    let mut beam_p = [0.0f32; 16];
    beam_p[0] = p;
    beam_p[1] = width_scale;
    beam_p[2] = pillar_h;
    beam_p[3] = half_w;
    beam_p[4] = sp.time_s;
    beam_p[5] = env;
    beam_p[7] = 0.0;
    gfx.draw_fx_quad(
        FxShaderId::SpawnFx,
        QuadItem::new(sp.pos.x, pillar_mid_y, half_w * 2.0, pillar_h),
        0.0,
        ColorRgba::new(base_col.r, base_col.g, base_col.b, 1.0),
        beam_p,
    );

    let mut mote_p = [0.0f32; 16];
    mote_p[0] = 2.6;
    mote_p[1] = 1.25;
    mote_p[2] = 1.5;
    for (i, m) in sp.motes.iter().enumerate() {
        let is_falling = i < 10 && p < 0.32;
        if is_falling {
            let fall_p = p / 0.32;
            let y = mix_f32(sp.pos.y - 420.0 - m.height_y * 6.0, sp.pos.y + 16.0, fall_p);
            let x = sp.pos.x + m.offset_x * 0.7;
            let a = (1.0 - fall_p) * 0.92 * sp.alpha;
            gfx.draw_fx_quad(
                FxShaderId::BaseGlow,
                QuadItem::new(x, y, 6.0, 32.0),
                0.0,
                ColorRgba::new(white_core.r, white_core.g, white_core.b, a),
                mote_p,
            );
        } else {
            let y = sp.pos.y + m.height_y - sp.time_s * m.speed_y;
            let x = sp.pos.x
                + m.offset_x * (1.0 - p * 0.30)
                + (sp.time_s * 4.5 + m.phase).sin() * 5.0;
            let sz = m.size * 1.65 * (1.0 - p * 0.45);
            gfx.draw_fx_quad(
                FxShaderId::BaseGlow,
                QuadItem::new(x, y, sz, sz * 2.4),
                0.0,
                ColorRgba::new(white_core.r, white_core.g, white_core.b, 0.90 * env),
                mote_p,
            );
        }
    }

    let star_sz = mix_f32(64.0, 14.0, p) * fade_in * 1.6;
    let mut star_p = [0.0f32; 16];
    star_p[0] = 10.0;
    star_p[1] = 14.0;
    star_p[2] = 0.88;
    star_p[3] = 1.0;
    gfx.draw_fx_quad(
        FxShaderId::TeeTrail,
        QuadItem::new(sp.pos.x, sp.pos.y, star_sz, star_sz),
        p * 1.4,
        ColorRgba::new(base_col.r, base_col.g, base_col.b, 0.95 * env),
        star_p,
    );
    gfx.blend_normal();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_filter_respects_own_and_all() {
        let locals = [2, 5];
        assert!(is_target_client(ANIM_TARGET_OWN, 2, locals));
        assert!(is_target_client(ANIM_TARGET_OWN, 5, locals));
        assert!(!is_target_client(ANIM_TARGET_OWN, 7, locals));
        assert!(is_target_client(ANIM_TARGET_ALL, 7, locals));
    }

    #[test]
    fn respawn_beam_and_materialize_provide_expected_states() {
        let mut tracker = DeathSpawnFxTracker::default();
        let cfg_beam = ExtentedConfig {
            spawn_anim: SPAWN_ANIM_DIVINE_BEAM,
            spawn_anim_target: ANIM_TARGET_OWN,
            ..ExtentedConfig::default()
        };
        assert!(!tracker.spawn_respawn(&cfg_beam, Vec2::new(100.0, 100.0), false, 1.0));
        assert!(tracker.spawn_respawn(&cfg_beam, Vec2::new(100.0, 100.0), true, 1.0));
        assert_eq!(tracker.active_count(), 1);
        let vis = tracker.spawn_tee_visual(Vec2::new(105.0, 98.0));
        assert!(vis.white_aura_alpha > 0.4);
        assert!(vis.scale_mul >= 1.0);

        let cfg_mat = ExtentedConfig {
            spawn_anim: SPAWN_ANIM_WHITE_FLASH,
            spawn_anim_target: ANIM_TARGET_ALL,
            ..ExtentedConfig::default()
        };
        assert!(tracker.spawn_respawn(&cfg_mat, Vec2::new(300.0, 300.0), false, 1.0));
        let mat = tracker.materialize_state(Vec2::new(305.0, 300.0)).expect("materialize");
        assert!(mat.progress < 0.05);
    }

    #[test]
    fn dissolve_spawns_and_expires_after_duration() {
        let mut tracker = DeathSpawnFxTracker::default();
        let cfg = ExtentedConfig {
            death_anim: DEATH_ANIM_DISSOLVE,
            death_anim_target: ANIM_TARGET_ALL,
            death_anim_duration: 500,
            ..ExtentedConfig::default()
        };
        let collision = Collision::default();
        assert!(tracker.spawn_death(
            &cfg,
            &collision,
            Vec2::new(64.0, 64.0),
            3,
            [0, -1],
            1.0,
            ColorRgba::new(0.4, 0.7, 1.0, 1.0),
        ));
        assert_eq!(tracker.active_count(), 1);
        tracker.dissolves[0].time_s = 0.6;
        tracker.dissolves.retain(|d| d.time_s < d.duration_s);
        assert_eq!(tracker.active_count(), 0);
    }
}
