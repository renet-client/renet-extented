//! `Network & Input` subtab: input prediction modes and input responsiveness tools.

use renet_ui::{ButtonContainer, SCROLLBAR_OPTION_NOCLAMPVALUE, ScrollRegion, UiCtx, UiId, UiRect};

use super::network_input_latency::{
    render_anti_latency_box, render_antiping_box, render_world_prediction_box,
};
use super::widgets::{
    COLUMN_GAP, ExtDropDownState, ExtSliderState, ROW_HEIGHT, SectionBoxHelp, SectionBoxOptions,
    begin_section_box, ext_checkbox, ext_dropdown, ext_slider, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_ALWAYS_REPREDICT, CMD_FAST_INPUT_AMOUNT, CMD_FAST_INPUT_OTHERS,
    CMD_FAST_INPUT_REPREDICT_HOOK, CMD_INPUT_ADAPTIVE_JITTER, CMD_INPUT_BEST_SMOOTHING,
    CMD_INPUT_BOUNDARY_FILTER, CMD_INPUT_DEBOUNCE, CMD_INPUT_F_AMOUNT, CMD_INPUT_HOOK_AMOUNT_MS,
    CMD_INPUT_HOOK_AMOUNT_TICKS, CMD_INPUT_LATENCY_COMP, CMD_INPUT_OTHERS_AMOUNT_MS,
    CMD_INPUT_OTHERS_AMOUNT_TICKS, CMD_INPUT_OTHERS_IMMEDIATE, CMD_INPUT_OTHERS_ONLY_FROZEN,
    CMD_INPUT_OTHERS_SEPARATE, CMD_INPUT_PRED_AMOUNT_TICKS, CMD_INPUT_PRED_INTERP,
    CMD_INPUT_PRED_INTERP_CURVE, CMD_INPUT_PRED_MODE, CMD_INPUT_SNOW_HOOK_LINK,
    CMD_INPUT_SPLIT_HOOK, CMD_MICRO_TAP, CMD_MICRO_TAP_CONDITION, CMD_MICRO_TAP_TICKS,
    CMD_SNAP_TAP, CMD_SNAP_TAP_DELAY_MS, CommandHint, CommandValueKind,
};
use crate::config::ExtentedConfig;
use crate::features::{
    INPUT_PRED_ACLIENT, INPUT_PRED_AX30, INPUT_PRED_AXV2, INPUT_PRED_AXV3, INPUT_PRED_BEST,
    INPUT_PRED_F, INPUT_PRED_TCLIENT,
};

const CMD_SUB_TICK_AIMING: CommandHint<'static> =
    CommandHint::new("cl_sub_tick_aiming", CommandValueKind::Bool);

/// Persistent widget IDs and states for the `Network & Input` tab.
pub(super) struct NetworkInputUiState {
    pub pred_help_button: ButtonContainer,
    pub pred_mode: ExtDropDownState,
    pub fast_input_amount: ExtSliderState,
    pub pred_amount_ticks: ExtSliderState,
    pub f_amount: ExtSliderState,
    pub best_smoothing: ExtSliderState,
    pub latency_comp: ExtSliderState,
    pub pred_interp: ExtDropDownState,
    pub pred_interp_curve: ExtDropDownState,
    pub adaptive_jitter: ExtDropDownState,
    pub boundary_filter: ExtDropDownState,
    pub split_hook_id: UiId,
    pub hook_amount_ms: ExtSliderState,
    pub hook_amount_ticks: ExtSliderState,
    pub snow_hook_link_id: UiId,
    pub fast_input_others_id: UiId,
    pub others_separate_id: UiId,
    pub others_amount_ms: ExtSliderState,
    pub others_amount_ticks: ExtSliderState,
    pub others_only_frozen_id: UiId,
    pub others_immediate: ExtDropDownState,
    pub enhance_help_button: ButtonContainer,
    pub sub_tick_aiming_id: UiId,
    pub fast_input_repredict_hook_id: UiId,
    pub always_repredict_id: UiId,
    pub input_debounce_id: UiId,
    pub snap_tap_id: UiId,
    pub snap_tap_delay_ms: ExtSliderState,
    pub micro_tap_id: UiId,
    pub micro_tap_condition: ExtDropDownState,
    pub micro_tap_ticks: ExtSliderState,
    pub prediction_margin: ExtSliderState,
    pub auto_margin_id: UiId,
    pub fast_map_download_id: UiId,
    pub fast_map_download_window: ExtSliderState,
    pub remove_anti_id: UiId,
    pub remove_anti_ticks: ExtSliderState,
    pub remove_anti_delay_ticks: ExtSliderState,
    pub unpred_others_in_freeze_id: UiId,
    pub pred_margin_in_freeze_id: UiId,
    pub pred_margin_in_freeze_amount: ExtSliderState,
    pub antiping_id: UiId,
    pub antiping_players: ExtDropDownState,
    pub antiping_grenade_id: UiId,
    pub antiping_weapons_id: UiId,
    pub antiping_gunfire_id: UiId,
    pub antiping_preinput_id: UiId,
    pub antiping_smooth_id: UiId,
    pub antiping_limit: ExtSliderState,
    pub antiping_percent: ExtSliderState,
    pub antiping_improved_id: UiId,
    pub antiping_stable_direction_id: UiId,
    pub antiping_negative_buffer_id: UiId,
    pub antiping_uncertainty_scale: ExtSliderState,
    pub predict_ddnet_teleport_id: UiId,
    pub predict_death_tiles_id: UiId,
    pub predict_tele_to_death_id: UiId,
    pub predict_others_effects_id: UiId,
    pub predict_grenade_gores_tele_id: UiId,
    pub predict_vanilla_hammer_fix_id: UiId,
}

