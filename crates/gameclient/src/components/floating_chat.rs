//! World-space renderer and GPU text cache for floating chat bubbles above players.

use std::collections::{HashMap, HashSet};

use renet_extented::{
    ChatInputAnimState, FLOATING_CHAT_ANIM_OFF, FLOATING_CHAT_ANIM_SLIDE_FADE,
    FloatingChatTracker, FloatingStatusKind, clamp_floating_box_rounding, unpack_hsla_color,
};
use renet_game::vmath::Vec2;
use renet_graphics::{ColorRgba, Corners, Graphics};
use renet_text::{
    DEFAULT_TEXT_COLOR, DEFAULT_TEXT_OUTLINE_COLOR, TEXT_RENDER_FLAG_NO_FIRST_CHARACTER_X_BEARING,
    TEXT_RENDER_FLAG_NO_LAST_CHARACTER_ADVANCE, TEXT_RENDER_FLAG_NO_PIXEL_ALIGNMENT,
    TextContainerIndex, TextCursor, TextRender,
};

use crate::component::Ctx;
use crate::components::chat::enhanced::{
    GlyphPosCache, render_colored_animated_chars, render_colored_erase_particles,
};

struct CachedTextEntry {
    text: String,
    font_size: i32,
    max_width: i32,
    container: TextContainerIndex,
    width: f32,
    height: f32,
}

impl Default for CachedTextEntry {
    fn default() -> Self {
        Self {
            text: String::new(),
            font_size: 0,
            max_width: 0,
            container: TextContainerIndex::default(),
            width: 0.0,
            height: 0.0,
        }
    }
}

/// Manages cached GPU text containers, typing animations, and renders floating chat bubbles.
#[derive(Default)]
pub(super) struct FloatingChatRenderer {
    bubbles: HashMap<u64, CachedTextEntry>,
    status_caches: HashMap<usize, CachedTextEntry>,
    typing_glyph_cache: GlyphPosCache,
    typing_input_anim: ChatInputAnimState,
}

impl FloatingChatRenderer {
    pub fn reset(&mut self, text: &mut TextRender, gfx: &mut Graphics) {
        for (_, mut entry) in self.bubbles.drain() {
            text.delete_text_container(gfx, &mut entry.container);
        }
        for (_, mut entry) in self.status_caches.drain() {
            text.delete_text_container(gfx, &mut entry.container);
        }
        self.typing_input_anim.reset();
    }

