//! Extended editor tool execution: linter, geometry brush, find/replace,
//! quad align/gradient, envelope presets, test-at-cursor, and rotating backups.

use renet_engine::storage::TYPE_SAVE;
use renet_extented::features::editor_ext::backups::{
    BACKUP_DIR_REL, build_backup_path, current_unix_secs, plan_backup_prune,
};
use renet_extented::features::editor_ext::geometry::{
    BrushGeomTool, expand_mirrored_coords, flood_fill_tiles, rasterize_circle, rasterize_line,
    rasterize_rect, replace_tile_indices, shift_switch_numbers, shift_tele_numbers,
    shift_tune_numbers, snap_line_endpoint,
};
use renet_extented::features::editor_ext::linter::{
    LintFinding, LintImageInfo, LintMapInput, LintSoundInfo, lint_editor_map,
};
use renet_extented::features::editor_ext::quad_env::{
    EnvelopePresetKind, QuadAlignMode, QuadBounds, compute_quad_align_deltas,
    compute_quad_gradient_colors, generate_envelope_preset,
};
use renet_game::vmath::Vec2 as GameVec2;
use renet_graphics::{ColorRgba, Vec2};
use renet_map::mapitems::{
    CURVETYPE_SMOOTH, Color, EnvPoint, EnvPointBezier, EnvPointRuntime, FixedTime, LAYERTYPE_QUADS,
    LAYERTYPE_TILES, Point,
};
use renet_map::math::{f2fx, fx2f};
use renet_ui::UiCtx;

use crate::editor::Editor;
use crate::history::{ActionBulk, BrushDrawAction, HistoryType};
use crate::mapitems::layer::{Layer, LayerRef, TilesSpecial};
use crate::quads::{ActionEditQuadColor, ActionEditQuadPoint};

impl Editor {
    /// Run the extended map linter against the active map.
    pub fn run_editor_linter(&mut self) {
        let map = self.map();
        let game_ref = map.game_layer();
        let front_ref = map.front_layer();
        let tele_ref = map.tele_layer();
        let switch_ref = map.switch_layer();
        let tune_ref = map.tune_layer();

        let game_b = game_ref.as_ref().map(|l| l.borrow());
        let front_b = front_ref.as_ref().map(|l| l.borrow());
        let tele_b = tele_ref.as_ref().map(|l| l.borrow());
        let switch_b = switch_ref.as_ref().map(|l| l.borrow());
        let tune_b = tune_ref.as_ref().map(|l| l.borrow());

        let game_tiles = game_b.as_ref().and_then(|l| l.tiles());
        let front_tiles = front_b.as_ref().and_then(|l| l.tiles());
        let tele_tiles = tele_b.as_ref().and_then(|l| {
            let t = l.tiles()?;
            if let TilesSpecial::Tele(sp) = &t.special {
                Some(sp.tele_tiles.as_slice())
            } else {
                None
            }
        });
        let switch_tiles = switch_b.as_ref().and_then(|l| {
            let t = l.tiles()?;
            if let TilesSpecial::Switch(sp) = &t.special {
                Some(sp.switch_tiles.as_slice())
            } else {
                None
            }
        });
        let tune_tiles = tune_b.as_ref().and_then(|l| {
            let t = l.tiles()?;
            if let TilesSpecial::Tune(sp) = &t.special {
                Some(sp.tune_tiles.as_slice())
            } else {
                None
            }
        });

        let (w, h) = game_tiles
            .map(|t| (t.width, t.height))
            .or_else(|| front_tiles.map(|t| (t.width, t.height)))
            .unwrap_or((0, 0));

        let mut used_images = vec![false; map.images.len()];
        let mut used_sounds = vec![false; map.sounds.len()];
        for g in &map.groups {
            for layer in &g.borrow().layers {
                let lb = layer.borrow();
                if let Some(t) = lb.tiles()
                    && t.image >= 0
                    && (t.image as usize) < used_images.len()
                {
                    used_images[t.image as usize] = true;
                }
                if let Some(q) = lb.quads()
                    && q.image >= 0
                    && (q.image as usize) < used_images.len()
                {
                    used_images[q.image as usize] = true;
                }
                if let Some(s) = lb.sounds()
                    && s.sound >= 0
                    && (s.sound as usize) < used_sounds.len()
                {
                    used_sounds[s.sound as usize] = true;
                }
            }
        }

        let images: Vec<LintImageInfo> = map
            .images
            .iter()
            .enumerate()
            .map(|(i, img)| {
                let b = img.borrow();
                LintImageInfo {
                    name: b.name.clone(),
                    width: b.width as i32,
                    height: b.height as i32,
                    external: b.external != 0,
                    has_data: b.data.is_some() || b.texture.is_valid(),
                    used: used_images[i],
                }
            })
            .collect();

        let sounds: Vec<LintSoundInfo> = map
            .sounds
            .iter()
            .enumerate()
            .map(|(i, snd)| {
                let b = snd.borrow();
                LintSoundInfo {
                    name: b.name.clone(),
                    has_data: b.data.is_some() || b.sound_id >= 0,
                    used: used_sounds[i],
                }
            })
            .collect();

        let findings = lint_editor_map(&LintMapInput {
            width: w,
            height: h,
            game_tiles: game_tiles.map(|t| t.tiles.as_slice()),
            front_tiles: front_tiles.map(|t| t.tiles.as_slice()),
            tele_tiles,
            switch_tiles,
            tune_tiles,
            images,
            sounds,
        });

        drop((game_b, front_b, tele_b, switch_b, tune_b));
        self.ext.linter_findings = findings;
        self.ext.linter_scroll = 0;
    }

