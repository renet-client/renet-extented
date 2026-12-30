//! Extended canvas overlays: Tele/Switch link arrows, physics ruler,
//! geometry brush/mirror preview, and interactive minimap.

use renet_extented::features::editor_ext::geometry::{
    BrushGeomTool, expand_mirrored_coords, rasterize_circle, rasterize_line, rasterize_rect,
    snap_line_endpoint,
};
use renet_extented::features::editor_ext::links::{
    EditorLinkKind, LinkScanBounds, collect_editor_links,
};
use renet_extented::features::editor_ext::physics::compute_physics_ruler_tiles;
use renet_extented::{EDITOR_LINKS_HOVER, EDITOR_LINKS_OFF};
use renet_game::vmath::Vec2 as GameVec2;
use renet_graphics::{ColorRgba, LineItem, LineItemBatch, QuadItem, Vec2};
use renet_map::mapitems::LAYERTYPE_TILES;
use renet_ui::{UiCtx, UiRect};

use crate::editor::Editor;
use crate::map_view::group_mapping;
use crate::mapitems::layer::TilesSpecial;

impl Editor {
    /// Render world-space extended overlays onto the active map viewport.
    pub(crate) fn render_ext_world_overlays(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        if self.show_picker {
            return;
        }
        self.render_ext_links_overlay(ui);
        self.render_ext_physics_ruler(ui, map_view);
        self.render_ext_brush_preview(ui);
    }

    /// Render screen-space extended map overlays (interactive minimap) inside `map_view`.
    pub(crate) fn render_ext_screen_overlays(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        if !self.gui_active || self.show_picker || !self.ext.cfg.minimap {
            self.ext.minimap_dragging = false;
            return;
        }
        self.render_ext_minimap(ui, map_view);
    }

    fn render_ext_links_overlay(&self, ui: &mut UiCtx<'_>) {
        let mode = self.ext.cfg.links_mode;
        if mode == EDITOR_LINKS_OFF {
            return;
        }
        let map = self.map();
        let Some(game_group) = map.game_group.as_ref() else {
            return;
        };
        let gg = game_group.borrow();
        map.group_map_screen(ui.gfx, &gg);
        let screen = ui.gfx.screen();

        let tele_ref = map.tele_layer();
        let switch_ref = map.switch_layer();
        let tele_b = tele_ref.as_ref().map(|l| l.borrow());
        let switch_b = switch_ref.as_ref().map(|l| l.borrow());

        let (tw, th, tele_slice) = tele_b
            .as_ref()
            .and_then(|l| {
                let t = l.tiles()?;
                if let TilesSpecial::Tele(sp) = &t.special {
                    Some((t.width, t.height, sp.tele_tiles.as_slice()))
                } else {
                    None
                }
            })
            .map_or((0, 0, None), |(w, h, s)| (w, h, Some(s)));

        let (sw, sh, switch_slice) = switch_b
            .as_ref()
            .and_then(|l| {
                let t = l.tiles()?;
                if let TilesSpecial::Switch(sp) = &t.special {
                    Some((t.width, t.height, sp.switch_tiles.as_slice()))
                } else {
                    None
                }
            })
            .map_or((0, 0, None), |(w, h, s)| (w, h, Some(s)));

        let (w, h) = if tw > 0 && th > 0 { (tw, th) } else { (sw, sh) };
        if w <= 0 || h <= 0 {
            return;
        }

        let mw = self.mouse_world_pos();
        let hovered_tile = if mode == EDITOR_LINKS_HOVER {
            Some(((mw.x / 32.0).floor() as i32, (mw.y / 32.0).floor() as i32))
        } else {
            None
        };
        let pad_tiles = 6;
        let bounds = LinkScanBounds {
            width: w,
            height: h,
            min_x: (screen.top_left.x / 32.0).floor() as i32 - pad_tiles,
            min_y: (screen.top_left.y / 32.0).floor() as i32 - pad_tiles,
            max_x: (screen.bottom_right.x / 32.0).ceil() as i32 + pad_tiles,
            max_y: (screen.bottom_right.y / 32.0).ceil() as i32 + pad_tiles,
            hovered_tile,
            hover_only: mode == EDITOR_LINKS_HOVER,
        };

        let links = collect_editor_links(tele_slice, switch_slice, &bounds);
        drop((tele_b, switch_b, gg));
        if links.is_empty() {
            return;
        }

        let mut tele_lines = Vec::new();
        let mut switch_lines = Vec::new();
        for link in links {
            let sx = link.from_tile.0 as f32 * 32.0 + 16.0;
            let sy = link.from_tile.1 as f32 * 32.0 + 16.0;
            let ex = link.to_tile.0 as f32 * 32.0 + 16.0;
            let ey = link.to_tile.1 as f32 * 32.0 + 16.0;
            let dx = ex - sx;
            let dy = ey - sy;
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let ux = dx / len;
            let uy = dy / len;
            let arrow = 10.0;
            let hx1 = ex - ux * arrow - uy * (arrow * 0.55);
            let hy1 = ey - uy * arrow + ux * (arrow * 0.55);
            let hx2 = ex - ux * arrow + uy * (arrow * 0.55);
            let hy2 = ey - uy * arrow - ux * (arrow * 0.55);

            let dst = match link.kind {
                EditorLinkKind::Tele | EditorLinkKind::TeleEvil => &mut tele_lines,
                EditorLinkKind::Switch | EditorLinkKind::SwitchTimed => &mut switch_lines,
            };
            dst.push(LineItem::new(sx, sy, ex, ey));
            dst.push(LineItem::new(ex, ey, hx1, hy1));
            dst.push(LineItem::new(ex, ey, hx2, hy2));
        }

        let gfx = &mut *ui.gfx;
        gfx.texture_clear();
        let mut batch = LineItemBatch::default();
        if !tele_lines.is_empty() {
            gfx.lines_batch_begin(&mut batch);
            gfx.set_color(ColorRgba::new(0.25, 0.72, 1.0, 0.82));
            gfx.lines_batch_draw(&mut batch, &tele_lines);
            gfx.lines_batch_end(&mut batch);
        }
        if !switch_lines.is_empty() {
            gfx.lines_batch_begin(&mut batch);
            gfx.set_color(ColorRgba::new(0.95, 0.75, 0.22, 0.82));
            gfx.lines_batch_draw(&mut batch, &switch_lines);
            gfx.lines_batch_end(&mut batch);
        }
    }