    pub fn cleanup_stale(
        &mut self,
        tracker: &FloatingChatTracker,
        enabled: bool,
        text: &mut TextRender,
        gfx: &mut Graphics,
    ) {
        if !enabled {
            self.reset(text, gfx);
            return;
        }
        let mut live_ids = HashSet::new();
        for cid in 0..renet_protocol::system::MAX_CLIENTS as usize {
            for msg in tracker.client_messages(cid) {
                live_ids.insert(msg.id);
            }
        }
        self.bubbles.retain(|id, entry| {
            if live_ids.contains(id) {
                true
            } else {
                text.delete_text_container(gfx, &mut entry.container);
                false
            }
        });
        self.status_caches.retain(|cid, entry| {
            let alive = tracker
                .client_status(*cid)
                .is_some_and(|st| st.alpha_factor > 0.01 && st.kind != FloatingStatusKind::None);
            if alive {
                true
            } else {
                text.delete_text_container(gfx, &mut entry.container);
                false
            }
        });
        let any_local = (0..renet_protocol::system::MAX_CLIENTS as usize).any(|cid| {
            tracker.client_status(cid).is_some_and(|st| {
                st.alpha_factor > 0.01 && st.kind == FloatingStatusKind::LocalTyping
            })
        });
        if !any_local {
            self.typing_input_anim.reset();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_for_client(
        &mut self,
        ctx: &mut Ctx<'_>,
        text: &mut TextRender,
        gfx: &mut Graphics,
        cid: usize,
        is_local: bool,
        allow_status: bool,
        center_x: f32,
        anchor_bottom_y: f32,
        base_alpha: f32,
    ) {
        let ext = ctx.gs.extented.clone();
        if ext.floating_chat == 0 || base_alpha <= 0.01 {
            return;
        }
        if is_local && ext.floating_chat_self == 0 {
            return;
        }

        let dt_s = ctx.client.render_frame_time().clamp(0.0, 0.25);
        let camera_center = ctx.comps.camera().center;
        let font_size = ext.floating_chat_font_size.clamp(12, 40);
        let max_width = ext.floating_chat_width.clamp(120, 500);
        let padding = ext.floating_chat_padding.clamp(2, 16) as f32;
        let gap = ext.floating_chat_gap.clamp(0, 16) as f32;
        let offset_y = ext.floating_chat_offset_y.clamp(0, 60) as f32;
        let anim_mode = ext.floating_chat_anim;

        let mut stack_bottom_y = anchor_bottom_y - offset_y;
        let bg_base = unpack_hsla_color(ext.floating_chat_bg_color, 1.0);
        let bg_alpha = ext.floating_chat_bg_alpha.clamp(0, 100) as f32 / 100.0;
        let text_alpha = ext.floating_chat_text_alpha.clamp(10, 100) as f32 / 100.0;
        let rounding = ext.floating_chat_rounding as f32;

        if allow_status
            && let Some(step_y) = self.render_status_slot(
                ctx,
                text,
                gfx,
                cid,
                center_x,
                stack_bottom_y,
                dt_s,
                camera_center,
                font_size,
                max_width,
                padding,
                rounding,
                bg_base,
                bg_alpha,
                text_alpha,
                ext.floating_chat_self_alpha.clamp(15, 95) as f32 / 100.0,
                anim_mode,
                base_alpha,
            )
        {
            stack_bottom_y = step_y - gap;
        }

        let msgs = ctx.gs.floating_chat.client_messages_mut(cid);
        if msgs.is_empty() {
            return;
        }

        let lerp_t = if anim_mode == FLOATING_CHAT_ANIM_OFF {
            1.0
        } else {
            1.0 - (-dt_s * 14.0).exp()
        };

        for msg in msgs.iter_mut().rev() {
            let display = msg.display_text();
            let entry = self.bubbles.entry(msg.id).or_default();
            ensure_text_container(
                entry,
                &display,
                font_size,
                max_width,
                text,
                gfx,
                camera_center,
            );
            if !entry.container.valid() {
                continue;
            }

            let (enter, box_alpha_fac, text_alpha_fac, scale) = msg.animation_factors(anim_mode);
            let target_w = entry.width + padding * 2.0;
            let target_h = entry.height + padding * 2.0;
            let (cur_w, cur_h) = msg.morphed_size(target_w, target_h, anim_mode);
            let target_y = stack_bottom_y - cur_h;
            if !msg.anim_y_init || anim_mode == FLOATING_CHAT_ANIM_OFF {
                msg.anim_y = target_y;
                msg.anim_y_init = true;
            } else {
                msg.anim_y += (target_y - msg.anim_y) * lerp_t;
            }

            let slide_y = if msg.morph_from.is_none() && anim_mode == FLOATING_CHAT_ANIM_SLIDE_FADE
            {
                (1.0 - enter) * 10.0
            } else {
                0.0
            };
            let draw_y = msg.anim_y + slide_y + cur_h * (1.0 - scale) * 0.5;
            let box_a = base_alpha * box_alpha_fac;
            let txt_a = base_alpha * text_alpha_fac;
            if box_a > 0.01 {
                let draw_w = cur_w * scale;
                let draw_h = cur_h * scale;
                let box_x = center_x - draw_w * 0.5;
                let clamped_rounding = clamp_floating_box_rounding(rounding, draw_w, draw_h);
                gfx.draw_rect(
                    box_x,
                    draw_y,
                    draw_w,
                    draw_h,
                    ColorRgba::new(bg_base.r, bg_base.g, bg_base.b, bg_alpha * box_a),
                    Corners::ALL,
                    clamped_rounding,
                );
                if txt_a > 0.01 {
                    let final_text_a = text_alpha * txt_a;
                    let tx = box_x + (draw_w - entry.width).max(padding * 2.0) * 0.5;
                    let ty = draw_y + (draw_h - entry.height).max(padding * 2.0) * 0.5;
                    text.render_text_container_at(
                        gfx,
                        &entry.container,
                        ColorRgba::new(msg.color.r, msg.color.g, msg.color.b, final_text_a),
                        ColorRgba::new(0.0, 0.0, 0.0, 0.5 * final_text_a),
                        tx,
                        ty,
                    );
                    gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
                }
            }
            stack_bottom_y = target_y - gap;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_status_slot(
        &mut self,
        ctx: &mut Ctx<'_>,
        text: &mut TextRender,
        gfx: &mut Graphics,
        cid: usize,
        center_x: f32,
        stack_bottom_y: f32,
        dt_s: f32,
        camera_center: Vec2,
        font_size: i32,
        max_width: i32,
        padding: f32,
        rounding: f32,
        bg_base: ColorRgba,
        bg_alpha: f32,
        text_alpha: f32,
        self_dim: f32,
        anim_mode: i32,
        base_alpha: f32,
    ) -> Option<f32> {
        let (kind, status_text, color, alpha_factor, dot_phase_s, prev_morph) = {
            let st = ctx.gs.floating_chat.client_status(cid)?;
            if st.kind == FloatingStatusKind::None
                || st.alpha_factor <= 0.01
                || (st.kind != FloatingStatusKind::RemoteTypingDots && st.text.is_empty())
            {
                return None;
            }
            (
                st.kind,
                st.text.clone(),
                st.color,
                st.alpha_factor,
                st.dot_phase_s,
                st.morph_size,
            )
        };

        if kind == FloatingStatusKind::LocalTyping {
            return self.render_local_typing_bubble(
                ctx,
                text,
                gfx,
                cid,
                &status_text,
                color,
                alpha_factor * self_dim,
                prev_morph,
                center_x,
                stack_bottom_y,
                dt_s,
                camera_center,
                font_size,
                max_width,
                padding,
                rounding,
                bg_base,
                bg_alpha,
                text_alpha,
                anim_mode,
                base_alpha,
            );
        }

        let fs = font_size as f32;
        let sz = (fs * 0.14).max(2.0);
        let step = fs * 0.24;
        let dots_span_w = 2.0 * step + sz;

        let dots_only = status_text.is_empty();
        let (box_w, box_h) = if dots_only {
            (dots_span_w + padding * 2.6, fs + padding * 2.0)
        } else {
            let entry = self.status_caches.entry(cid).or_default();
            ensure_text_container(
                entry,
                &status_text,
                font_size,
                max_width,
                text,
                gfx,
                camera_center,
            );
            if !entry.container.valid() {
                return None;
            }
            (entry.width + fs * 0.90 + padding * 2.0, entry.height + padding * 2.0)
        };
        let top_y = stack_bottom_y - box_h;
        if let Some(st) = ctx.gs.floating_chat.client_status_mut(cid) {
            st.last_box_size = Some((box_w, box_h));
        }

        let eff_alpha = (base_alpha * alpha_factor).clamp(0.0, 1.0);
        let box_x = center_x - box_w * 0.5;
        let clamped_rounding = clamp_floating_box_rounding(rounding, box_w, box_h);
        gfx.draw_rect(
            box_x,
            top_y,
            box_w,
            box_h,
            ColorRgba::new(bg_base.r, bg_base.g, bg_base.b, bg_alpha * eff_alpha),
            Corners::ALL,
            clamped_rounding,
        );
        let final_text_a = text_alpha * eff_alpha;
        let (dots_x, dots_y) = if dots_only {
            (
                box_x + (box_w - dots_span_w) * 0.5,
                top_y + box_h * 0.5 + sz * 0.5 + fs * 0.04,
            )
        } else {
            let entry = self.status_caches.get(&cid)?;
            text.render_text_container_at(
                gfx,
                &entry.container,
                ColorRgba::new(color.r, color.g, color.b, final_text_a),
                ColorRgba::new(0.0, 0.0, 0.0, 0.5 * final_text_a),
                box_x + padding,
                top_y + padding,
            );
            (
                box_x + padding + entry.width + fs * 0.16,
                top_y + padding + entry.height * 0.68,
            )
        };
        draw_typing_dots(
            gfx,
            dots_x,
            dots_y,
            fs,
            dot_phase_s,
            ColorRgba::new(color.r, color.g, color.b, final_text_a),
        );
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
        Some(top_y)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_local_typing_bubble(
        &mut self,
        ctx: &mut Ctx<'_>,
        text: &mut TextRender,
        gfx: &mut Graphics,
        cid: usize,
        status_text: &str,
        color: ColorRgba,
        dim_fade: f32,
        prev_morph: Option<(f32, f32)>,
        center_x: f32,
        stack_bottom_y: f32,
        dt_s: f32,
        camera_center: Vec2,
        font_size: i32,
        max_width: i32,
        padding: f32,
        rounding: f32,
        bg_base: ColorRgba,
        bg_alpha: f32,
        text_alpha: f32,
        anim_mode: i32,
        base_alpha: f32,
    ) -> Option<f32> {
        let animate = anim_mode != FLOATING_CHAT_ANIM_OFF;
        let entry = self.status_caches.entry(cid).or_default();
        ensure_text_container(
            entry,
            status_text,
            font_size,
            max_width,
            text,
            gfx,
            camera_center,
        );
        if entry.width <= 0.0 {
            return None;
        }

        let target_w = entry.width + padding * 2.0;
        let target_h = entry.height + padding * 2.0;
        let (box_w, box_h) = if !animate {
            (target_w, target_h)
        } else if let Some((mw, mh)) = prev_morph {
            let k = (1.0 - (-dt_s * 18.0).exp()).clamp(0.0, 1.0);
            (mw + (target_w - mw) * k, mh + (target_h - mh) * k)
        } else {
            (target_w, target_h)
        };
        let top_y = stack_bottom_y - box_h;
        if let Some(st) = ctx.gs.floating_chat.client_status_mut(cid) {
            st.morph_size = Some((box_w, box_h));
            st.last_box_size = Some((box_w, box_h));
        }

        let eff_alpha = (base_alpha * dim_fade).clamp(0.0, 1.0);
        let box_x = center_x - box_w * 0.5;
        let clamped_rounding = clamp_floating_box_rounding(rounding, box_w, box_h);
        gfx.draw_rect(
            box_x,
            top_y,
            box_w,
            box_h,
            ColorRgba::new(bg_base.r, bg_base.g, bg_base.b, bg_alpha * eff_alpha),
            Corners::ALL,
            clamped_rounding,
        );

        let dim_color = ColorRgba::new(color.r * 0.85, color.g * 0.85, color.b * 0.85, 1.0);
        let final_text_a = (text_alpha * eff_alpha).clamp(0.0, 1.0);
        if !animate {
            if entry.container.valid() {
                text.render_text_container_at(
                    gfx,
                    &entry.container,
                    ColorRgba::new(dim_color.r, dim_color.g, dim_color.b, final_text_a),
                    ColorRgba::new(0.0, 0.0, 0.0, 0.5 * final_text_a),
                    box_x + padding,
                    top_y + padding,
                );
            }
            gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
            return Some(top_y);
        }

        // measure glyph positions in unzoomed interface coords so animations scale like TextContainer
        let screen = gfx.screen();
        gfx.map_screen_to_interface(camera_center.x, camera_center.y, 1.0);
        text.set_render_flags(
            TEXT_RENDER_FLAG_NO_FIRST_CHARACTER_X_BEARING
                | TEXT_RENDER_FLAG_NO_LAST_CHARACTER_ADVANCE
                | TEXT_RENDER_FLAG_NO_PIXEL_ALIGNMENT,
        );
        let positions = self.typing_glyph_cache.positions_for(
            gfx,
            text,
            (0.0, 0.0),
            font_size as f32,
            max_width as f32,
            status_text,
        );
        let input_changed = self.typing_input_anim.dying_glyphs().is_empty();
        self.typing_input_anim
            .sync_text(status_text, positions, font_size as f32, true);
        let target_caret = *positions.last().unwrap_or(&(0.0, 0.0));
        self.typing_input_anim
            .tick(dt_s, target_caret, true, false, !input_changed);

        gfx.map_screen(screen);
        let draw_off = (box_x + padding, top_y + padding);
        render_colored_animated_chars(
            &self.typing_input_anim,
            gfx,
            text,
            status_text,
            positions,
            (0.0, 0.0),
            draw_off,
            font_size as f32,
            max_width as f32,
            dim_color,
            0.5,
            final_text_a,
        );
        render_colored_erase_particles(
            self.typing_input_anim.dying_glyphs(),
            gfx,
            draw_off,
            dim_color,
            final_text_a,
        );
        text.set_render_flags(0);
        text.set_text_color(DEFAULT_TEXT_COLOR);
        text.set_text_outline_color(DEFAULT_TEXT_OUTLINE_COLOR);
        gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);
        Some(top_y)
    }
}

fn draw_typing_dots(
    gfx: &mut Graphics,
    start_x: f32,
    base_y: f32,
    font_size: f32,
    dot_phase_s: f32,
    color: ColorRgba,
) {
    let sz = (font_size * 0.14).max(2.0);
    let step = font_size * 0.24;
    let bounce = font_size * 0.14;
    gfx.texture_clear();
    for i in 0..3 {
        let wave = (dot_phase_s * 5.2 - i as f32 * 0.85).sin();
        let lift = wave.max(0.0) * bounce;
        let alpha = (0.35 + 0.65 * (0.5 + 0.5 * wave)) * color.a;
        let x = start_x + i as f32 * step;
        let y = base_y - sz - lift;
        gfx.draw_rect(
            x,
            y,
            sz,
            sz,
            ColorRgba::new(color.r, color.g, color.b, alpha),
            Corners::ALL,
            sz * 0.5,
        );
    }
}

fn ensure_text_container(
    entry: &mut CachedTextEntry,
    value: &str,
    font_size: i32,
    max_width: i32,
    text: &mut TextRender,
    gfx: &mut Graphics,
    camera_center: Vec2,
) {
    if entry.container.valid()
        && entry.text == value
        && entry.font_size == font_size
        && entry.max_width == max_width
    {
        return;
    }
    text.delete_text_container(gfx, &mut entry.container);
    entry.text.clear();
    entry.text.push_str(value);
    entry.font_size = font_size;
    entry.max_width = max_width;

    let screen = gfx.screen();
    gfx.map_screen_to_interface(camera_center.x, camera_center.y, 1.0);
    text.set_render_flags(
        TEXT_RENDER_FLAG_NO_FIRST_CHARACTER_X_BEARING
            | TEXT_RENDER_FLAG_NO_LAST_CHARACTER_ADVANCE
            | TEXT_RENDER_FLAG_NO_PIXEL_ALIGNMENT,
    );
    let mut cursor = TextCursor::default();
    cursor.font_size = font_size as f32;
    cursor.line_width = max_width as f32;
    text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 1.0));
    text.create_or_append_text_container(gfx, &mut entry.container, &mut cursor, value, None);
    text.set_render_flags(0);
    gfx.map_screen(screen);

    if entry.container.valid() {
        let bb = text.bounding_box_text_container(&entry.container);
        entry.width = bb.w.max(1.0);
        entry.height = bb.h.max(font_size as f32);
    } else {
        entry.width = 0.0;
        entry.height = 0.0;
    }
}
