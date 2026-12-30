//! Extended editor UI panels: toolbar controls, Map Linter, Find/Replace + Shift,
//! Quad Align & Gradient, Envelope Presets, and Command Palette (Ctrl+P).

use std::cell::RefCell;
use std::collections::HashMap;

use renet_console::keys::*;
use renet_extented::features::editor_ext::geometry::BrushGeomTool;
use renet_extented::features::editor_ext::linter::LintSeverity;
use renet_extented::features::editor_ext::palette::{PaletteAction, PaletteEntry, filter_palette};
use renet_extented::features::editor_ext::quad_env::{EnvelopePresetKind, QuadAlignMode};
use renet_graphics::{ColorRgba, Corners};
use renet_map::mapitems::{LAYERTYPE_QUADS, LAYERTYPE_TILES};
use renet_text::TEXTALIGN_ML;
use renet_ui::{BUTTONFLAG_LEFT, InputPriority, LineInput, UiCtx, UiId, UiRect, font_icon};

use crate::editor::{DIALOG_NONE, Editor, MODE_LAYERS};
use crate::quick_actions::QuickAction;

thread_local! {
    static EXT_PANEL_IDS: RefCell<HashMap<String, UiId>> = RefCell::new(HashMap::new());
}

fn panel_id(tag: &str) -> UiId {
    EXT_PANEL_IDS.with(|map| {
        let mut m = map.borrow_mut();
        *m.entry(tag.to_owned()).or_insert_with(UiId::new_unique)
    })
}

impl Editor {
    /// Draw extended tool buttons onto the right side of the top layer toolbar strip.
    pub(crate) fn render_ext_toolbar_buttons(&mut self, ui: &mut UiCtx<'_>, mut area: UiRect) {
        if self.mode != MODE_LAYERS || !self.gui_active {
            return;
        }
        let mut slot;

        if self.ext.cfg.brush_tools && self.map().selected_layer_type(0, LAYERTYPE_TILES).is_some()
        {
            let tools = [
                (BrushGeomTool::Normal, "P", "Standard point brush."),
                (
                    BrushGeomTool::Line,
                    "L",
                    "Line brush (hold Shift for 45/90 deg snap).",
                ),
                (BrushGeomTool::RectOutline, "R", "Rectangle outline brush."),
                (BrushGeomTool::RectFill, "F", "Filled rectangle brush."),
                (BrushGeomTool::Circle, "O", "Circle outline brush."),
                (BrushGeomTool::BucketFill, "B", "Bucket flood-fill brush."),
            ];
            for (idx, (tool, label, tip)) in tools.into_iter().enumerate() {
                (slot, area) = area.v_split_left(18.0);
                let corners = if idx == 0 {
                    Corners::L
                } else if idx + 1 == tools.len() {
                    Corners::R
                } else {
                    Corners::NONE
                };
                let tip_str = (self.localize)(tip);
                if self.do_button_ex_default(
                    ui,
                    panel_id(&format!("ext_geom_{idx}")),
                    label,
                    i32::from(self.ext.tool == tool),
                    &slot,
                    BUTTONFLAG_LEFT,
                    Some(tip_str.as_str()),
                    corners,
                ) != 0
                {
                    self.ext.tool = tool;
                }
            }
            (_, area) = area.v_split_left(4.0);

            (slot, area) = area.v_split_left(22.0);
            let tip_mx = (self.localize)("Mirror drawing horizontally across layer center.");
            if self.do_button_ex_default(
                ui,
                panel_id("ext_mx"),
                "MX",
                i32::from(self.ext.mirror_x),
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip_mx.as_str()),
                Corners::L,
            ) != 0
            {
                self.ext.mirror_x = !self.ext.mirror_x;
            }
            (slot, area) = area.v_split_left(22.0);
            let tip_my = (self.localize)("Mirror drawing vertically across layer center.");
            if self.do_button_ex_default(
                ui,
                panel_id("ext_my"),
                "MY",
                i32::from(self.ext.mirror_y),
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip_my.as_str()),
                Corners::R,
            ) != 0
            {
                self.ext.mirror_y = !self.ext.mirror_y;
            }
            (_, area) = area.v_split_left(4.0);