    /// Move camera to a linter finding's tile coordinate if available.
    pub fn jump_to_finding(&mut self, finding: &LintFinding) {
        if let Some((tx, ty)) = finding.tile_pos {
            let pos = Vec2::new(tx as f32 * 32.0 + 16.0, ty as f32 * 32.0 + 16.0);
            self.set_world_offset(pos);
        }
    }

    /// Build a 1x1 temporary brush slice from `(bx, by)` in `brush_layer` to preserve special metadata.
    fn build_single_tile_brush_slice(
        brush_layer: &LayerRef,
        bx: i32,
        by: i32,
    ) -> Option<LayerRef> {
        let bl = brush_layer.borrow();
        let bt = bl.tiles()?;
        if bt.width <= 0 || bt.height <= 0 {
            return None;
        }
        let sx = bx.rem_euclid(bt.width);
        let sy = by.rem_euclid(bt.height);
        let src_idx = (sy * bt.width + sx) as usize;
        let src_tile = bt.tiles[src_idx];

        let mut slice = match &bt.special {
            TilesSpecial::Game => Layer::new_game(&bl.map, 1, 1),
            TilesSpecial::Front => Layer::new_front(&bl.map, 1, 1),
            TilesSpecial::Tele(sp) => {
                let mut l = Layer::new_tele(&bl.map, 1, 1);
                if let Some(t) = l.tiles_mut()
                    && let TilesSpecial::Tele(dsp) = &mut t.special
                {
                    dsp.tele_number = sp.tele_number;
                    dsp.tele_checkpoint_number = sp.tele_checkpoint_number;
                    dsp.tele_tiles[0] = sp.tele_tiles[src_idx];
                }
                l
            }
            TilesSpecial::Speedup(sp) => {
                let mut l = Layer::new_speedup(&bl.map, 1, 1);
                if let Some(t) = l.tiles_mut()
                    && let TilesSpecial::Speedup(dsp) = &mut t.special
                {
                    dsp.speedup_force = sp.speedup_force;
                    dsp.speedup_angle = sp.speedup_angle;
                    dsp.speedup_max_speed = sp.speedup_max_speed;
                    dsp.speedup_tiles[0] = sp.speedup_tiles[src_idx];
                }
                l
            }
            TilesSpecial::Switch(sp) => {
                let mut l = Layer::new_switch(&bl.map, 1, 1);
                if let Some(t) = l.tiles_mut()
                    && let TilesSpecial::Switch(dsp) = &mut t.special
                {
                    dsp.switch_number = sp.switch_number;
                    dsp.switch_delay = sp.switch_delay;
                    dsp.switch_tiles[0] = sp.switch_tiles[src_idx];
                }
                l
            }
            TilesSpecial::Tune(sp) => {
                let mut l = Layer::new_tune(&bl.map, 1, 1);
                if let Some(t) = l.tiles_mut()
                    && let TilesSpecial::Tune(dsp) = &mut t.special
                {
                    dsp.tuning_number = sp.tuning_number;
                    dsp.tune_tiles[0] = sp.tune_tiles[src_idx];
                }
                l
            }
            TilesSpecial::None => Layer::new_tiles(&bl.map, 1, 1),
        };
        if let Some(t) = slice.tiles_mut() {
            t.filename = bt.filename.clone();
            t.tiles[0] = src_tile;
        }
        Some(slice.into_ref())
    }