impl Default for NetworkInputUiState {
    fn default() -> Self {
        Self {
            pred_help_button: ButtonContainer::new(),
            pred_mode: ExtDropDownState::default(),
            fast_input_amount: ExtSliderState::default(),
            pred_amount_ticks: ExtSliderState::default(),
            f_amount: ExtSliderState::default(),
            best_smoothing: ExtSliderState::default(),
            latency_comp: ExtSliderState::default(),
            pred_interp: ExtDropDownState::default(),
            pred_interp_curve: ExtDropDownState::default(),
            adaptive_jitter: ExtDropDownState::default(),
            boundary_filter: ExtDropDownState::default(),
            split_hook_id: UiId::new_unique(),
            hook_amount_ms: ExtSliderState::default(),
            hook_amount_ticks: ExtSliderState::default(),
            snow_hook_link_id: UiId::new_unique(),
            fast_input_others_id: UiId::new_unique(),
            others_separate_id: UiId::new_unique(),
            others_amount_ms: ExtSliderState::default(),
            others_amount_ticks: ExtSliderState::default(),
            others_only_frozen_id: UiId::new_unique(),
            others_immediate: ExtDropDownState::default(),
            enhance_help_button: ButtonContainer::new(),
            sub_tick_aiming_id: UiId::new_unique(),
            fast_input_repredict_hook_id: UiId::new_unique(),
            always_repredict_id: UiId::new_unique(),
            input_debounce_id: UiId::new_unique(),
            snap_tap_id: UiId::new_unique(),
            snap_tap_delay_ms: ExtSliderState::default(),
            micro_tap_id: UiId::new_unique(),
            micro_tap_condition: ExtDropDownState::default(),
            micro_tap_ticks: ExtSliderState::default(),
            prediction_margin: ExtSliderState::default(),
            auto_margin_id: UiId::new_unique(),
            fast_map_download_id: UiId::new_unique(),
            fast_map_download_window: ExtSliderState::default(),
            remove_anti_id: UiId::new_unique(),
            remove_anti_ticks: ExtSliderState::default(),
            remove_anti_delay_ticks: ExtSliderState::default(),
            unpred_others_in_freeze_id: UiId::new_unique(),
            pred_margin_in_freeze_id: UiId::new_unique(),
            pred_margin_in_freeze_amount: ExtSliderState::default(),
            antiping_id: UiId::new_unique(),
            antiping_players: ExtDropDownState::default(),
            antiping_grenade_id: UiId::new_unique(),
            antiping_weapons_id: UiId::new_unique(),
            antiping_gunfire_id: UiId::new_unique(),
            antiping_preinput_id: UiId::new_unique(),
            antiping_smooth_id: UiId::new_unique(),
            antiping_limit: ExtSliderState::default(),
            antiping_percent: ExtSliderState::default(),
            antiping_improved_id: UiId::new_unique(),
            antiping_stable_direction_id: UiId::new_unique(),
            antiping_negative_buffer_id: UiId::new_unique(),
            antiping_uncertainty_scale: ExtSliderState::default(),
            predict_ddnet_teleport_id: UiId::new_unique(),
            predict_death_tiles_id: UiId::new_unique(),
            predict_tele_to_death_id: UiId::new_unique(),
            predict_others_effects_id: UiId::new_unique(),
            predict_grenade_gores_tele_id: UiId::new_unique(),
            predict_vanilla_hammer_fix_id: UiId::new_unique(),
        }
    }
}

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
    changed |= render_input_pred_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_input_enhancements_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::gores::render_gores_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_anti_latency_box(ui, scroll, &mut right, state, cfg, host);
    changed |= render_antiping_box(ui, scroll, &mut right, state, cfg, host);
    changed |= render_world_prediction_box(ui, scroll, &mut right, state, cfg, host);
    changed
}

