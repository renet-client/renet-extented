//! `CDamageInd` (game/client/components/damageind.cpp): the stars that fly
//! off a tee when it takes damage, plus reactive player direction indicators.

use renet_client::ClientState;
use renet_extented::{
    OutlineTileKind, PlayerIndicatorFrame, PlayerIndicatorSample, PlayerIndicatorTracker,
    draw_indicator_ring, draw_indicator_trail,
};
use renet_game::vmath::{Vec2, clamp_f32, mix, normalize};
use renet_graphics::{ColorRgba, Graphics, Vec2 as GVec2};
use renet_protocol::data::SPRITE_STAR1;
use renet_protocol::game::{EMOTE_NORMAL, SPEC_FREEVIEW};
use renet_protocol::system::MAX_CLIENTS;
use renet_render::render_tools::AnimState;

use crate::component::{Component, Ctx};

const MAX_ITEMS: usize = 1024;
const MAX_PENDING_HITS: usize = 32;

struct Item {
    pos: Vec2,
    dir: Vec2,
    remaining_life: f32,
    start_angle: f32,
    color: ColorRgba,
}

/// `CDamageInd`.
#[derive(Default)]
pub struct DamageInd {
    items: Vec<Item>,
    expand_size: f32,
    quad_container_index: i32,
    /// `OnRender`'s `static s_LastLocalTime`.
    last_local_time: Option<f32>,
    indicator_tracker: PlayerIndicatorTracker,
    pending_hits: Vec<Vec2>,
}