    /// Execute `BrushDraw` plus optional X/Y symmetry mirrors on tile layers.
    pub(crate) fn ext_brush_draw_with_mirror(
        &mut self,
        layer: &LayerRef,
        brush_layer: &LayerRef,
        world: Vec2,
    ) {
        self.brush_draw(layer, brush_layer, world);
        if (!self.ext.mirror_x && !self.ext.mirror_y)
            || !self.ext.cfg.brush_tools
            || layer.borrow().type_ != LAYERTYPE_TILES
            || brush_layer.borrow().type_ != LAYERTYPE_TILES
        {
            return;
        }

        let (tw, th, tx, ty, bw, bh) = {
            let l = layer.borrow();
            let b = brush_layer.borrow();
            let (Some(lt), Some(bt)) = (l.tiles(), b.tiles()) else {
                return;
            };
            (
                lt.width,
                lt.height,
                lt.convert_x(world.x),
                lt.convert_y(world.y),
                bt.width.max(1),
                bt.height.max(1),
            )
        };

        let coords =
            expand_mirrored_coords(&[(tx, ty)], tw, th, self.ext.mirror_x, self.ext.mirror_y);
        for (mx, my) in coords.into_iter().skip(1) {
            let ax = if self.ext.mirror_x && mx != tx {
                mx - (bw - 1)
            } else {
                mx
            };
            let ay = if self.ext.mirror_y && my != ty {
                my - (bh - 1)
            } else {
                my
            };
            self.brush_draw(
                layer,
                brush_layer,
                Vec2::new(ax as f32 * 32.0 + 1.0, ay as f32 * 32.0 + 1.0),
            );
        }
    }

    /// Apply active geometry brush (`Line`, `RectOutline`, `RectFill`, `Circle`, `BucketFill`).
    pub(crate) fn apply_geometry_brush(
        &mut self,
        edit_layers: &[(i32, LayerRef)],
        start: (i32, i32),
        end: (i32, i32),
        shift_snap: bool,
    ) {
        let tool = self.ext.tool;
        if tool == BrushGeomTool::Normal {
            return;
        }
        let brush_layers = self.brush.borrow().layers.clone();
        let brush_empty = brush_layers.is_empty();
        let mx = self.ext.mirror_x;
        let my = self.ext.mirror_y;
        let effective_end = if tool == BrushGeomTool::Line {
            snap_line_endpoint(start, end, shift_snap)
        } else {
            end
        };

        for (k, (_, layer)) in edit_layers.iter().enumerate() {
            if self.ext.is_layer_locked(layer) || layer.borrow().type_ != LAYERTYPE_TILES {
                continue;
            }

            let (tw, th, tiles_copy) = {
                let l = layer.borrow();
                let Some(t) = l.tiles() else {
                    continue;
                };
                (t.width, t.height, t.tiles.clone())
            };

            let base_coords: Vec<(i32, i32)> = match tool {
                BrushGeomTool::Line => rasterize_line(start, effective_end),
                BrushGeomTool::RectOutline => rasterize_rect(start, effective_end, false),
                BrushGeomTool::RectFill => rasterize_rect(start, effective_end, true),
                BrushGeomTool::Circle => rasterize_circle(start, effective_end, false),
                BrushGeomTool::BucketFill => {
                    let sx = effective_end.0;
                    let sy = effective_end.1;
                    if sx < 0 || sx >= tw || sy < 0 || sy >= th {
                        Vec::new()
                    } else {
                        let seed = tiles_copy[(sy * tw + sx) as usize].index;
                        flood_fill_tiles(tw, th, effective_end, |x, y| {
                            tiles_copy[(y * tw + x) as usize].index == seed
                        })
                    }
                }
                BrushGeomTool::Normal => Vec::new(),
            };

            let brush_opt = if brush_empty {
                None
            } else {
                let bl = &brush_layers[k % brush_layers.len()];
                (bl.borrow().type_ == LAYERTYPE_TILES).then(|| bl.clone())
            };

            let empty_slice = if brush_opt.is_none() {
                Some(Layer::new_tiles(&self.map().shared, 1, 1).into_ref())
            } else {
                None
            };

            let coords = expand_mirrored_coords(&base_coords, tw, th, mx, my);
            let mut applied = false;
            for (tx, ty) in coords {
                let world = Vec2::new(tx as f32 * 32.0 + 1.0, ty as f32 * 32.0 + 1.0);
                if let Some(ref bl) = brush_opt {
                    if let Some(slice) =
                        Self::build_single_tile_brush_slice(bl, tx - start.0, ty - start.1)
                    {
                        self.brush_draw(layer, &slice, world);
                        applied = true;
                    }
                } else if let Some(ref empty) = empty_slice {
                    self.brush_draw(layer, empty, world);
                    applied = true;
                }
            }
            if applied {
                self.map().on_modify();
            }
        }

        let action = BrushDrawAction::new(self.map(), self.map().selected_group);
        if !crate::history::EditorAction::is_empty(&action) {
            self.record_action(HistoryType::Editor, Box::new(action));
        }
    }

