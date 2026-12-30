//! `QoL` settings section for the `Editor` enhancements (`re_editor_*`).

use renet_ui::{ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ExtDropDownState, ExtSliderState, ROW_HEIGHT, SectionBoxOptions, begin_section_box,
    ext_checkbox, ext_dropdown, ext_slider, next_row,
};
use crate::commands::*;
use crate::config::ExtentedConfig;

pub(super) struct QolEditorUiState {
    pub linter_id: UiId,
    pub links_dd: ExtDropDownState,
    pub physics_ruler_id: UiId,
    pub test_cursor_id: UiId,
    pub brush_tools_id: UiId,
    pub quad_tools_id: UiId,
    pub minimap_id: UiId,
    pub minimap_size: ExtSliderState,
    pub minimap_alpha: ExtSliderState,
    pub command_palette_id: UiId,
    pub backups_id: UiId,
    pub backup_count: ExtSliderState,
}

impl Default for QolEditorUiState {
    fn default() -> Self {
        Self {
            linter_id: UiId::new_unique(),
            links_dd: ExtDropDownState::default(),
            physics_ruler_id: UiId::new_unique(),
            test_cursor_id: UiId::new_unique(),
            brush_tools_id: UiId::new_unique(),
            quad_tools_id: UiId::new_unique(),
            minimap_id: UiId::new_unique(),
            minimap_size: ExtSliderState::default(),
            minimap_alpha: ExtSliderState::default(),
            command_palette_id: UiId::new_unique(),
            backups_id: UiId::new_unique(),
            backup_count: ExtSliderState::default(),
        }
    }
}

pub(super) fn render_editor_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut QolEditorUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let minimap_on = cfg.editor_minimap != 0;
    let backups_on = cfg.editor_backups != 0;
    let rows = 9 + if minimap_on { 2 } else { 0 } + usize::from(backups_on);

    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Editor"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    for (id, val, label, cmd) in [
        (state.linter_id, &mut cfg.editor_linter, "Map Linter", &CMD_EDITOR_LINTER),
        (
            state.physics_ruler_id,
            &mut cfg.editor_physics_ruler,
            "Physics ruler",
            &CMD_EDITOR_PHYSICS_RULER,
        ),
        (
            state.test_cursor_id,
            &mut cfg.editor_test_cursor,
            "Test from cursor",
            &CMD_EDITOR_TEST_CURSOR,
        ),
        (
            state.brush_tools_id,
            &mut cfg.editor_brush_tools,
            "Brush geometry, Mirror & Find/Replace",
            &CMD_EDITOR_BRUSH_TOOLS,
        ),
        (
            state.quad_tools_id,
            &mut cfg.editor_quad_tools,
            "Advanced Quads, Layer lock & Envelope presets",
            &CMD_EDITOR_QUAD_TOOLS,
        ),
        (
            state.command_palette_id,
            &mut cfg.editor_command_palette,
            "Command palette (Ctrl+P)",
            &CMD_EDITOR_COMMAND_PALETTE,
        ),
    ] {
        let r = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &r, ROW_HEIGHT, cmd);
    }

    let links_opts = [
        host.localize("Off"),
        host.localize("Hovered"),
        host.localize("All"),
    ];
    let links_refs: Vec<&str> = links_opts.iter().map(String::as_str).collect();
    let r_links = next_row(&mut area);
    let cur_links = cfg.editor_links.clamp(0, 2);
    let next_links = ext_dropdown(
        ui,
        host,
        &mut state.links_dd,
        &r_links,
        &host.localize("Tele & Switch link lines"),
        cur_links,
        &links_refs,
        &CMD_EDITOR_LINKS,
    );
    if next_links != cur_links {
        cfg.editor_links = next_links.clamp(0, 2);
        changed = true;
    }

    let r_mm = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.minimap_id,
        &host.localize("Minimap overlay"),
        &mut cfg.editor_minimap,
        &r_mm,
        ROW_HEIGHT,
        &CMD_EDITOR_MINIMAP,
    );
    if minimap_on {
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.minimap_size,
            &mut cfg.editor_minimap_size,
            &r,
            &host.localize("Minimap size"),
            90,
            260,
            0,
            " px",
            &CMD_EDITOR_MINIMAP_SIZE,
        );
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.minimap_alpha,
            &mut cfg.editor_minimap_alpha,
            &r,
            &host.localize("Minimap opacity"),
            25,
            95,
            0,
            "%",
            &CMD_EDITOR_MINIMAP_ALPHA,
        );
    }

    let r_bk = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.backups_id,
        &host.localize("Rotating backups"),
        &mut cfg.editor_backups,
        &r_bk,
        ROW_HEIGHT,
        &CMD_EDITOR_BACKUPS,
    );
    if backups_on {
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &state.backup_count,
            &mut cfg.editor_backup_count,
            &r,
            &host.localize("Max backups per map"),
            1,
            20,
            0,
            "",
            &CMD_EDITOR_BACKUP_COUNT,
        );
    }

    changed
}
