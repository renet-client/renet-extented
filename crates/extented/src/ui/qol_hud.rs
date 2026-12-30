//! `QoL` settings sections for `Tee hitboxes`, `Screen center`, and `On-screen binds`.

use renet_ui::{ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, ExtToggleSelectorState, ROW_HEIGHT,
    SectionBoxOptions, ToggleSelectorLayout, begin_section_box, ext_checkbox, ext_color_picker,
    ext_dropdown, ext_slider, ext_toggle_selector, next_row,
};
use crate::commands::{
    CMD_BIND_FEED, CMD_BIND_FEED_SHOW_KEYS, CMD_BIND_FEED_SIZE, CMD_BIND_FEED_X, CMD_BIND_FEED_Y,
    CMD_SCREEN_CENTER, CMD_SCREEN_CENTER_ALPHA, CMD_SCREEN_CENTER_COLOR, CMD_SCREEN_CENTER_MODE,
    CMD_SCREEN_CENTER_WIDTH, CMD_TEE_HITBOXES, CMD_TEE_HITBOXES_ALPHA, CMD_TEE_HITBOXES_COLLISION,
    CMD_TEE_HITBOXES_FREEZE, CMD_TEE_HITBOXES_HIDE_TEE, CMD_TEE_HITBOXES_HOOK,
    CMD_TEE_HITBOXES_SOLID, CMD_TEE_HITBOXES_TARGET,
};
use crate::config::ExtentedConfig;
use crate::features::{DEFAULT_SCREEN_CENTER_COLOR, unpack_hsla_color};

/// Persistent widget states for `Tee hitboxes`, `Screen center`, and `On-screen binds`.
pub(super) struct QolHudUiState {
    pub hitboxes_id: UiId,
    pub hitboxes_target: ExtToggleSelectorState,
    pub hitboxes_hide_tee_id: UiId,
    pub hitboxes_freeze_id: UiId,
    pub hitboxes_solid_id: UiId,
    pub hitboxes_collision_id: UiId,
    pub hitboxes_hook_id: UiId,
    pub hitboxes_alpha: ExtSliderState,
    pub screen_center_id: UiId,
    pub screen_center_mode: ExtDropDownState,
    pub screen_center_color: ExtColorPickerState,
    pub screen_center_width: ExtSliderState,
    pub screen_center_alpha: ExtSliderState,
    pub bind_feed_id: UiId,
    pub bind_feed_show_keys_id: UiId,
    pub bind_feed_x: ExtSliderState,
    pub bind_feed_y: ExtSliderState,
    pub bind_feed_size: ExtSliderState,
}

impl Default for QolHudUiState {
    fn default() -> Self {
        Self {
            hitboxes_id: UiId::new_unique(),
            hitboxes_target: ExtToggleSelectorState::default(),
            hitboxes_hide_tee_id: UiId::new_unique(),
            hitboxes_freeze_id: UiId::new_unique(),
            hitboxes_solid_id: UiId::new_unique(),
            hitboxes_collision_id: UiId::new_unique(),
            hitboxes_hook_id: UiId::new_unique(),
            hitboxes_alpha: ExtSliderState::default(),
            screen_center_id: UiId::new_unique(),
            screen_center_mode: ExtDropDownState::default(),
            screen_center_color: ExtColorPickerState::default(),
            screen_center_width: ExtSliderState::default(),
            screen_center_alpha: ExtSliderState::default(),
            bind_feed_id: UiId::new_unique(),
            bind_feed_show_keys_id: UiId::new_unique(),
            bind_feed_x: ExtSliderState::default(),
            bind_feed_y: ExtSliderState::default(),
            bind_feed_size: ExtSliderState::default(),
        }
    }
}

