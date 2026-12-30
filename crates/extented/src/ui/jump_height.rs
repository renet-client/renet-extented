use renet_ui::{ScrollRegion, UiCtx, UiRect};

use super::widgets::{
    ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions, begin_section_box, ext_checkbox,
    ext_color_picker, ext_slider, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_JUMP_HEIGHT, CMD_JUMP_HEIGHT_ALPHA, CMD_JUMP_HEIGHT_CEILING_STOP, CMD_JUMP_HEIGHT_COLOR,
    CMD_JUMP_HEIGHT_HIDE_NO_JUMP, CMD_JUMP_HEIGHT_SIZE,
};
use crate::config::ExtentedConfig;
use crate::features::DEFAULT_JUMP_HEIGHT_RGBA;

pub(super) fn render_jump_height_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.jump_height != 0;
    let warning = host.localize("This feature may be prohibited by the rules of some servers or communities. Only use it if you are sure it is allowed.");
    let options = SectionBoxOptions {
        red: true,
        help: Some(SectionBoxHelp {
            button: &state.jump_height_help_button,
            text: &warning,
        }),
        ..SectionBoxOptions::default()
    };
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Jump height"),
        if enabled { 6 } else { 1 },
        options,
        host,
    );
    if clipped {
        return false;
    }

    let jump_row = next_row(&mut box_area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.jump_height_id,
        &host.localize("Enable"),
        &mut cfg.jump_height,
        &jump_row,
        ROW_HEIGHT,
        &CMD_JUMP_HEIGHT,
    );
    if enabled {
        changed |= render_appearance_rows(ui, &mut box_area, state, cfg, host);
        changed |= render_visibility_rows(ui, &mut box_area, state, cfg, host);
    }
    changed
}

fn render_appearance_rows(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let color_row = next_row(area);
    let color_lbl = host.localize("Color");
    let mut changed = ext_color_picker(
        ui,
        host,
        &state.jump_height_color,
        &color_row,
        &color_lbl,
        &mut cfg.jump_height_color,
        DEFAULT_JUMP_HEIGHT_RGBA,
        &CMD_JUMP_HEIGHT_COLOR,
    );
    changed |= render_line_sliders(ui, area, state, cfg, host);
    changed
}

fn render_line_sliders(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;
    let size_row = next_row(area);
    if ext_slider(
        ui,
        host,
        &state.jump_height_size,
        &mut cfg.jump_height_size,
        &size_row,
        &host.localize("Thickness"),
        0,
        20,
        0,
        "",
        &CMD_JUMP_HEIGHT_SIZE,
    ) {
        cfg.jump_height_size = cfg.jump_height_size.clamp(0, 20);
        changed = true;
    }

    let alpha_row = next_row(area);
    if ext_slider(
        ui,
        host,
        &state.jump_height_alpha,
        &mut cfg.jump_height_alpha,
        &alpha_row,
        &host.localize("Alpha"),
        0,
        100,
        0,
        "%",
        &CMD_JUMP_HEIGHT_ALPHA,
    ) {
        cfg.jump_height_alpha = cfg.jump_height_alpha.clamp(0, 100);
        changed = true;
    }
    changed
}

fn render_visibility_rows(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let ceil_row = next_row(area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.jump_height_ceiling_stop_id,
        &host.localize("Stop at ceiling"),
        &mut cfg.jump_height_ceiling_stop,
        &ceil_row,
        ROW_HEIGHT,
        &CMD_JUMP_HEIGHT_CEILING_STOP,
    );

    let hide_no_jump_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.jump_height_hide_no_jump_id,
        &host.localize("Hide without double jump"),
        &mut cfg.jump_height_hide_no_jump,
        &hide_no_jump_row,
        ROW_HEIGHT,
        &CMD_JUMP_HEIGHT_HIDE_NO_JUMP,
    );
    changed
}