fn is_latency_comp_mode(mode: i32) -> bool {
    matches!(
        mode,
        INPUT_PRED_BEST | INPUT_PRED_ACLIENT | INPUT_PRED_AX30 | INPUT_PRED_AXV2 | INPUT_PRED_AXV3
    )
}

fn count_input_pred_rows(cfg: &ExtentedConfig) -> usize {
    let mode = cfg.active_input_pred_mode();
    if mode == 0 {
        return 1;
    }
    let mut rows = 8;
    if mode == INPUT_PRED_BEST {
        rows += 2;
    } else if is_latency_comp_mode(mode) {
        rows += 1;
    }
    if cfg.input_pred_interp == 0 && is_latency_comp_mode(mode) {
        rows += 1;
    }
    rows += usize::from(cfg.input_split_hook != 0);
    if cfg.fast_input_others != 0 {
        rows += 3 + usize::from(cfg.input_others_separate != 0);
    }
    rows
}

fn render_input_pred_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let help = host.localize("Combines prediction engines from TClient, BestClient, and AClient. Curve, jitter compensation, boundary filter, and hook/other-player overrides work on top of any active mode.");
    let rows = count_input_pred_rows(cfg);
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Input prediction"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.network_input.pred_help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let modes = [
        host.localize("Off"),
        "TClient".to_owned(),
        "Best".to_owned(),
        "Saiko".to_owned(),
        "Delta".to_owned(),
        "F".to_owned(),
        "Cloud".to_owned(),
        "Meow".to_owned(),
        "Snow".to_owned(),
        "Next".to_owned(),
        "AClient".to_owned(),
        "aX30".to_owned(),
        "aXv2".to_owned(),
        "aXv3".to_owned(),
    ];
    let refs: Vec<&str> = modes.iter().map(String::as_str).collect();
    let cur_mode = cfg.active_input_pred_mode();
    let row = next_row(&mut area);
    let sel = ext_dropdown(
        ui,
        host,
        &mut state.network_input.pred_mode,
        &row,
        &host.localize("Mode"),
        cur_mode,
        &refs,
        &CMD_INPUT_PRED_MODE,
    );
    let mut changed = false;
    if sel != cur_mode {
        cfg.input_pred_mode = sel;
        cfg.fast_input = i32::from(sel != 0);
        changed = true;
    }

    let mode = cfg.active_input_pred_mode();
    if mode != 0 {
        changed |= render_mode_tuning(ui, &mut area, &mut state.network_input, cfg, host, mode);
        changed |= render_modifiers(ui, &mut area, &mut state.network_input, cfg, host, mode);
        changed |= render_others_pred(ui, &mut area, &mut state.network_input, cfg, host, mode);
    }
    changed
}