    fn render_ext_physics_ruler(&self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        if !self.ext.cfg.physics_ruler || !ui.mouse_inside(&map_view) {
            return;
        }
        let map = self.map();
        let Some(game_group) = map.game_group.as_ref() else {
            return;
        };
        let Some(game_layer) = map.game_layer() else {
            return;
        };

        let gg = game_group.borrow();
        map.group_map_screen(ui.gfx, &gg);
        let mw = self.mouse_world_pos();
        let gl = game_layer.borrow();
        let Some(t) = gl.tiles() else {
            return;
        };
        let ruler = compute_physics_ruler_tiles(
            t.width,
            t.height,
            &t.tiles,
            GameVec2::new(mw.x, mw.y),
        );
        drop(gl);
        drop(gg);

        let gfx = &mut *ui.gfx;
        gfx.texture_clear();

        UiRect::new(
            mw.x - ruler.tee_half,
            mw.y - ruler.tee_half,
            ruler.tee_half * 2.0,
            ruler.tee_half * 2.0,
        )
        .draw_outline(gfx, ColorRgba::new(0.35, 0.95, 0.55, 0.9));

        let mut hook_lines = Vec::with_capacity(36);
        let segs = 36;
        for i in 0..segs {
            let a0 = std::f32::consts::TAU * (i as f32 / segs as f32);
            let a1 = std::f32::consts::TAU * ((i + 1) as f32 / segs as f32);
            hook_lines.push(LineItem::new(
                mw.x + a0.cos() * ruler.hook_radius,
                mw.y + a0.sin() * ruler.hook_radius,
                mw.x + a1.cos() * ruler.hook_radius,
                mw.y + a1.sin() * ruler.hook_radius,
            ));
        }

        let mut batch = LineItemBatch::default();
        gfx.lines_batch_begin(&mut batch);
        gfx.set_color(ColorRgba::new(1.0, 0.85, 0.25, 0.48));
        gfx.lines_batch_draw(&mut batch, &hook_lines);
        gfx.lines_batch_end(&mut batch);

        let jump_lines = [
            LineItem::new(
                mw.x - 40.0,
                ruler.ground_jump_apex_y,
                mw.x + 40.0,
                ruler.ground_jump_apex_y,
            ),
            LineItem::new(
                mw.x - 52.0,
                ruler.double_jump_apex_y,
                mw.x + 52.0,
                ruler.double_jump_apex_y,
            ),
        ];
        gfx.lines_batch_begin(&mut batch);
        gfx.set_color(ColorRgba::new(0.4, 0.8, 1.0, 0.85));
        gfx.lines_batch_draw(&mut batch, &jump_lines);
        gfx.lines_batch_end(&mut batch);
    }