pub(super) fn render_tee_hitboxes_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut QolHudUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.tee_hitboxes != 0;
    let rows = if enabled { 8 } else { 1 };
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Tee hitboxes"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let r1 = next_row(&mut area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.hitboxes_id,
        &host.localize("Enable"),
        &mut cfg.tee_hitboxes,
        &r1,
        ROW_HEIGHT,
        &CMD_TEE_HITBOXES,
    );
    if !enabled {
        return changed;
    }

    let r2 = next_row(&mut area);
    let own = host.localize("Own");
    let all = host.localize("All");
    changed |= ext_toggle_selector(
        ui,
        host,
        &mut state.hitboxes_target,
        &r2,
        &host.localize("Show for"),
        &mut cfg.tee_hitboxes_target,
        [own.as_str(), all.as_str()],
        ToggleSelectorLayout::default(),
        &CMD_TEE_HITBOXES_TARGET,
    );

    for (id, val, label, cmd) in [
        (
            state.hitboxes_hide_tee_id,
            &mut cfg.tee_hitboxes_hide_tee,
            "Hide tee",
            &CMD_TEE_HITBOXES_HIDE_TEE,
        ),
        (
            state.hitboxes_freeze_id,
            &mut cfg.tee_hitboxes_freeze,
            "Freeze hitbox",
            &CMD_TEE_HITBOXES_FREEZE,
        ),
        (
            state.hitboxes_solid_id,
            &mut cfg.tee_hitboxes_solid,
            "Solid hitbox (28x28)",
            &CMD_TEE_HITBOXES_SOLID,
        ),
        (
            state.hitboxes_collision_id,
            &mut cfg.tee_hitboxes_collision,
            "Collision circle",
            &CMD_TEE_HITBOXES_COLLISION,
        ),
        (
            state.hitboxes_hook_id,
            &mut cfg.tee_hitboxes_hook,
            "Hook hitbox",
            &CMD_TEE_HITBOXES_HOOK,
        ),
    ] {
        let r = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            id,
            &host.localize(label),
            val,
            &r,
            ROW_HEIGHT,
            cmd,
        );
    }

    let r_alpha = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.hitboxes_alpha,
        &mut cfg.tee_hitboxes_alpha,
        &r_alpha,
        &host.localize("Opacity"),
        10,
        100,
        0,
        "%",
        &CMD_TEE_HITBOXES_ALPHA,
    );
    changed
}

pub(super) fn render_screen_center_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut QolHudUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.screen_center != 0;
    let rows = if enabled { 5 } else { 1 };
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Screen center"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let r1 = next_row(&mut area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.screen_center_id,
        &host.localize("Enable"),
        &mut cfg.screen_center,
        &r1,
        ROW_HEIGHT,
        &CMD_SCREEN_CENTER,
    );
    if !enabled {
        return changed;
    }

    let r2 = next_row(&mut area);
    let modes = [
        host.localize("Relative to screen"),
        host.localize("Relative to game"),
    ];
    let mode_refs: Vec<&str> = modes.iter().map(String::as_str).collect();
    let cur_mode = cfg.screen_center_mode.clamp(0, 1);
    let next_mode = ext_dropdown(
        ui,
        host,
        &mut state.screen_center_mode,
        &r2,
        &host.localize("Mode"),
        cur_mode,
        &mode_refs,
        &CMD_SCREEN_CENTER_MODE,
    );
    if next_mode != cur_mode {
        cfg.screen_center_mode = next_mode.clamp(0, 1);
        changed = true;
    }

    let r3 = next_row(&mut area);
    let color_lbl = host.localize("Color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.screen_center_color,
        &r3,
        &color_lbl,
        &mut cfg.screen_center_color,
        unpack_hsla_color(DEFAULT_SCREEN_CENTER_COLOR, 1.0),
        &CMD_SCREEN_CENTER_COLOR,
    );

    let r4 = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.screen_center_width,
        &mut cfg.screen_center_width,
        &r4,
        &host.localize("Thickness"),
        1,
        20,
        0,
        "",
        &CMD_SCREEN_CENTER_WIDTH,
    );

    let r5 = next_row(&mut area);
    changed |= ext_slider(
        ui,
        host,
        &state.screen_center_alpha,
        &mut cfg.screen_center_alpha,
        &r5,
        &host.localize("Opacity"),
        5,
        100,
        0,
        "%",
        &CMD_SCREEN_CENTER_ALPHA,
    );
    changed
}

pub(super) fn render_bind_feed_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut QolHudUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.bind_feed != 0;
    let rows = if enabled { 5 } else { 1 };
    let (mut area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("On-screen binds"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let r1 = next_row(&mut area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.bind_feed_id,
        &host.localize("Enable"),
        &mut cfg.bind_feed,
        &r1,
        ROW_HEIGHT,
        &CMD_BIND_FEED,
    );
    if !enabled {
        return changed;
    }

    let r2 = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.bind_feed_show_keys_id,
        &host.localize("Show pressed keys"),
        &mut cfg.bind_feed_show_keys,
        &r2,
        ROW_HEIGHT,
        &CMD_BIND_FEED_SHOW_KEYS,
    );

    for (slider, val, label, min, max, unit, cmd) in [
        (
            &state.bind_feed_x,
            &mut cfg.bind_feed_x,
            "Horizontal position",
            0,
            100,
            "%",
            &CMD_BIND_FEED_X,
        ),
        (
            &state.bind_feed_y,
            &mut cfg.bind_feed_y,
            "Vertical position",
            0,
            100,
            "%",
            &CMD_BIND_FEED_Y,
        ),
        (
            &state.bind_feed_size,
            &mut cfg.bind_feed_size,
            "Text size",
            3,
            12,
            "",
            &CMD_BIND_FEED_SIZE,
        ),
    ] {
        let r = next_row(&mut area);
        changed |= ext_slider(
            ui,
            host,
            slider,
            val,
            &r,
            &host.localize(label),
            min,
            max,
            0,
            unit,
            cmd,
        );
    }
    changed
}