fn render_mode_tuning(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
    mode: i32,
) -> bool {
    let mut changed = false;
    let row = next_row(area);
    if mode == INPUT_PRED_TCLIENT {
        if ext_slider(
            ui,
            host,
            &st.fast_input_amount,
            &mut cfg.fast_input_amount,
            &row,
            &host.localize("Offset"),
            1,
            40,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "ms",
            &CMD_FAST_INPUT_AMOUNT,
        ) {
            cfg.fast_input_amount = cfg.fast_input_amount.clamp(1, 100);
            changed = true;
        }
    } else if mode == INPUT_PRED_F {
        if ext_slider(
            ui,
            host,
            &st.f_amount,
            &mut cfg.input_f_amount,
            &row,
            &host.localize("Fine offset (0.001t)"),
            0,
            3000,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "",
            &CMD_INPUT_F_AMOUNT,
        ) {
            cfg.input_f_amount = cfg.input_f_amount.clamp(0, 5000);
            changed = true;
        }
    } else if ext_slider(
        ui,
        host,
        &st.pred_amount_ticks,
        &mut cfg.input_pred_amount_ticks,
        &row,
        &host.localize("Lookahead (0.01t)"),
        0,
        300,
        SCROLLBAR_OPTION_NOCLAMPVALUE,
        "",
        &CMD_INPUT_PRED_AMOUNT_TICKS,
    ) {
        cfg.input_pred_amount_ticks = cfg.input_pred_amount_ticks.clamp(0, 1000);
        changed = true;
    }

    if mode == INPUT_PRED_BEST {
        let smooth_row = next_row(area);
        if ext_slider(
            ui,
            host,
            &st.best_smoothing,
            &mut cfg.input_best_smoothing,
            &smooth_row,
            &host.localize("Offset smoothing"),
            0,
            100,
            0,
            "%",
            &CMD_INPUT_BEST_SMOOTHING,
        ) {
            changed = true;
        }
    }
    if is_latency_comp_mode(mode) {
        let comp_row = next_row(area);
        if ext_slider(
            ui,
            host,
            &st.latency_comp,
            &mut cfg.input_latency_comp,
            &comp_row,
            &host.localize("Latency compensation"),
            0,
            50,
            0,
            "%",
            &CMD_INPUT_LATENCY_COMP,
        ) {
            changed = true;
        }
    }
    changed
}

fn render_modifiers(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
    mode: i32,
) -> bool {
    let mut changed = false;
    let curves = [
        host.localize("Auto"),
        host.localize("Linear"),
        host.localize("Cubic"),
        host.localize("Smooth"),
        "Catmull-Rom".to_owned(),
        host.localize("Monotone Hermite"),
        host.localize("Harmonic PCHIP"),
    ];
    let c_refs: Vec<&str> = curves.iter().map(String::as_str).collect();
    let row = next_row(area);
    let sel = ext_dropdown(
        ui,
        host,
        &mut st.pred_interp,
        &row,
        &host.localize("Trajectory"),
        cfg.input_pred_interp,
        &c_refs,
        &CMD_INPUT_PRED_INTERP,
    );
    if sel != cfg.input_pred_interp {
        cfg.input_pred_interp = sel;
        changed = true;
    }

    if cfg.input_pred_interp == 0 && is_latency_comp_mode(mode) {
        let presets = [
            host.localize("Linear"),
            host.localize("Cubic"),
            host.localize("Smooth"),
        ];
        let p_refs: Vec<&str> = presets.iter().map(String::as_str).collect();
        let prow = next_row(area);
        let idx = (cfg.input_pred_interp_curve - 1).clamp(0, 2);
        let psel = ext_dropdown(
            ui,
            host,
            &mut st.pred_interp_curve,
            &prow,
            &host.localize("Auto curve"),
            idx,
            &p_refs,
            &CMD_INPUT_PRED_INTERP_CURVE,
        );
        if psel != idx {
            cfg.input_pred_interp_curve = psel + 1;
            changed = true;
        }
    }

    changed |= render_jitter_and_boundary(ui, area, st, cfg, host);
    changed |= render_hook_overrides(ui, area, st, cfg, host, mode);
    changed
}

fn render_jitter_and_boundary(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;
    let jitters = [
        host.localize("Off"),
        host.localize("Auto"),
        host.localize("Ping variance"),
        host.localize("RTT + Snap jitter"),
        host.localize("EWMA + Loss"),
    ];
    let j_refs: Vec<&str> = jitters.iter().map(String::as_str).collect();
    let jrow = next_row(area);
    let jsel = ext_dropdown(
        ui,
        host,
        &mut st.adaptive_jitter,
        &jrow,
        &host.localize("Adaptive jitter"),
        cfg.input_adaptive_jitter,
        &j_refs,
        &CMD_INPUT_ADAPTIVE_JITTER,
    );
    if jsel != cfg.input_adaptive_jitter {
        cfg.input_adaptive_jitter = jsel;
        changed = true;
    }

    let filters = [
        host.localize("Off"),
        host.localize("Auto"),
        host.localize("Line clamp"),
        host.localize("Binary probe"),
        host.localize("Axis wall-slide"),
    ];
    let f_refs: Vec<&str> = filters.iter().map(String::as_str).collect();
    let frow = next_row(area);
    let fsel = ext_dropdown(
        ui,
        host,
        &mut st.boundary_filter,
        &frow,
        &host.localize("Boundary filter"),
        cfg.input_boundary_filter,
        &f_refs,
        &CMD_INPUT_BOUNDARY_FILTER,
    );
    if fsel != cfg.input_boundary_filter {
        cfg.input_boundary_filter = fsel;
        changed = true;
    }
    changed
}

