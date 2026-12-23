//! `Network & Input` subtab inside `Extented` settings.

use renet_ui::{SCROLLBAR_OPTION_NOCLAMPVALUE, ScrollRegion, UiCtx, UiRect};

use super::widgets::{
    COLUMN_GAP, ROW_HEIGHT, SectionBoxOptions, begin_section_box, ext_checkbox, ext_slider,
    next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_ANTIPING_IMPROVED, CMD_ANTIPING_NEGATIVE_BUFFER, CMD_ANTIPING_STABLE_DIRECTION,
    CMD_ANTIPING_UNCERTAINTY_SCALE, CMD_FAST_INPUT, CMD_FAST_INPUT_AMOUNT, CMD_FAST_INPUT_OTHERS,
    CMD_FAST_INPUT_REPREDICT_HOOK, CMD_PRED_MARGIN_IN_FREEZE, CMD_PRED_MARGIN_IN_FREEZE_AMOUNT,
    CMD_REMOVE_ANTI, CMD_REMOVE_ANTI_DELAY_TICKS, CMD_REMOVE_ANTI_TICKS,
    CMD_UNPRED_OTHERS_IN_FREEZE, CommandHint, CommandValueKind,
};
use crate::config::ExtentedConfig;

const CMD_SUB_TICK_AIMING: CommandHint<'static> =
    CommandHint::new("cl_sub_tick_aiming", CommandValueKind::Bool);
const CMD_PREDICTION_MARGIN: CommandHint<'static> = CommandHint::new(
    "cl_prediction_margin",
    CommandValueKind::Int {
        min: 1,
        max: 300,
        unit: "ms",
    },
);

pub(super) fn render_network_input_tab(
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

    let mut changed = false;
    changed |= render_input_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::gores::render_gores_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_antiping_smoothing_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_anti_latency_box(ui, scroll, &mut right, state, cfg, host);
    changed
}

fn render_input_box(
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
        &host.localize("Input"),
        5,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    let row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.fast_input_id,
        &host.localize("Fast input (reduced visual delay)"),
        &mut cfg.fast_input,
        &row,
        ROW_HEIGHT,
        &CMD_FAST_INPUT,
    ) {
        changed = true;
    }

    let amount_row = next_row(&mut box_area);
    if ext_slider(
        ui,
        host,
        &state.fast_input_amount,
        &mut cfg.fast_input_amount,
        &amount_row,
        &host.localize("Amount"),
        1,
        40,
        SCROLLBAR_OPTION_NOCLAMPVALUE,
        "ms",
        &CMD_FAST_INPUT_AMOUNT,
    ) {
        cfg.fast_input_amount = cfg.fast_input_amount.clamp(1, 100);
        changed = true;
    }

    let others_row = next_row(&mut box_area);
    if cfg.fast_input != 0
        && ext_checkbox(
            ui,
            host,
            state.fast_input_others_id,
            &host.localize("Fast input others"),
            &mut cfg.fast_input_others,
            &others_row,
            ROW_HEIGHT,
            &CMD_FAST_INPUT_OTHERS,
        )
    {
        changed = true;
    }

    let subtick_row = next_row(&mut box_area);
    let mut sub_tick = host.sub_tick_aiming();
    if ext_checkbox(
        ui,
        host,
        state.sub_tick_aiming_id,
        &host.localize("Sub-tick aiming"),
        &mut sub_tick,
        &subtick_row,
        ROW_HEIGHT,
        CMD_SUB_TICK_AIMING,
    ) {
        host.set_sub_tick_aiming(sub_tick);
    }

    let hook_row = next_row(&mut box_area);
    if sub_tick == 0
        && ext_checkbox(
            ui,
            host,
            state.fast_input_repredict_hook_id,
            &host.localize("Repredict on mid-tick hook direction change (may lag)"),
            &mut cfg.fast_input_repredict_hook,
            &hook_row,
            ROW_HEIGHT,
            &CMD_FAST_INPUT_REPREDICT_HOOK,
        )
    {
        changed = true;
    }

    changed
}