    /// Replace all occurrences of `find_idx` with `replace_idx` in selected tile layers.
    pub fn apply_tile_find_replace(&mut self, find_idx: u8, replace_idx: u8) -> usize {
        if find_idx == replace_idx {
            return 0;
        }
        let selected_layers = self.map().selected_layers.clone();
        let group = self.map().selected_group;
        let mut total = 0;

        for li in selected_layers {
            let Some(layer) = self
                .map()
                .groups
                .get(group as usize)
                .and_then(|g| g.borrow().layers.get(li as usize).cloned())
            else {
                continue;
            };
            if self.ext.is_layer_locked(&layer) || layer.borrow().type_ != LAYERTYPE_TILES {
                continue;
            }
            let (tw, positions) = {
                let l = layer.borrow();
                let Some(t) = l.tiles() else {
                    continue;
                };
                let mut cloned = t.tiles.clone();
                let changed = replace_tile_indices(&mut cloned, find_idx, replace_idx);
                if changed == 0 {
                    continue;
                }
                let mut pos = Vec::with_capacity(changed);
                for y in 0..t.height {
                    for x in 0..t.width {
                        let tile = t.tile(x, y);
                        if tile.index == find_idx {
                            pos.push((x, y, tile));
                        }
                    }
                }
                (t.width, pos)
            };
            let _ = tw;

            let mut slice = Layer::new_tiles(&self.map().shared, 1, 1);
            if let Some(t) = slice.tiles_mut() {
                t.tiles[0].index = replace_idx;
            }
            let slice_ref = slice.into_ref();
            for (x, y, tile) in positions {
                if let Some(t) = slice_ref.borrow_mut().tiles_mut() {
                    t.tiles[0].flags = tile.flags;
                }
                let world = Vec2::new(x as f32 * 32.0 + 1.0, y as f32 * 32.0 + 1.0);
                self.brush_draw(&layer, &slice_ref, world);
                total += 1;
            }
        }

        if total > 0 {
            let action = BrushDrawAction::new(self.map(), self.map().selected_group);
            if !crate::history::EditorAction::is_empty(&action) {
                self.record_action(HistoryType::Editor, Box::new(action));
            }
            self.map().on_modify();
        }
        total
    }

    /// Shift Tele, Switch, or Tune numbers on the selected physics layer by `delta`.
    pub fn apply_special_number_shift(&mut self, delta: i32) -> usize {
        if delta == 0 {
            return 0;
        }
        let Some(layer) = self.map().selected_layer_type(0, LAYERTYPE_TILES) else {
            return 0;
        };
        if self.ext.is_layer_locked(&layer) {
            return 0;
        }

        let changed = {
            let mut l = layer.borrow_mut();
            let Some(t) = l.tiles_mut() else {
                return 0;
            };
            match &mut t.special {
                TilesSpecial::Tele(sp) => shift_tele_numbers(&mut sp.tele_tiles, 1, 255, delta),
                TilesSpecial::Switch(sp) => {
                    shift_switch_numbers(&mut sp.switch_tiles, 1, 255, delta)
                }
                TilesSpecial::Tune(sp) => shift_tune_numbers(&mut sp.tune_tiles, 1, 255, delta),
                _ => 0,
            }
        };

        if changed > 0 {
            self.map().on_modify();
        }
        changed
    }