fn render_hook_overrides(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
    mode: i32,
) -> bool {
    let mut changed = false;
    let split_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.split_hook_id,
        &host.localize("Separate hook offset"),
        &mut cfg.input_split_hook,
        &split_row,
        ROW_HEIGHT,
        &CMD_INPUT_SPLIT_HOOK,
    );
    if cfg.input_split_hook != 0 {
        let hook_row = next_row(area);
        if mode == INPUT_PRED_TCLIENT {
            if ext_slider(
                ui,
                host,
                &st.hook_amount_ms,
                &mut cfg.input_hook_amount_ms,
                &hook_row,
                &host.localize("Hook offset"),
                1,
                40,
                SCROLLBAR_OPTION_NOCLAMPVALUE,
                "ms",
                &CMD_INPUT_HOOK_AMOUNT_MS,
            ) {
                cfg.input_hook_amount_ms = cfg.input_hook_amount_ms.clamp(1, 100);
                changed = true;
            }
        } else if ext_slider(
            ui,
            host,
            &st.hook_amount_ticks,
            &mut cfg.input_hook_amount_ticks,
            &hook_row,
            &host.localize("Hook lookahead (0.01t)"),
            0,
            600,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "",
            &CMD_INPUT_HOOK_AMOUNT_TICKS,
        ) {
            cfg.input_hook_amount_ticks = cfg.input_hook_amount_ticks.clamp(0, 3000);
            changed = true;
        }
    }

    let link_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.snow_hook_link_id,
        &host.localize("Hooked player inherits hook offset (Snow)"),
        &mut cfg.input_snow_hook_link,
        &link_row,
        ROW_HEIGHT,
        &CMD_INPUT_SNOW_HOOK_LINK,
    );
    changed
}

fn render_others_pred(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
    mode: i32,
) -> bool {
    let others_row = next_row(area);
    let mut changed = ext_checkbox(
        ui,
        host,
        st.fast_input_others_id,
        &host.localize("Predict other players"),
        &mut cfg.fast_input_others,
        &others_row,
        ROW_HEIGHT,
        &CMD_FAST_INPUT_OTHERS,
    );
    if cfg.fast_input_others == 0 {
        return changed;
    }

    let sep_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.others_separate_id,
        &host.localize("Separate offset for others"),
        &mut cfg.input_others_separate,
        &sep_row,
        ROW_HEIGHT,
        &CMD_INPUT_OTHERS_SEPARATE,
    );
    if cfg.input_others_separate != 0 {
        let amt_row = next_row(area);
        if mode == INPUT_PRED_TCLIENT {
            if ext_slider(
                ui,
                host,
                &st.others_amount_ms,
                &mut cfg.input_others_amount_ms,
                &amt_row,
                &host.localize("Others offset"),
                1,
                40,
                SCROLLBAR_OPTION_NOCLAMPVALUE,
                "ms",
                &CMD_INPUT_OTHERS_AMOUNT_MS,
            ) {
                cfg.input_others_amount_ms = cfg.input_others_amount_ms.clamp(1, 100);
                changed = true;
            }
        } else if ext_slider(
            ui,
            host,
            &st.others_amount_ticks,
            &mut cfg.input_others_amount_ticks,
            &amt_row,
            &host.localize("Others lookahead (0.01t)"),
            0,
            300,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "",
            &CMD_INPUT_OTHERS_AMOUNT_TICKS,
        ) {
            cfg.input_others_amount_ticks = cfg.input_others_amount_ticks.clamp(0, 1000);
            changed = true;
        }
    }

    let frz_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.others_only_frozen_id,
        &host.localize("Only frozen other players"),
        &mut cfg.input_others_only_frozen,
        &frz_row,
        ROW_HEIGHT,
        &CMD_INPUT_OTHERS_ONLY_FROZEN,
    );

    let smooth_opts = [
        host.localize("Auto"),
        host.localize("Immediate"),
        host.localize("Smoothed"),
    ];
    let s_refs: Vec<&str> = smooth_opts.iter().map(String::as_str).collect();
    let srow = next_row(area);
    let ssel = ext_dropdown(
        ui,
        host,
        &mut st.others_immediate,
        &srow,
        &host.localize("Others smoothing"),
        cfg.input_others_immediate,
        &s_refs,
        &CMD_INPUT_OTHERS_IMMEDIATE,
    );
    if ssel != cfg.input_others_immediate {
        cfg.input_others_immediate = ssel;
        changed = true;
    }
    changed
}

