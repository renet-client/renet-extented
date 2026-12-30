//! `Network & Input` subtab: anti-latency, Anti-Ping, and world prediction sections.

use renet_ui::{SCROLLBAR_OPTION_NOCLAMPVALUE, ScrollRegion, UiCtx, UiRect};

use super::network_input::NetworkInputUiState;
use super::widgets::{
    ROW_HEIGHT, SectionBoxOptions, begin_section_box, ext_checkbox, ext_dropdown, ext_slider,
    next_row,
};
use super::{AntiPingUiSettings, ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_ANTIPING_IMPROVED, CMD_ANTIPING_NEGATIVE_BUFFER, CMD_ANTIPING_STABLE_DIRECTION,
    CMD_ANTIPING_UNCERTAINTY_SCALE, CMD_AUTO_MARGIN, CMD_FAST_MAP_DOWNLOAD,
    CMD_FAST_MAP_DOWNLOAD_WINDOW, CMD_PRED_MARGIN_IN_FREEZE, CMD_PRED_MARGIN_IN_FREEZE_AMOUNT,
    CMD_PREDICT_DDNET_TELEPORT, CMD_PREDICT_DEATH_TILES, CMD_PREDICT_GRENADE_GORES_TELE,
    CMD_PREDICT_OTHERS_EFFECTS, CMD_PREDICT_TELE_TO_DEATH, CMD_PREDICT_VANILLA_HAMMER_FIX,
    CMD_REMOVE_ANTI, CMD_REMOVE_ANTI_DELAY_TICKS, CMD_REMOVE_ANTI_TICKS,
    CMD_UNPRED_OTHERS_IN_FREEZE, CommandHint, CommandValueKind,
};
use crate::config::ExtentedConfig;

const CMD_PREDICTION_MARGIN: CommandHint<'static> = CommandHint::new(
    "cl_prediction_margin",
    CommandValueKind::Int {
        min: 1,
        max: 300,
        unit: "ms",
    },
);
const CMD_ANTIPING: CommandHint<'static> = CommandHint::new("cl_antiping", CommandValueKind::Bool);
const CMD_ANTIPING_PLAYERS: CommandHint<'static> = CommandHint::new(
    "cl_antiping_players",
    CommandValueKind::Choice {
        choices: &["Off", "Always", "Interaction only", "Interaction + frozen"],
    },
);
const CMD_ANTIPING_GRENADE: CommandHint<'static> =
    CommandHint::new("cl_antiping_grenade", CommandValueKind::Bool);
const CMD_ANTIPING_WEAPONS: CommandHint<'static> =
    CommandHint::new("cl_antiping_weapons", CommandValueKind::Bool);
const CMD_ANTIPING_GUNFIRE: CommandHint<'static> =
    CommandHint::new("cl_antiping_gunfire", CommandValueKind::Bool);
const CMD_ANTIPING_PREINPUT: CommandHint<'static> =
    CommandHint::new("cl_antiping_preinput", CommandValueKind::Bool);
const CMD_ANTIPING_SMOOTH: CommandHint<'static> =
    CommandHint::new("cl_antiping_smooth", CommandValueKind::Bool);
const CMD_ANTIPING_LIMIT: CommandHint<'static> = CommandHint::new(
    "cl_antiping_limit",
    CommandValueKind::Int {
        min: 0,
        max: 500,
        unit: "ms",
    },
);
const CMD_ANTIPING_PERCENT: CommandHint<'static> = CommandHint::new(
    "cl_antiping_percent",
    CommandValueKind::Int {
        min: 0,
        max: 100,
        unit: "%",
    },
);

fn count_anti_latency_rows(cfg: &ExtentedConfig) -> usize {
    6 + usize::from(cfg.fast_map_download != 0)
        + if cfg.remove_anti != 0 { 2 } else { 0 }
        + usize::from(cfg.pred_margin_in_freeze != 0)
}