fn render_anti_latency_box(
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
        &host.localize("Anti Latency Tools"),
        7,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    let margin_row = next_row(&mut box_area);
    let mut margin = host.prediction_margin();
    if ext_slider(
        ui,
        host,
        &state.prediction_margin,
        &mut margin,
        &margin_row,
        &host.localize("Prediction margin"),
        10,
        75,
        SCROLLBAR_OPTION_NOCLAMPVALUE,
        "ms",
        CMD_PREDICTION_MARGIN,
    ) {
        host.set_prediction_margin(margin.clamp(1, 300));
    }

    let remove_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.remove_anti_id,
        &host.localize("Remove prediction & antiping in freeze"),
        &mut cfg.remove_anti,
        &remove_row,
        ROW_HEIGHT,
        &CMD_REMOVE_ANTI,
    ) {
        changed = true;
    }

    let ticks_row = next_row(&mut box_area);
    let delay_row = next_row(&mut box_area);
    if cfg.remove_anti != 0 {
        if cfg.remove_anti_delay_ticks < cfg.remove_anti_ticks {
            cfg.remove_anti_delay_ticks = cfg.remove_anti_ticks.max(5);
            changed = true;
        }
        let mut ticks_ms = cfg.remove_anti_ticks * 20;
        if ext_slider(
            ui,
            host,
            &state.remove_anti_ticks,
            &mut ticks_ms,
            &ticks_row,
            &host.localize("Wait before disabling"),
            100,
            300,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "ms",
            &CMD_REMOVE_ANTI_TICKS,
        ) {
            cfg.remove_anti_ticks = ((ticks_ms + 10) / 20).clamp(0, 20);
            changed = true;
        }
        let mut delay_ms = cfg.remove_anti_delay_ticks * 20;
        if ext_slider(
            ui,
            host,
            &state.remove_anti_delay_ticks,
            &mut delay_ms,
            &delay_row,
            &host.localize("Transition duration"),
            100,
            3000,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "ms",
            &CMD_REMOVE_ANTI_DELAY_TICKS,
        ) {
            cfg.remove_anti_delay_ticks = ((delay_ms + 10) / 20).clamp(5, 150);
            changed = true;
        }
    }

    let unpred_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.unpred_others_in_freeze_id,
        &host.localize("Don't predict other players if you are frozen"),
        &mut cfg.unpred_others_in_freeze,
        &unpred_row,
        ROW_HEIGHT,
        &CMD_UNPRED_OTHERS_IN_FREEZE,
    ) {
        changed = true;
    }

    let freeze_margin_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.pred_margin_in_freeze_id,
        &host.localize("Adjust prediction margin while frozen"),
        &mut cfg.pred_margin_in_freeze,
        &freeze_margin_row,
        ROW_HEIGHT,
        &CMD_PRED_MARGIN_IN_FREEZE,
    ) {
        changed = true;
    }

    let freeze_amount_row = next_row(&mut box_area);
    if cfg.pred_margin_in_freeze != 0
        && ext_slider(
            ui,
            host,
            &state.pred_margin_in_freeze_amount,
            &mut cfg.pred_margin_in_freeze_amount,
            &freeze_amount_row,
            &host.localize("Frozen margin"),
            0,
            100,
            0,
            "ms",
            &CMD_PRED_MARGIN_IN_FREEZE_AMOUNT,
        )
    {
        cfg.pred_margin_in_freeze_amount = cfg.pred_margin_in_freeze_amount.clamp(0, 2000);
        changed = true;
    }

    changed
}

fn render_antiping_smoothing_box(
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
        &host.localize("Anti Ping Smoothing"),
        4,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;

    let improved_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.antiping_improved_id,
        &host.localize("Use new smoothing algorithm"),
        &mut cfg.antiping_improved,
        &improved_row,
        ROW_HEIGHT,
        &CMD_ANTIPING_IMPROVED,
    ) {
        changed = true;
    }

    let stable_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.antiping_stable_direction_id,
        &host.localize("Optimistic prediction in stable direction"),
        &mut cfg.antiping_stable_direction,
        &stable_row,
        ROW_HEIGHT,
        &CMD_ANTIPING_STABLE_DIRECTION,
    ) {
        changed = true;
    }

    let neg_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.antiping_negative_buffer_id,
        &host.localize("Remember instability for longer"),
        &mut cfg.antiping_negative_buffer,
        &neg_row,
        ROW_HEIGHT,
        &CMD_ANTIPING_NEGATIVE_BUFFER,
    ) {
        changed = true;
    }

    let scale_row = next_row(&mut box_area);
    if ext_slider(
        ui,
        host,
        &state.antiping_uncertainty_scale,
        &mut cfg.antiping_uncertainty_scale,
        &scale_row,
        &host.localize("Uncertainty duration"),
        50,
        400,
        SCROLLBAR_OPTION_NOCLAMPVALUE,
        "%",
        &CMD_ANTIPING_UNCERTAINTY_SCALE,
    ) {
        cfg.antiping_uncertainty_scale = cfg.antiping_uncertainty_scale.clamp(25, 400);
        changed = true;
    }

    changed
}