    fn render_ext_brush_preview(&self, ui: &mut UiCtx<'_>) {
        if !self.ext.cfg.brush_tools {
            return;
        }
        let Some(layer) = self.map().selected_layer_type(0, LAYERTYPE_TILES) else {
            return;
        };
        let map = self.map();
        let Some(group) = map.selected_group() else {
            return;
        };
        let gb = group.borrow();
        map.group_map_screen(ui.gfx, &gb);

        let (tw, th) = {
            let lb = layer.borrow();
            let Some(t) = lb.tiles() else {
                return;
            };
            (t.width, t.height)
        };

        let gfx = &mut *ui.gfx;
        gfx.texture_clear();

        if self.ext.mirror_x || self.ext.mirror_y {
            let mut batch = LineItemBatch::default();
            gfx.lines_batch_begin(&mut batch);
            gfx.set_color(ColorRgba::new(0.95, 0.45, 0.95, 0.65));
            if self.ext.mirror_x {
                let x = tw as f32 * 16.0;
                gfx.lines_batch_draw(&mut batch, &[LineItem::new(x, 0.0, x, th as f32 * 32.0)]);
            }
            if self.ext.mirror_y {
                let y = th as f32 * 16.0;
                gfx.lines_batch_draw(&mut batch, &[LineItem::new(0.0, y, tw as f32 * 32.0, y)]);
            }
            gfx.lines_batch_end(&mut batch);
        }

        if !self.ext.geom_dragging || self.ext.tool == BrushGeomTool::Normal {
            return;
        }
        let start = self.ext.geom_start_tile;
        let end = if self.ext.tool == BrushGeomTool::Line {
            snap_line_endpoint(start, self.ext.geom_end_tile, ui.input.shift_is_pressed())
        } else {
            self.ext.geom_end_tile
        };
        let base_coords = match self.ext.tool {
            BrushGeomTool::Line => rasterize_line(start, end),
            BrushGeomTool::RectOutline => rasterize_rect(start, end, false),
            BrushGeomTool::RectFill => rasterize_rect(start, end, true),
            BrushGeomTool::Circle => rasterize_circle(start, end, false),
            BrushGeomTool::BucketFill | BrushGeomTool::Normal => Vec::new(),
        };

        let quads: Vec<QuadItem> = expand_mirrored_coords(
            &base_coords,
            tw,
            th,
            self.ext.mirror_x,
            self.ext.mirror_y,
        )
        .into_iter()
        .map(|(tx, ty)| QuadItem::new(tx as f32 * 32.0, ty as f32 * 32.0, 32.0, 32.0))
        .collect();

        if !quads.is_empty() {
            gfx.quads_begin();
            gfx.set_color(ColorRgba::new(0.35, 0.85, 1.0, 0.35));
            gfx.quads_draw_tl(&quads);
            gfx.quads_end();
        }
    }