pub(super) fn render_anti_latency_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let rows = count_anti_latency_rows(cfg);
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Anti Latency Tools"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let st = &mut state.network_input;
    let margin_row = next_row(&mut area);
    let mut margin = host.prediction_margin();
    if ext_slider(
        ui,
        host,
        &st.prediction_margin,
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

    let mut changed = false;
    let auto_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.auto_margin_id,
        &host.localize("Auto prediction margin"),
        &mut cfg.auto_margin,
        &auto_row,
        ROW_HEIGHT,
        &CMD_AUTO_MARGIN,
    );

    let dl_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.fast_map_download_id,
        &host.localize("Fast map download (0.6)"),
        &mut cfg.fast_map_download,
        &dl_row,
        ROW_HEIGHT,
        &CMD_FAST_MAP_DOWNLOAD,
    );
    if cfg.fast_map_download != 0 {
        let win_row = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            &st.fast_map_download_window,
            &mut cfg.fast_map_download_window,
            &win_row,
            &host.localize("Chunk window"),
            10,
            500,
            0,
            "",
            &CMD_FAST_MAP_DOWNLOAD_WINDOW,
        );
    }

    changed |= render_freeze_latency_controls(ui, &mut area, st, cfg, host);
    changed
}

fn render_freeze_latency_controls(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &NetworkInputUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let remove_row = next_row(area);
    let mut changed = ext_checkbox(
        ui,
        host,
        st.remove_anti_id,
        &host.localize("Remove prediction & antiping in freeze"),
        &mut cfg.remove_anti,
        &remove_row,
        ROW_HEIGHT,
        &CMD_REMOVE_ANTI,
    );
    if cfg.remove_anti != 0 {
        if cfg.remove_anti_delay_ticks < cfg.remove_anti_ticks {
            cfg.remove_anti_delay_ticks = cfg.remove_anti_ticks.max(5);
            changed = true;
        }
        let ticks_row = next_row(area);
        let mut ticks_ms = cfg.remove_anti_ticks * 20;
        if ext_slider(
            ui,
            host,
            &st.remove_anti_ticks,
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
        let delay_row = next_row(area);
        let mut delay_ms = cfg.remove_anti_delay_ticks * 20;
        if ext_slider(
            ui,
            host,
            &st.remove_anti_delay_ticks,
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

    let unpred_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.unpred_others_in_freeze_id,
        &host.localize("Don't predict other players if you are frozen"),
        &mut cfg.unpred_others_in_freeze,
        &unpred_row,
        ROW_HEIGHT,
        &CMD_UNPRED_OTHERS_IN_FREEZE,
    );

    let freeze_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        st.pred_margin_in_freeze_id,
        &host.localize("Adjust prediction margin while frozen"),
        &mut cfg.pred_margin_in_freeze,
        &freeze_row,
        ROW_HEIGHT,
        &CMD_PRED_MARGIN_IN_FREEZE,
    );
    if cfg.pred_margin_in_freeze != 0 {
        let amt_row = next_row(area);
        if ext_slider(
            ui,
            host,
            &st.pred_margin_in_freeze_amount,
            &mut cfg.pred_margin_in_freeze_amount,
            &amt_row,
            &host.localize("Frozen margin"),
            0,
            100,
            SCROLLBAR_OPTION_NOCLAMPVALUE,
            "ms",
            &CMD_PRED_MARGIN_IN_FREEZE_AMOUNT,
        ) {
            cfg.pred_margin_in_freeze_amount = cfg.pred_margin_in_freeze_amount.clamp(0, 2000);
            changed = true;
        }
    }
    changed
}

fn count_antiping_rows(cfg: &ExtentedConfig, ap: &AntiPingUiSettings) -> usize {
    2 + if ap.antiping != 0 { 8 } else { 0 } + if cfg.antiping_improved != 0 { 3 } else { 0 }
}

pub(super) fn render_antiping_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let mut ap = host.antiping_settings();
    let rows = count_antiping_rows(cfg, &ap);
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Anti Ping Smoothing"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let st = &mut state.network_input;
    let enable_row = next_row(&mut area);
    let mut ap_changed = ext_checkbox(
        ui,
        host,
        st.antiping_id,
        &host.localize("Enable Anti-Ping"),
        &mut ap.antiping,
        &enable_row,
        ROW_HEIGHT,
        CMD_ANTIPING,
    );
    if ap.antiping != 0 {
        ap_changed |= render_antiping_core_options(ui, &mut area, st, &mut ap, host);
    }
    if ap_changed {
        host.set_antiping_settings(ap);
    }

    let mut changed = false;
    let imp_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        st.antiping_improved_id,
        &host.localize("Use new smoothing algorithm"),
        &mut cfg.antiping_improved,
        &imp_row,
        ROW_HEIGHT,
        &CMD_ANTIPING_IMPROVED,
    );
    if cfg.antiping_improved != 0 {
        let stable_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            st.antiping_stable_direction_id,
            &host.localize("Optimistic prediction in stable direction"),
            &mut cfg.antiping_stable_direction,
            &stable_row,
            ROW_HEIGHT,
            &CMD_ANTIPING_STABLE_DIRECTION,
        );
        let neg_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            st.antiping_negative_buffer_id,
            &host.localize("Remember instability for longer"),
            &mut cfg.antiping_negative_buffer,
            &neg_row,
            ROW_HEIGHT,
            &CMD_ANTIPING_NEGATIVE_BUFFER,
        );
        let scale_row = next_row(&mut area);
        if ext_slider(
            ui,
            host,
            &st.antiping_uncertainty_scale,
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
    }
    changed
}

