use renet_ui::{ScrollRegion, UiCtx, UiRect};

use super::widgets::{
    ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions, begin_section_box, ext_checkbox, ext_slider,
    next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_GORES_BUFFER, CMD_GORES_HUD_HAMMER, CMD_GORES_MODE, CMD_GORES_RETURN_DELAY_MS,
};
use crate::config::ExtentedConfig;

pub(super) fn render_gores_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let help = host.localize("Gores mode keeps the gun equipped between hammer hits: when the hammer is selected, pressing fire automatically switches to it for one hit, then returns to the gun after reloading.");
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Gores mode"),
        4,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.gores_help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let enable_row = next_row(&mut box_area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.gores_mode_id,
        &host.localize("Enable"),
        &mut cfg.gores_mode,
        &enable_row,
        ROW_HEIGHT,
        &CMD_GORES_MODE,
    );
    changed |= render_options(ui, &mut box_area, state, cfg, host);
    changed
}

fn render_options(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let delay_row = next_row(area);
    let mut changed = ext_slider(
        ui,
        host,
        &state.gores_return_delay_ms,
        &mut cfg.gores_return_delay_ms,
        &delay_row,
        &host.localize("Return delay"),
        0,
        500,
        0,
        "ms",
        &CMD_GORES_RETURN_DELAY_MS,
    );

    let buffer_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.gores_buffer_id,
        &host.localize("Buffer next hit"),
        &mut cfg.gores_buffer,
        &buffer_row,
        ROW_HEIGHT,
        &CMD_GORES_BUFFER,
    );

    let hud_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.gores_hud_hammer_id,
        &host.localize("Show hammer in HUD"),
        &mut cfg.gores_hud_hammer,
        &hud_row,
        ROW_HEIGHT,
        &CMD_GORES_HUD_HAMMER,
    );
    changed
}