fn count_enhancement_rows(cfg: &ExtentedConfig, sub_tick: i32) -> usize {
    5 + usize::from(sub_tick == 0)
        + usize::from(cfg.snap_tap != 0)
        + if cfg.micro_tap != 0 { 2 } else { 0 }
}

fn render_input_enhancements_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let help = host.localize("Input Debounce preserves taps shorter than one 20ms tick. Snap Tap prioritizes the newest A/D key when both are held. Micro-Tap ensures brief Left/Right taps still walk for 1..5 ticks without interrupting held movement.");
    let mut sub_tick = host.sub_tick_aiming();
    let rows = count_enhancement_rows(cfg, sub_tick);
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Input enhancements"),
        rows,
        SectionBoxOptions {
            help: Some(SectionBoxHelp {
                button: &state.network_input.enhance_help_button,
                text: &help,
            }),
            ..SectionBoxOptions::default()
        },
        host,
    );
    if clipped {
        return false;
    }

    let st = &mut state.network_input;
    let sub_row = next_row(&mut area);
    if ext_checkbox(
        ui,
        host,
        st.sub_tick_aiming_id,
        &host.localize("Sub-tick aiming"),
        &mut sub_tick,
        &sub_row,
        ROW_HEIGHT,
        CMD_SUB_TICK_AIMING,
    ) {
        host.set_sub_tick_aiming(sub_tick);
    }

    let mut changed = false;
    if sub_tick == 0 {
        let hook_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            st.fast_input_repredict_hook_id,
            &host.localize("Repredict on mid-tick hook direction change (may lag)"),
            &mut cfg.fast_input_repredict_hook,
            &hook_row,
            ROW_HEIGHT,
            &CMD_FAST_INPUT_REPREDICT_HOOK,
        );
    }

    let always_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.always_repredict_id,
        &host.localize("Always repredict every frame"),
        &mut cfg.always_repredict,
        &always_row,
        ROW_HEIGHT,
        &CMD_ALWAYS_REPREDICT,
    );

    let deb_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.input_debounce_id,
        &host.localize("Input debounce (catch <1 tick taps)"),
        &mut cfg.input_debounce,
        &deb_row,
        ROW_HEIGHT,
        &CMD_INPUT_DEBOUNCE,
    );

    changed |= render_snap_and_micro_tap(ui, &mut area, st, cfg, host);
    changed
}

fn render_snap_and_micro_tap(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let snap_row = next_row(area);
    let mut changed = ext_checkbox(
        ui,
        host,
        st.snap_tap_id,
        &host.localize("Snap Tap (A/D priority)"),
        &mut cfg.snap_tap,
        &snap_row,
        ROW_HEIGHT,
        &CMD_SNAP_TAP,
    );
    if cfg.snap_tap != 0 {
        let delay_row = next_row(area);
        changed |= ext_slider(
            ui,
            host,
            &st.snap_tap_delay_ms,
            &mut cfg.snap_tap_delay_ms,
            &delay_row,
            &host.localize("Switch delay"),
            0,
            200,
            0,
            "ms",
            &CMD_SNAP_TAP_DELAY_MS,
        );
    }

    let micro_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.micro_tap_id,
        &host.localize("A/D micro-tap (short step)"),
        &mut cfg.micro_tap,
        &micro_row,
        ROW_HEIGHT,
        &CMD_MICRO_TAP,
    );
    if cfg.micro_tap != 0 {
        let conds = [
            host.localize("Always"),
            host.localize("Ground only"),
            host.localize("Air only"),
        ];
        let c_refs: Vec<&str> = conds.iter().map(String::as_str).collect();
        let cond_row = next_row(area);
        let sel = ext_dropdown(
            ui,
            host,
            &mut st.micro_tap_condition,
            &cond_row,
            &host.localize("Condition"),
            cfg.micro_tap_condition,
            &c_refs,
            &CMD_MICRO_TAP_CONDITION,
        );
        if sel != cfg.micro_tap_condition {
            cfg.micro_tap_condition = sel;
            changed = true;
        }
        let ticks_row = next_row(area);
        changed |= ext_slider(
            ui,
            host,
            &st.micro_tap_ticks,
            &mut cfg.micro_tap_ticks,
            &ticks_row,
            &host.localize("Duration (ticks)"),
            1,
            5,
            0,
            "",
            &CMD_MICRO_TAP_TICKS,
        );
    }
    changed
}
