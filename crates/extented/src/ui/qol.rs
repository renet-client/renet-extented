//! `QoL` subtab inside `Extented` settings.

use renet_ui::{ScrollRegion, UiCtx, UiRect};

use super::widgets::{
    COLUMN_GAP, ROW_HEIGHT, SectionBoxOptions, begin_section_box, ext_checkbox, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{CMD_HIDE_JOIN_MOTD, CMD_SCOREBOARD_ALWAYS_CURSOR};
use crate::config::ExtentedConfig;

pub(super) fn render_qol_tab(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    content: UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let col_width = ((content.w - COLUMN_GAP) / 2.0).max(160.0);
    let (mut left, mut right) = content.v_split_left(col_width);
    right = right.v_split_left(COLUMN_GAP).1;

    let mut changed = render_misc_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::info_panel::render_info_panel_left_column(
        ui,
        scroll,
        &mut left,
        state,
        cfg,
        host,
    );
    changed |= super::info_panel::render_info_panel_right_column(
        ui,
        scroll,
        &mut right,
        state,
        cfg,
        host,
    );
    changed
}

fn render_misc_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Misc"),
        2,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    let motd_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.hide_join_motd_id,
        &host.localize("Hide join info"),
        &mut cfg.hide_join_motd,
        &motd_row,
        ROW_HEIGHT,
        &CMD_HIDE_JOIN_MOTD,
    ) {
        changed = true;
    }

    let cursor_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.scoreboard_always_cursor_id,
        &host.localize("Always show cursor in TAB"),
        &mut cfg.scoreboard_always_cursor,
        &cursor_row,
        ROW_HEIGHT,
        &CMD_SCOREBOARD_ALWAYS_CURSOR,
    ) {
        changed = true;
    }

    changed
}