fn render_antiping_core_options(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    st: &mut NetworkInputUiState,
    ap: &mut AntiPingUiSettings,
    host: &dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;
    let modes = [
        host.localize("Off"),
        host.localize("Always"),
        host.localize("Interaction only"),
        host.localize("Interaction + frozen"),
    ];
    let refs: Vec<&str> = modes.iter().map(String::as_str).collect();
    let p_row = next_row(area);
    let psel = ext_dropdown(
        ui,
        host,
        &mut st.antiping_players,
        &p_row,
        &host.localize("Other players"),
        ap.players,
        &refs,
        CMD_ANTIPING_PLAYERS,
    );
    if psel != ap.players {
        ap.players = psel;
        changed = true;
    }

    let checks = [
        (st.antiping_grenade_id, "Predict grenades", &mut ap.grenade, CMD_ANTIPING_GRENADE),
        (st.antiping_weapons_id, "Predict weapons", &mut ap.weapons, CMD_ANTIPING_WEAPONS),
        (st.antiping_gunfire_id, "Predict gunfire", &mut ap.gunfire, CMD_ANTIPING_GUNFIRE),
        (st.antiping_preinput_id, "Use pre-inputs", &mut ap.preinput, CMD_ANTIPING_PREINPUT),
        (st.antiping_smooth_id, "Smooth other players", &mut ap.smooth, CMD_ANTIPING_SMOOTH),
    ];
    for (id, label, val, cmd) in checks {
        let row = next_row(area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }

    let lim_row = next_row(area);
    changed |= ext_slider(
        ui,
        host,
        &st.antiping_limit,
        &mut ap.limit,
        &lim_row,
        &host.localize("Anti-Ping limit"),
        0,
        500,
        0,
        "ms",
        CMD_ANTIPING_LIMIT,
    );
    let pct_row = next_row(area);
    changed |= ext_slider(
        ui,
        host,
        &st.antiping_percent,
        &mut ap.percent,
        &pct_row,
        &host.localize("Anti-Ping percent"),
        0,
        100,
        0,
        "%",
        CMD_ANTIPING_PERCENT,
    );
    changed
}

pub(super) fn render_world_prediction_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("World & Effects Prediction"),
        6,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let st = &state.network_input;
    let items = [
        (
            st.predict_ddnet_teleport_id,
            "Predict DDNet teleports",
            &mut cfg.predict_ddnet_teleport,
            &CMD_PREDICT_DDNET_TELEPORT,
        ),
        (
            st.predict_death_tiles_id,
            "Predict death tiles",
            &mut cfg.predict_death_tiles,
            &CMD_PREDICT_DEATH_TILES,
        ),
        (
            st.predict_tele_to_death_id,
            "Predict teleports to death",
            &mut cfg.predict_tele_to_death,
            &CMD_PREDICT_TELE_TO_DEATH,
        ),
        (
            st.predict_others_effects_id,
            "Predict others death effects",
            &mut cfg.predict_others_effects,
            &CMD_PREDICT_OTHERS_EFFECTS,
        ),
        (
            st.predict_grenade_gores_tele_id,
            "Predict Gores grenade teleport",
            &mut cfg.predict_grenade_gores_tele,
            &CMD_PREDICT_GRENADE_GORES_TELE,
        ),
        (
            st.predict_vanilla_hammer_fix_id,
            "Vanilla hammer wall fix",
            &mut cfg.predict_vanilla_hammer_fix,
            &CMD_PREDICT_VANILLA_HAMMER_FIX,
        ),
    ];

    let mut changed = false;
    for (id, label, val, cmd) in items {
        let row = next_row(&mut area);
        changed |= ext_checkbox(ui, host, id, &host.localize(label), val, &row, ROW_HEIGHT, cmd);
    }
    changed
}