    fn render_ext_minimap(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        let Some(game_layer) = self.map().game_layer() else {
            return;
        };
        let (gw, gh, game_tiles) = {
            let gl = game_layer.borrow();
            let Some(t) = gl.tiles() else {
                return;
            };
            (t.width.max(1), t.height.max(1), t.tiles.clone())
        };

        let max_side = (self.ext.cfg.minimap_size.clamp(90, 260) as f32).min(map_view.w * 0.4);
        let alpha = (self.ext.cfg.minimap_alpha.clamp(25, 95) as f32) / 100.0;
        let aspect = gw as f32 / gh as f32;
        let (mw, mh) = if aspect >= 1.0 {
            (max_side, (max_side / aspect).max(40.0))
        } else {
            ((max_side * aspect).max(40.0), max_side)
        };
        let rect = UiRect::new(
            map_view.x + map_view.w - mw - 8.0,
            map_view.y + map_view.h - mh - 8.0,
            mw,
            mh,
        );

        ui.map_screen();
        rect.draw(
            ui.gfx,
            ColorRgba::new(0.06, 0.08, 0.11, alpha),
            renet_graphics::Corners::ALL,
            3.0,
        );

        let step_x = ((gw as f32 / (mw * 0.5)).ceil() as i32).max(1);
        let step_y = ((gh as f32 / (mh * 0.5)).ceil() as i32).max(1);
        let cell_w = mw * (step_x as f32 / gw as f32);
        let cell_h = mh * (step_y as f32 / gh as f32);

        let mut solid_quads = Vec::new();
        let mut danger_quads = Vec::new();
        for y in (0..gh).step_by(step_y as usize) {
            for x in (0..gw).step_by(step_x as usize) {
                let idx = game_tiles[(y * gw + x) as usize].index as i32;
                if idx == 0 {
                    continue;
                }
                let q = QuadItem::new(
                    rect.x + (x as f32 / gw as f32) * mw,
                    rect.y + (y as f32 / gh as f32) * mh,
                    cell_w.max(1.0),
                    cell_h.max(1.0),
                );
                if idx == 2 || idx == 9 {
                    danger_quads.push(q);
                } else {
                    solid_quads.push(q);
                }
            }
        }

        {
            let gfx = &mut *ui.gfx;
            gfx.texture_clear();
            if !solid_quads.is_empty() {
                gfx.quads_begin();
                gfx.set_color(ColorRgba::new(0.75, 0.80, 0.88, alpha * 0.85));
                gfx.quads_draw_tl(&solid_quads);
                gfx.quads_end();
            }
            if !danger_quads.is_empty() {
                gfx.quads_begin();
                gfx.set_color(ColorRgba::new(0.35, 0.65, 1.0, alpha * 0.9));
                gfx.quads_draw_tl(&danger_quads);
                gfx.quads_end();
            }
        }

        if let Some(gg) = self.map().game_group.as_ref() {
            let view_rect = group_mapping(
                ui.gfx,
                &gg.borrow(),
                &self.map().ed.map_view,
                self.map().preview_zoom,
            );
            let vx = (view_rect.top_left.x / (gw as f32 * 32.0)).clamp(0.0, 1.0);
            let vy = (view_rect.top_left.y / (gh as f32 * 32.0)).clamp(0.0, 1.0);
            let vw = (view_rect.width() / (gw as f32 * 32.0)).clamp(0.02, 1.0);
            let vh = (view_rect.height() / (gh as f32 * 32.0)).clamp(0.02, 1.0);
            UiRect::new(
                rect.x + vx * mw,
                rect.y + vy * mh,
                (vw * mw).min(mw - vx * mw).max(4.0),
                (vh * mh).min(mh - vy * mh).max(4.0),
            )
            .draw_outline(ui.gfx, ColorRgba::new(1.0, 0.95, 0.45, 0.95));
        }

        rect.draw_outline(ui.gfx, ColorRgba::new(0.55, 0.65, 0.78, 0.7));

        if ui.mouse_inside(&rect) {
            self.tooltip = (self.localize)("Click or drag on the minimap to jump camera.");
            if ui.mouse_button(0) {
                self.ext.minimap_dragging = true;
            }
        }
        if self.ext.minimap_dragging {
            if !ui.mouse_button(0) {
                self.ext.minimap_dragging = false;
            } else {
                let nx = ((ui.mouse_x() - rect.x) / mw).clamp(0.0, 1.0);
                let ny = ((ui.mouse_y() - rect.y) / mh).clamp(0.0, 1.0);
                self.set_world_offset(Vec2::new(nx * gw as f32 * 32.0, ny * gh as f32 * 32.0));
            }
        }
    }
}