    /// Align or distribute selected quads on the active quad layer with undo history.
    pub fn apply_quad_align(&mut self, mode: QuadAlignMode) -> usize {
        let Some(layer) = self.map().selected_layer_type(0, LAYERTYPE_QUADS) else {
            return 0;
        };
        if self.ext.is_layer_locked(&layer) {
            return 0;
        }
        let group_index = self.map().selected_group;
        let layer_index = self.map().selected_layers.first().copied().unwrap_or(0);
        let selected: Vec<i32> = self.map().selected_quads.clone();
        if selected.len() < 2 {
            return 0;
        }

        let (bounds, prev_points): (Vec<QuadBounds>, Vec<Vec<Point>>) = {
            let l = layer.borrow();
            let qv = &l.quads().unwrap().quads;
            let mut b = Vec::new();
            let mut pp = Vec::new();
            for &qi in &selected {
                let Some(quad) = qv.get(qi as usize) else {
                    continue;
                };
                let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
                let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
                for p in &quad.points[..4] {
                    let x = fx2f(p.x);
                    let y = fx2f(p.y);
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
                b.push(QuadBounds {
                    min_x,
                    max_x,
                    min_y,
                    max_y,
                });
                pp.push(quad.points.to_vec());
            }
            (b, pp)
        };

        let deltas = compute_quad_align_deltas(&bounds, mode);
        let mut actions: Vec<crate::history::ActionBox> = Vec::new();
        {
            let mut l = layer.borrow_mut();
            let qv = &mut l.quads_mut().unwrap().quads;
            for (idx, (&qi, &(dx, dy))) in selected.iter().zip(deltas.iter()).enumerate() {
                if (dx.abs() < 0.001 && dy.abs() < 0.001) || (qi as usize) >= qv.len() {
                    continue;
                }
                let q = &mut qv[qi as usize];
                let dx_fx = f2fx(dx);
                let dy_fx = f2fx(dy);
                for p in &mut q.points {
                    p.x = p.x.wrapping_add(dx_fx);
                    p.y = p.y.wrapping_add(dy_fx);
                }
                let curr = q.points.to_vec();
                actions.push(Box::new(ActionEditQuadPoint::new(
                    self.map(),
                    group_index,
                    layer_index,
                    qi,
                    prev_points[idx].clone(),
                    curr,
                )));
            }
        }

        let n = actions.len();
        if n > 0 {
            self.record_action(
                HistoryType::Editor,
                Box::new(ActionBulk::new(actions, Some("Align quads"), false)),
            );
            self.map().on_modify();
        }
        n
    }

    /// Paint a linear or radial 2-stop gradient across selected quads' 4 vertex colors.
    pub fn apply_quad_gradient(&mut self) -> usize {
        let Some(layer) = self.map().selected_layer_type(0, LAYERTYPE_QUADS) else {
            return 0;
        };
        if self.ext.is_layer_locked(&layer) {
            return 0;
        }
        let group_index = self.map().selected_group;
        let layer_index = self.map().selected_layers.first().copied().unwrap_or(0);
        let selected = self.map().selected_quads.clone();
        if selected.is_empty() {
            return 0;
        }

        let ca = self.ext.grad_color_a;
        let cb = self.ext.grad_color_b;
        let radial = self.ext.grad_radial;

        let mut actions: Vec<crate::history::ActionBox> = Vec::new();
        {
            let mut l = layer.borrow_mut();
            let qv = &mut l.quads_mut().unwrap().quads;
            for &qi in &selected {
                let Some(quad) = qv.get_mut(qi as usize) else {
                    continue;
                };
                let prev = quad.colors.to_vec();
                let corners: [GameVec2; 4] = std::array::from_fn(|i| {
                    GameVec2::new(fx2f(quad.points[i].x), fx2f(quad.points[i].y))
                });
                let new_cols: [ColorRgba; 4] =
                    compute_quad_gradient_colors(corners, ca, cb, 0.0, radial);
                for (i, c) in new_cols.iter().enumerate() {
                    quad.colors[i] = Color::new(
                        (c.r.clamp(0.0, 1.0) * 255.0).round() as i32,
                        (c.g.clamp(0.0, 1.0) * 255.0).round() as i32,
                        (c.b.clamp(0.0, 1.0) * 255.0).round() as i32,
                        (c.a.clamp(0.0, 1.0) * 255.0).round() as i32,
                    );
                }
                let curr = quad.colors.to_vec();
                actions.push(Box::new(ActionEditQuadColor::new(
                    self.map(),
                    group_index,
                    layer_index,
                    qi,
                    prev,
                    curr,
                )));
            }
        }

        let n = actions.len();
        if n > 0 {
            self.record_action(
                HistoryType::Editor,
                Box::new(ActionBulk::new(actions, Some("Quad gradient"), false)),
            );
            self.map().on_modify();
        }
        n
    }

    /// Generate an envelope preset curve in the active envelope.
    pub fn apply_envelope_preset(&mut self, kind: EnvelopePresetKind) -> bool {
        let idx = self.map().selected_envelope;
        let Some(env) = self.map().envelopes.get(idx as usize).cloned() else {
            return false;
        };
        let ch = self.env_state().active_channels;
        let channels = env.borrow().get_channels();
        let points_data = generate_envelope_preset(kind, 2000, 12);
        let new_points: Vec<EnvPointRuntime> = points_data
            .iter()
            .map(|pt| {
                let mut values = [0i32; 4];
                if channels == 4 {
                    let v = f2fx(pt.value.clamp(0.0, 1.0));
                    for c in 0..4 {
                        values[c] = if (ch & (1 << c)) != 0 || ch == 0 {
                            v
                        } else {
                            f2fx(1.0)
                        };
                    }
                } else if channels == 1 {
                    values[0] = f2fx(pt.value.clamp(0.0, 1.0));
                } else {
                    for c in 0..channels.min(3) as usize {
                        if (ch & (1 << c)) != 0 {
                            values[c] = f2fx(pt.value * 64.0);
                        }
                    }
                }
                EnvPointRuntime {
                    point: EnvPoint {
                        time: FixedTime(pt.time_ms),
                        curvetype: CURVETYPE_SMOOTH,
                        values,
                    },
                    bezier: EnvPointBezier::default(),
                }
            })
            .collect();

        {
            let mut eb = env.borrow_mut();
            eb.points = new_points;
            eb.resort();
        }
        self.map().on_modify();
        true
    }

    /// Launch or reload local test server with `sv_test_cmds 1` and queue `move` to tile `(tx, ty)`.
    pub fn test_from_cursor(&mut self, ui: &mut UiCtx<'_>, tx: i32, ty: i32) {
        self.ext.pending_test_tile = Some((tx, ty));
        if !self.ext.cfg.test_from_cursor {
            return;
        }
        self.test_map_locally(ui);
        if self.client().rcon_authed()
            && renet_net::addr::net_addr_is_local(&self.client().server_address())
        {
            self.client().rcon("sv_test_cmds 1");
            self.client().rcon(&format!("move {tx} {ty}"));
        }
    }

    /// Save a rotating timestamped backup copy in `maps/backups/` and prune older ones.
    pub fn perform_rotating_backup(&mut self, map_filename: &str) {
        if !self.ext.cfg.backups || map_filename.is_empty() {
            return;
        }
        let max_keep = self.ext.cfg.backup_count.clamp(1, 20) as usize;
        let unix_secs = current_unix_secs();
        let backup_path = build_backup_path(map_filename, unix_secs);
        let _ = self.env.storage.create_folder(BACKUP_DIR_REL, TYPE_SAVE);

        let mut errors = Vec::new();
        let job = self
            .map_mut()
            .save(&backup_path, &mut |e: &str| errors.push(e.to_string()));
        if let Some(job) = job {
            self.start_writer_finish_job(job);
        }
        for e in errors {
            log::warn!(target: "editor/backup", "{e}");
        }

        let storage = self.env.storage.clone();
        let mut names = Vec::new();
        storage.list_directory(TYPE_SAVE, BACKUP_DIR_REL, &mut |name, is_dir, _| {
            if !is_dir {
                names.push(name.to_string());
            }
            true
        });
        for stale in plan_backup_prune(&names, map_filename, max_keep) {
            storage.remove_file(&format!("{BACKUP_DIR_REL}/{stale}"), TYPE_SAVE);
        }
    }
}