            (slot, area) = area.v_split_left(20.0);
            let tip_rep =
                (self.localize)("Find & Replace tiles or shift Tele/Switch/Tune numbers.");
            if self.do_button_font_icon(
                ui,
                panel_id("ext_replace_btn"),
                font_icon::MAGNIFYING_GLASS,
                i32::from(self.ext.replace_open),
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip_rep.as_str()),
                Corners::ALL,
                9.0,
            ) != 0
            {
                self.ext.replace_open = !self.ext.replace_open;
            }
            (_, area) = area.v_split_left(4.0);
        }

        if self.ext.cfg.quad_tools && self.map().selected_layer_type(0, LAYERTYPE_QUADS).is_some()
        {
            (slot, area) = area.v_split_left(42.0);
            let lbl = (self.localize)("Quads+");
            let tip = (self.localize)("Align, distribute, or gradient-color selected quads.");
            if self.do_button_editor(
                ui,
                panel_id("ext_quads_btn"),
                lbl.as_str(),
                i32::from(self.ext.quad_tools_open),
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip.as_str()),
            ) != 0
            {
                self.ext.quad_tools_open = !self.ext.quad_tools_open;
            }
            (_, area) = area.v_split_left(4.0);
        }

        if self.ext.cfg.linter {
            (slot, area) = area.v_split_left(38.0);
            let lbl = (self.localize)("Lint");
            let tip = (self.localize)("Inspect map entities, links, and resources for issues.");
            if self.do_button_editor(
                ui,
                panel_id("ext_lint_btn"),
                lbl.as_str(),
                i32::from(self.ext.linter_open),
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip.as_str()),
            ) != 0
            {
                self.ext.linter_open = !self.ext.linter_open;
                if self.ext.linter_open {
                    self.run_editor_linter();
                }
            }
            (_, area) = area.v_split_left(4.0);
        }

        if self.ext.cfg.test_from_cursor {
            (slot, area) = area.v_split_left(22.0);
            let tip = (self.localize)("Test map starting at current camera/cursor position.");
            if self.do_button_font_icon(
                ui,
                panel_id("ext_test_cursor"),
                font_icon::PLAY,
                0,
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip.as_str()),
                Corners::ALL,
                9.0,
            ) != 0
            {
                let wp = self.map().ed.map_view.world_offset;
                self.test_from_cursor(
                    ui,
                    (wp.x / 32.0).round() as i32,
                    (wp.y / 32.0).round() as i32,
                );
            }
            (_, area) = area.v_split_left(4.0);
        }

        if self.ext.cfg.command_palette {
            (slot, _) = area.v_split_left(22.0);
            let tip = (self.localize)("[Ctrl+P] Open Editor Command Palette.");
            if self.do_button_font_icon(
                ui,
                panel_id("ext_palette_btn"),
                font_icon::TERMINAL,
                i32::from(self.ext.palette_open),
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip.as_str()),
                Corners::ALL,
                9.0,
            ) != 0
            {
                self.open_command_palette();
            }
        }
    }

    pub(crate) fn open_command_palette(&mut self) {
        self.ext.palette_open = true;
        self.ext.palette_query.clear();
        self.ext.palette_selected = 0;
        self.ext.palette_just_opened = true;
    }

    /// Render extended floating panels and handle `Ctrl+P` / context hotkeys.
    pub(crate) fn render_ext_panels(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        if self.dialog == DIALOG_NONE {
            let mod_pressed = ui.input.modifier_is_pressed();
            let shift_pressed = ui.input.shift_is_pressed();
            if self.ext.cfg.command_palette
                && mod_pressed
                && !shift_pressed
                && ui.input.key_press(KEY_P)
            {
                if self.ext.palette_open {
                    self.ext.palette_open = false;
                } else {
                    self.open_command_palette();
                }
            }
            if self.ext.cfg.test_from_cursor
                && mod_pressed
                && !shift_pressed
                && ui.input.key_press(KEY_F5)
                && LineInput::active_input().is_none()
            {
                let mw = self.mouse_world_pos();
                self.test_from_cursor(
                    ui,
                    (mw.x / 32.0).floor() as i32,
                    (mw.y / 32.0).floor() as i32,
                );
            }
        }

        ui.map_screen();
        if self.ext.linter_open && self.ext.cfg.linter {
            self.render_linter_panel(ui, map_view);
        }
        if self.ext.replace_open && self.ext.cfg.brush_tools {
            self.render_replace_panel(ui, map_view);
        }
        if self.ext.quad_tools_open && self.ext.cfg.quad_tools {
            self.render_quad_tools_panel(ui, map_view);
        }
        if self.ext.palette_open && self.ext.cfg.command_palette {
            self.render_command_palette(ui, map_view);
        }
    }

    fn render_linter_panel(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        let w = 290.0_f32.min(map_view.w - 16.0);
        let h = 230.0_f32.min(map_view.h - 16.0);
        let panel = UiRect::new(map_view.x + 8.0, map_view.y + 8.0, w, h);
        panel.draw(
            ui.gfx,
            ColorRgba::new(0.08, 0.10, 0.13, 0.94),
            Corners::ALL,
            4.0,
        );
        panel.draw_outline(ui.gfx, ColorRgba::new(0.42, 0.52, 0.65, 0.85));

        let mut body = panel.margin(6.0);
        let (header, rest) = body.h_split_top(16.0);
        body = rest;
        let (title_r, btns) = header.v_split_right(72.0);
        let (refresh_r, btns) = btns.v_split_left(48.0);
        let (_, close_r) = btns.v_split_left(4.0);
        let title_str = (self.localize)("Map Linter");
        ui.label(&title_r, title_str.as_str(), 10.5, TEXTALIGN_ML);
        let scan_str = (self.localize)("Scan");
        if self.do_button_editor(
            ui,
            panel_id("lint_refresh"),
            scan_str.as_str(),
            0,
            &refresh_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            self.run_editor_linter();
        }
        if self.do_button_editor(
            ui,
            panel_id("lint_close"),
            "×",
            0,
            &close_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            self.ext.linter_open = false;
            return;
        }

        (_, body) = body.h_split_top(4.0);
        let (filter_bar, mut list_area) = body.h_split_top(14.0);
        let (f_all, rest_f) = filter_bar.v_split_left(46.0);
        let (f_err, f_warn) = rest_f.v_split_mid(2.0);
        let all_lbl = (self.localize)("All");
        if self.do_button_ex_default(
            ui,
            panel_id("lint_f_all"),
            all_lbl.as_str(),
            i32::from(self.ext.linter_filter == 0),
            &f_all,
            BUTTONFLAG_LEFT,
            None,
            Corners::L,
        ) != 0
        {
            self.ext.linter_filter = 0;
            self.ext.linter_scroll = 0;
        }
        let err_lbl = (self.localize)("Errors");
        if self.do_button_ex_default(
            ui,
            panel_id("lint_f_err"),
            err_lbl.as_str(),
            i32::from(self.ext.linter_filter == 1),
            &f_err,
            BUTTONFLAG_LEFT,
            None,
            Corners::NONE,
        ) != 0
        {
            self.ext.linter_filter = 1;
            self.ext.linter_scroll = 0;
        }
        let warn_lbl = (self.localize)("Warn");
        if self.do_button_ex_default(
            ui,
            panel_id("lint_f_warn"),
            warn_lbl.as_str(),
            i32::from(self.ext.linter_filter == 2),
            &f_warn,
            BUTTONFLAG_LEFT,
            None,
            Corners::R,
        ) != 0
        {
            self.ext.linter_filter = 2;
            self.ext.linter_scroll = 0;
        }

        (_, list_area) = list_area.h_split_top(4.0);
        let filtered: Vec<_> = self
            .ext
            .linter_findings
            .iter()
            .filter(|f| match self.ext.linter_filter {
                1 => f.severity == LintSeverity::Error,
                2 => f.severity == LintSeverity::Warning,
                _ => true,
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            let empty_lbl = (self.localize)("No issues detected.");
            ui.label(&list_area, empty_lbl.as_str(), 10.0, TEXTALIGN_ML);
            return;
        }

        let row_h = 16.0;
        let max_rows = (list_area.h / (row_h + 2.0)).floor().max(1.0) as usize;
        let max_scroll = filtered.len().saturating_sub(max_rows);
        if ui.mouse_inside(&list_area) {
            if ui.input.key_press(KEY_MOUSE_WHEEL_DOWN) {
                self.ext.linter_scroll = (self.ext.linter_scroll + 1).min(max_scroll);
            }
            if ui.input.key_press(KEY_MOUSE_WHEEL_UP) {
                self.ext.linter_scroll = self.ext.linter_scroll.saturating_sub(1);
            }
        }
        self.ext.linter_scroll = self.ext.linter_scroll.min(max_scroll);

        for (i, finding) in filtered
            .iter()
            .skip(self.ext.linter_scroll)
            .take(max_rows)
            .enumerate()
        {
            let row;
            (row, list_area) = list_area.h_split_top(row_h);
            (_, list_area) = list_area.h_split_top(2.0);
            let prefix = match finding.severity {
                LintSeverity::Error => "[!]",
                LintSeverity::Warning => "[?]",
                LintSeverity::Info => "[i]",
            };
            let summary = if finding.detail.is_empty() {
                finding.title.clone()
            } else {
                format!("{}: {}", finding.title, finding.detail)
            };
            let label = match finding.tile_pos {
                Some((tx, ty)) => format!("{prefix} ({tx},{ty}) {summary}"),
                None => format!("{prefix} {summary}"),
            };
            let tip_jump = finding.tile_pos.map(|_| (self.localize)("Click to jump camera to tile."));
            if self.do_button_menu_item(
                ui,
                panel_id(&format!("lint_row_{i}")),
                &label,
                0,
                &row,
                BUTTONFLAG_LEFT,
                tip_jump.as_deref(),
            ) != 0
            {
                self.jump_to_finding(finding);
            }
        }
    }

    fn render_replace_panel(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        let w = 225.0_f32.min(map_view.w - 16.0);
        let h = 112.0;
        let panel = UiRect::new(map_view.x + map_view.w - w - 8.0, map_view.y + 8.0, w, h);
        panel.draw(
            ui.gfx,
            ColorRgba::new(0.08, 0.10, 0.13, 0.94),
            Corners::ALL,
            4.0,
        );
        panel.draw_outline(ui.gfx, ColorRgba::new(0.42, 0.52, 0.65, 0.85));

        let mut body = panel.margin(6.0);
        let (header, rest) = body.h_split_top(14.0);
        body = rest;
        let (title_r, close_r) = header.v_split_right(16.0);
        let title_str = (self.localize)("Find / Replace & Shift");
        ui.label(&title_r, title_str.as_str(), 10.0, TEXTALIGN_ML);
        if self.do_button_editor(
            ui,
            panel_id("rep_close"),
            "×",
            0,
            &close_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            self.ext.replace_open = false;
            return;
        }

        (_, body) = body.h_split_top(4.0);
        let (row1, rest1) = body.h_split_top(16.0);
        body = rest1;
        let (lbl_from, row1_r) = row1.v_split_left(42.0);
        let (inp_from, row1_r) = row1_r.v_split_left(42.0);
        let (lbl_to, row1_r) = row1_r.v_split_left(24.0);
        let (inp_to, apply_r) = row1_r.v_split_left(42.0);
        let tile_lbl = (self.localize)("Tile");
        ui.label(&lbl_from, tile_lbl.as_str(), 9.5, TEXTALIGN_ML);
        let find_in = self.ext.replace_find_input.clone();
        self.do_edit_box(ui, &find_in, &inp_from, 9.5, Corners::ALL, None, &[]);
        ui.label(&lbl_to, "->", 9.5, TEXTALIGN_ML);
        let rep_in = self.ext.replace_with_input.clone();
        self.do_edit_box(ui, &rep_in, &inp_to, 9.5, Corners::ALL, None, &[]);
        let apply_lbl = (self.localize)("Apply");
        if self.do_button_editor(
            ui,
            panel_id("rep_apply"),
            apply_lbl.as_str(),
            0,
            &apply_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            let a = find_in.string().trim().parse::<u8>().unwrap_or(0);
            let b = rep_in.string().trim().parse::<u8>().unwrap_or(0);
            let count = self.apply_tile_find_replace(a, b);
            self.ext.replace_status = format!("Replaced: {count}");
        }

        (_, body) = body.h_split_top(4.0);
        let (row2, status_r) = body.h_split_top(16.0);
        let (lbl_sh, row2_r) = row2.v_split_left(76.0);
        let (inp_sh, apply_sh) = row2_r.v_split_left(52.0);
        let shift_lbl = (self.localize)("Num shift");
        ui.label(&lbl_sh, shift_lbl.as_str(), 9.5, TEXTALIGN_ML);
        let sh_in = self.ext.shift_delta_input.clone();
        self.do_edit_box(ui, &sh_in, &inp_sh, 9.5, Corners::ALL, None, &[]);
        let sh_btn = (self.localize)("Shift");
        if self.do_button_editor(
            ui,
            panel_id("rep_shift"),
            sh_btn.as_str(),
            0,
            &apply_sh,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            let delta = sh_in.string().trim().parse::<i32>().unwrap_or(0);
            let count = self.apply_special_number_shift(delta);
            self.ext.replace_status = format!("Shifted: {count}");
        }

        ui.label(&status_r, &self.ext.replace_status, 9.0, TEXTALIGN_ML);
    }

    fn render_quad_tools_panel(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        let w = 240.0_f32.min(map_view.w - 16.0);
        let h = 112.0;
        let panel = UiRect::new(map_view.x + map_view.w - w - 8.0, map_view.y + 126.0, w, h);
        panel.draw(
            ui.gfx,
            ColorRgba::new(0.08, 0.10, 0.13, 0.94),
            Corners::ALL,
            4.0,
        );
        panel.draw_outline(ui.gfx, ColorRgba::new(0.42, 0.52, 0.65, 0.85));

        let mut body = panel.margin(6.0);
        let (header, rest) = body.h_split_top(14.0);
        body = rest;
        let (title_r, close_r) = header.v_split_right(16.0);
        let title_str = (self.localize)("Quad Align & Gradient");
        ui.label(&title_r, title_str.as_str(), 10.0, TEXTALIGN_ML);
        if self.do_button_editor(
            ui,
            panel_id("qt_close"),
            "×",
            0,
            &close_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            self.ext.quad_tools_open = false;
            return;
        }

        (_, body) = body.h_split_top(4.0);
        let (row1, rest1) = body.h_split_top(16.0);
        body = rest1;
        let align_modes = [
            (QuadAlignMode::Left, "L"),
            (QuadAlignMode::CenterX, "CX"),
            (QuadAlignMode::Right, "R"),
            (QuadAlignMode::Top, "T"),
            (QuadAlignMode::CenterY, "CY"),
            (QuadAlignMode::Bottom, "B"),
            (QuadAlignMode::DistributeH, "DH"),
            (QuadAlignMode::DistributeV, "DV"),
        ];
        let bw = row1.w / align_modes.len() as f32;
        let mut r1 = row1;
        for (i, (mode, label)) in align_modes.into_iter().enumerate() {
            let b;
            (b, r1) = r1.v_split_left(bw - 2.0);
            let (_, rem) = r1.v_split_left(2.0);
            r1 = rem;
            if self.do_button_editor(
                ui,
                panel_id(&format!("qt_al_{i}")),
                label,
                0,
                &b,
                BUTTONFLAG_LEFT,
                None,
            ) != 0
            {
                self.apply_quad_align(mode);
            }
        }

        (_, body) = body.h_split_top(4.0);
        let (row2, _) = body.h_split_top(18.0);
        let (c1_r, row2_r) = row2.v_split_left(38.0);
        let (c2_r, row2_r) = row2_r.v_split_left(38.0);
        let (rad_r, apply_r) = row2_r.v_split_left(58.0);
        if let Some((c, _)) =
            self.do_color_picker_button(ui, panel_id("qt_ca"), &c1_r, self.ext.grad_color_a)
        {
            self.ext.grad_color_a = c;
        }
        if let Some((c, _)) =
            self.do_color_picker_button(ui, panel_id("qt_cb"), &c2_r, self.ext.grad_color_b)
        {
            self.ext.grad_color_b = c;
        }
        let rad_lbl = (self.localize)("Radial");
        if self.do_button_editor(
            ui,
            panel_id("qt_rad"),
            rad_lbl.as_str(),
            i32::from(self.ext.grad_radial),
            &rad_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            self.ext.grad_radial = !self.ext.grad_radial;
        }
        let grad_lbl = (self.localize)("Gradient");
        if self.do_button_editor(
            ui,
            panel_id("qt_grad_go"),
            grad_lbl.as_str(),
            0,
            &apply_r,
            BUTTONFLAG_LEFT,
            None,
        ) != 0
        {
            self.apply_quad_gradient();
        }
    }

    /// Render the Envelope Presets row inside the envelope editor toolbar.
    pub(crate) fn render_ext_envelope_presets(&mut self, ui: &mut UiCtx<'_>, mut bar: UiRect) {
        if !self.ext.cfg.quad_tools || bar.w < 160.0 {
            return;
        }
        let presets = [
            (EnvelopePresetKind::SineWave, "Sine"),
            (EnvelopePresetKind::Pulse, "Pulse"),
            (EnvelopePresetKind::Pendulum, "Pendulum"),
            (EnvelopePresetKind::SmoothLoop, "Loop"),
        ];
        for (i, (kind, label)) in presets.into_iter().enumerate() {
            let slot;
            (slot, bar) = bar.v_split_right(46.0);
            let (_, rem) = bar.v_split_right(3.0);
            bar = rem;
            let lbl = (self.localize)(label);
            let tip = (self.localize)("Apply curve preset to selected envelope.");
            if self.do_button_editor(
                ui,
                panel_id(&format!("ext_env_p_{i}")),
                lbl.as_str(),
                0,
                &slot,
                BUTTONFLAG_LEFT,
                Some(tip.as_str()),
            ) != 0
            {
                self.apply_envelope_preset(kind);
            }
        }
    }

    fn build_palette_entries(&self) -> Vec<PaletteEntry> {
        let mut entries = Vec::new();
        for qa in QuickAction::ALL {
            entries.push(PaletteEntry {
                category: "Action",
                title: qa.label().to_string(),
                subtitle: qa.description().to_string(),
                shortcut: String::new(),
                action: PaletteAction::QuickAction(*qa as usize),
            });
        }
        entries.push(PaletteEntry {
            category: "Tool",
            title: "Run Map Linter".to_string(),
            subtitle: "Inspect entities, teleports, switches, and assets".to_string(),
            shortcut: String::new(),
            action: PaletteAction::OpenLinter,
        });
        entries.push(PaletteEntry {
            category: "Tool",
            title: "Find & Replace Tiles / Shift Numbers".to_string(),
            subtitle: "Open batch tile replace & number shift dialog".to_string(),
            shortcut: String::new(),
            action: PaletteAction::OpenFindReplace,
        });
        entries.push(PaletteEntry {
            category: "Tool",
            title: "Test Map from Cursor".to_string(),
            subtitle: "Launch/reload local server and move to cursor tile".to_string(),
            shortcut: "Ctrl+F5".to_string(),
            action: PaletteAction::TestFromCursor,
        });

        let map = self.map();
        for (gi, g) in map.groups.iter().enumerate() {
            let gb = g.borrow();
            for (li, l) in gb.layers.iter().enumerate() {
                let lb = l.borrow();
                let name = if lb.name.is_empty() {
                    format!("Layer {li}")
                } else {
                    lb.name.clone()
                };
                entries.push(PaletteEntry {
                    category: "Layer",
                    title: format!("{} / {name}", gb.name),
                    subtitle: "Switch to layer".to_string(),
                    shortcut: String::new(),
                    action: PaletteAction::SelectLayer(gi, li),
                });
            }
        }
        entries
    }

    fn execute_palette_action(&mut self, ui: &mut UiCtx<'_>, action: PaletteAction) {
        self.ext.palette_open = false;
        match action {
            PaletteAction::QuickAction(idx) => {
                if let Some(qa) = QuickAction::ALL.get(idx) {
                    self.qa_call(ui, *qa);
                }
            }
            PaletteAction::OpenLinter => {
                self.ext.linter_open = true;
                self.run_editor_linter();
            }
            PaletteAction::OpenFindReplace => {
                self.ext.replace_open = true;
            }
            PaletteAction::TestFromCursor => {
                let mw = self.mouse_world_pos();
                self.test_from_cursor(
                    ui,
                    (mw.x / 32.0).floor() as i32,
                    (mw.y / 32.0).floor() as i32,
                );
            }
            PaletteAction::SelectLayer(group, layer) => {
                self.map_mut().select_layer(layer as i32, group as i32);
            }
            _ => {}
        }
    }

    fn render_command_palette(&mut self, ui: &mut UiCtx<'_>, map_view: UiRect) {
        let w = 340.0_f32.min(map_view.w - 24.0);
        let h = 220.0_f32.min(map_view.h - 24.0);
        let panel = UiRect::new(
            map_view.x + (map_view.w - w) * 0.5,
            map_view.y + 18.0,
            w,
            h,
        );
        panel.draw(
            ui.gfx,
            ColorRgba::new(0.07, 0.09, 0.12, 0.96),
            Corners::ALL,
            5.0,
        );
        panel.draw_outline(ui.gfx, ColorRgba::new(0.45, 0.68, 0.95, 0.9));

        if ui.consume_hotkey(renet_ui::HOTKEY_ESCAPE) {
            self.ext.palette_open = false;
            return;
        }

        let body = panel.margin(8.0);
        let (search_box, mut list_area) = body.h_split_top(18.0);
        let query_input = self.ext.palette_query.clone();
        if self.ext.palette_just_opened {
            query_input.activate(ui.input, InputPriority::Ui);
            self.ext.palette_just_opened = false;
        }
        self.do_edit_box(ui, &query_input, &search_box, 10.5, Corners::ALL, None, &[]);

        (_, list_area) = list_area.h_split_top(6.0);
        let entries = self.build_palette_entries();
        let filtered: Vec<_> = filter_palette(&entries, query_input.string().as_ref())
            .into_iter()
            .take(10)
            .collect();
        if filtered.is_empty() {
            let empty_lbl = (self.localize)("No matching commands.");
            ui.label(&list_area, empty_lbl.as_str(), 10.0, TEXTALIGN_ML);
            return;
        }

        if ui.input.key_press(KEY_DOWN) {
            self.ext.palette_selected = (self.ext.palette_selected + 1) % filtered.len();
        }
        if ui.input.key_press(KEY_UP) {
            self.ext.palette_selected = if self.ext.palette_selected == 0 {
                filtered.len() - 1
            } else {
                self.ext.palette_selected - 1
            };
        }
        self.ext.palette_selected = self.ext.palette_selected.min(filtered.len() - 1);

        if ui.consume_hotkey(renet_ui::HOTKEY_ENTER) {
            let act = entries[filtered[self.ext.palette_selected].0].action.clone();
            self.execute_palette_action(ui, act);
            return;
        }

        for (i, (entry_idx, _score)) in filtered.into_iter().enumerate() {
            let entry = &entries[entry_idx];
            let row;
            (row, list_area) = list_area.h_split_top(17.0);
            let (_, rem) = list_area.h_split_top(2.0);
            list_area = rem;
            let text = if entry.subtitle.is_empty() {
                format!("[{}] {}", entry.category, entry.title)
            } else {
                format!("[{}] {} - {}", entry.category, entry.title, entry.subtitle)
            };
            if self.do_button_menu_item(
                ui,
                panel_id(&format!("pal_row_{i}")),
                &text,
                i32::from(i == self.ext.palette_selected),
                &row,
                BUTTONFLAG_LEFT,
                None,
            ) != 0
            {
                self.execute_palette_action(ui, entry.action.clone());
                return;
            }
        }
    }
}