impl DamageInd {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Create(Pos, Dir, Alpha)`.
    pub fn create(&mut self, pos: Vec2, dir: Vec2, alpha: f32) {
        if self.pending_hits.len() < MAX_PENDING_HITS {
            self.pending_hits.push(pos);
        }
        if self.items.len() >= MAX_ITEMS {
            return;
        }
        self.items.push(Item {
            pos,
            dir: Vec2::new(-dir.x, -dir.y),
            remaining_life: 0.75,
            start_angle: -crate::rand::random_angle(),
            color: ColorRgba::new(1.0, 1.0, 1.0, alpha),
        });
    }
}

impl Component for DamageInd {
    crate::component_any!();

    fn on_render(&mut self, ctx: &mut Ctx<'_>) {
        let st = ctx.client.state();
        if st != ClientState::Online && st != ClientState::DemoPlayback {
            return;
        }
        let local_time = ctx.local_time();
        let last = *self.last_local_time.get_or_insert(local_time);
        let life_adjustment =
            (local_time - last) * crate::gameclient::get_animation_playback_speed(ctx);
        self.last_local_time = Some(local_time);

        let mut gfx = ctx.media.graphics.borrow_mut();
        gfx.texture_set(ctx.gs.game_skin.sprite_stars[0]);

        let mut screen_rect = gfx.screen();
        screen_rect.expand(self.expand_size, self.expand_size);

        for item in &mut self.items {
            item.remaining_life -= life_adjustment;
        }
        self.items.retain(|i| i.remaining_life > 0.0);

        for item in &self.items {
            let pos = mix(
                item.pos + item.dir * 75.0,
                item.pos,
                clamp_f32((item.remaining_life - 0.60) / 0.15, 0.0, 1.0),
            );
            if !screen_rect.inside(GVec2::new(pos.x, pos.y)) {
                continue;
            }
            let life_alpha = item.remaining_life / 0.1;
            let c = item.color;
            gfx.set_color(ColorRgba::new(c.r, c.g, c.b, c.a * life_alpha));
            gfx.quads_set_rotation(item.start_angle + item.remaining_life * 2.0);
            gfx.render_quad_container_as_sprite(
                self.quad_container_index,
                0,
                pos.x,
                pos.y,
                1.0,
                1.0,
            );
        }

        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
        drop(gfx);

        let dt = ctx.client.render_frame_time();
        let pending = std::mem::take(&mut self.pending_hits);
        render_player_indicators(ctx, &mut self.indicator_tracker, dt, &pending);
    }

    fn on_init(&mut self, ctx: &mut Ctx<'_>) {
        let mut gfx = ctx.media.graphics.borrow_mut();
        gfx.quads_set_rotation(0.0);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);

        self.quad_container_index = gfx.create_quad_container(false);
        let scale = Graphics::sprite_scale(SPRITE_STAR1);
        gfx.quads_set_subset(0.0, 0.0, 1.0, 1.0);
        gfx.quad_container_add_sprite_wh(self.quad_container_index, 48.0 * scale.x, 48.0 * scale.y);
        gfx.quad_container_upload(self.quad_container_index);

        self.expand_size = scale.x.max(scale.y) * 24.0;
    }

    fn on_reset(&mut self, _ctx: &mut Ctx<'_>) {
        self.items.clear();
        self.pending_hits.clear();
        self.indicator_tracker.reset();
    }
}

fn render_player_indicators(
    ctx: &mut Ctx<'_>,
    tracker: &mut PlayerIndicatorTracker,
    dt: f32,
    pending_hits: &[Vec2],
) {
    let ext = ctx.gs.extented.clone();
    if ext.player_indicator == 0 {
        tracker.reset();
        return;
    }
    let spec = ctx.gs.snap.spec_info;
    let local_id = if spec.active && spec.spectator_id != SPEC_FREEVIEW {
        spec.spectator_id
    } else {
        ctx.gs.snap.local_client_id
    };
    if local_id < 0 || !ctx.gs.snap.characters[local_id as usize].active {
        tracker.reset();
        return;
    }
    let local_pos = ctx.gs.clients[local_id as usize].render_pos;
    let local_team = ctx.gs.teams.team(local_id);

    let (cam_center, cam_zoom) = {
        let cam = ctx.comps.camera();
        (cam.center, cam.zoom)
    };
    let config = crate::components::map_layers::render_config(ctx);
    let rt_rc = ctx.media.render_tools.clone();
    let gfx_rc = ctx.media.graphics.clone();
    let world_screen = {
        let mut gfx = gfx_rc.borrow_mut();
        gfx.map_screen_to_interface(cam_center.x, cam_center.y, cam_zoom);
        gfx.screen()
    };

    if !pending_hits.is_empty() && ext.player_indicator_events != 0 {
        let mut active_positions = Vec::new();
        for cid in 0..MAX_CLIENTS as usize {
            if cid as i32 != local_id && ctx.gs.snap.characters[cid].active {
                active_positions.push((cid, ctx.gs.clients[cid].render_pos));
            }
        }
        for &hit in pending_hits {
            tracker.trigger_hit_near(hit, &active_positions);
        }
    }

    let radius = ext.player_indicator_radius.clamp(1, 16) as f32;
    for cid in 0..MAX_CLIENTS as i32 {
        if cid == local_id {
            continue;
        }
        let idx = cid as usize;
        let c = &ctx.gs.clients[idx];
        let ch = &ctx.gs.snap.characters[idx];
        let frozen = if cid == ctx.gs.local_ids[0] || cid == ctx.gs.local_ids[1] {
            c.predicted.freeze_end != 0
        } else {
            c.freeze_end != 0 || (ch.has_extended_data && ch.extended_data.freeze_end != 0)
        };

        let team_block =
            ext.player_indicator_team_only != 0 && (local_team == 0 || ctx.gs.teams.team(cid) != local_team);
        let screen_block = ext.player_indicator_hide_visible != 0
            && world_screen.inside(GVec2::new(c.render_pos.x, c.render_pos.y));
        let visible = ch.active
            && ctx.gs.snap.player_infos[idx].is_some()
            && !c.spec
            && !team_block
            && (ext.player_indicator_freeze_only == 0 || frozen)
            && !screen_block;

        let tile_x = (c.render_pos.x / 32.0).floor() as i32;
        let tile_y = (c.render_pos.y / 32.0).floor() as i32;
        let in_freeze = c.predicted.is_in_freeze
            || ctx.gs.outline_grid.get(tile_x, tile_y) == OutlineTileKind::Freeze;

        let Some(frame) = tracker.step_slot(
            &ext,
            local_pos,
            dt,
            PlayerIndicatorSample {
                client_id: idx,
                visible,
                target_pos: c.render_pos,
                frozen,
                inside_freeze_tile: in_freeze,
            },
        ) else {
            continue;
        };

        let base_r = radius * 2.0 * frame.scale;
        if ext.player_indicator_trail != 0 {
            draw_indicator_trail(&mut gfx_rc.borrow_mut(), local_pos, &frame, base_r);
        }
        if frame.saving_glow > 0.0 {
            let mut glow = frame.color;
            glow.a = frame.color.a * (0.18 + 0.16 * frame.saving_glow);
            draw_indicator_circle_additive(
                &mut gfx_rc.borrow_mut(),
                frame.pos,
                base_r * (1.45 + 0.35 * frame.saving_glow),
                glow,
            );
        }

        if ext.player_indicator_tees != 0 {
            let mut ri = c.render_info;
            ri.size = radius * 4.0 * frame.scale;
            let mut alpha = frame.color.a;
            if frozen {
                ri.color_body = ColorRgba::new(
                    ri.color_body.r * 0.4,
                    ri.color_body.g * 0.4,
                    ri.color_body.b * 0.4,
                    ri.color_body.a,
                );
                ri.color_feet = ColorRgba::new(
                    ri.color_feet.r * 0.4,
                    ri.color_feet.g * 0.4,
                    ri.color_feet.b * 0.4,
                    ri.color_feet.a,
                );
                alpha *= 0.8;
            }
            let dir = normalize(c.render_pos - local_pos);
            if let Some(rt) = rt_rc.borrow().as_ref() {
                let mut gfx = gfx_rc.borrow_mut();
                rt.render_tee(
                    &mut gfx,
                    &config,
                    &AnimState::idle(),
                    &ri,
                    EMOTE_NORMAL,
                    GVec2::new(dir.x, dir.y),
                    GVec2::new(frame.pos.x, frame.pos.y),
                    alpha,
                );
            }
        } else {
            draw_indicator_circle(&mut gfx_rc.borrow_mut(), frame.pos, base_r, frame.color);
        }

        draw_frame_event_ring(&mut gfx_rc.borrow_mut(), &frame, base_r);
    }
    gfx_rc.borrow_mut().set_color_rgba(1.0, 1.0, 1.0, 1.0);
}

fn draw_frame_event_ring(gfx: &mut Graphics, frame: &PlayerIndicatorFrame, base_r: f32) {
    if frame.pulse_progress <= 0.0 || frame.pulse_progress >= 1.0 {
        return;
    }
    let p = frame.pulse_progress;
    let outer = base_r * (1.05 + p * 2.4);
    let inner = (outer - base_r * (0.45 * (1.0 - p * 0.65))).max(0.5);
    let mut ring_col = frame.pulse_color;
    ring_col.a *= (1.0 - p) * (1.0 - p) * 0.85;
    draw_indicator_ring(gfx, frame.pos, inner, outer, ring_col);
}

fn draw_indicator_circle(gfx: &mut Graphics, pos: Vec2, radius: f32, col: ColorRgba) {
    gfx.texture_clear();
    gfx.quads_begin();
    gfx.set_color(col);
    gfx.draw_circle(pos.x, pos.y, radius, 16);
    gfx.quads_end();
}

fn draw_indicator_circle_additive(gfx: &mut Graphics, pos: Vec2, radius: f32, col: ColorRgba) {
    gfx.texture_clear();
    gfx.blend_additive();
    gfx.quads_begin();
    gfx.set_color(col);
    gfx.draw_circle(pos.x, pos.y, radius, 16);
    gfx.quads_end();
    gfx.blend_normal();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::NullBackend;
    use renet_graphics::GfxConfig;

    #[test]
    fn indicator_circle_batches_quads_without_panicking() {
        let mut gfx = Graphics::new(GfxConfig::default(), Box::new(NullBackend), None);
        assert_eq!(gfx.init(), 0);
        draw_indicator_circle(
            &mut gfx,
            Vec2::new(100.0, 200.0),
            8.0,
            ColorRgba::new(1.0, 0.5, 0.0, 0.5),
        );
        draw_indicator_ring(
            &mut gfx,
            Vec2::new(100.0, 200.0),
            10.0,
            14.0,
            ColorRgba::new(0.5, 1.0, 0.6, 0.8),
        );
    }
}
