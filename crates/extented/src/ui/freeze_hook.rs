//! `Visuals` UI controls for frozen hammer hold, frozen skin filter, hook wheel, and freeze timer.

use renet_ui::{ScrollRegion, UiCtx, UiId, UiRect};

use super::ExtentedUiHost;
use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, ExtToggleSelectorState, ROW_HEIGHT,
    SectionBoxOptions, ToggleSelectorLayout, begin_section_box, ext_checkbox, ext_color_picker,
    ext_dropdown, ext_slider, ext_toggle_selector, next_row,
};
use crate::commands::{
    CMD_FREEZE_TIMER, CMD_FREEZE_TIMER_COLORIZE, CMD_FREEZE_TIMER_DANGER_COLOR,
    CMD_FREEZE_TIMER_GREEN_TILES, CMD_FREEZE_TIMER_ORANGE_TILES, CMD_FREEZE_TIMER_SAFE_COLOR,
    CMD_FREEZE_TIMER_SAFE_SURFACE, CMD_FREEZE_TIMER_SIZE, CMD_FREEZE_TIMER_WARN_COLOR,
    CMD_FROZEN_HAMMER_ALPHA, CMD_FROZEN_HAMMER_ICON, CMD_FROZEN_HAMMER_SCOPE,
    CMD_FROZEN_HAMMER_SIZE, CMD_FROZEN_KEEP_SKIN, CMD_FROZEN_SHOW_WEAPON, CMD_FROZEN_SKIN_COLOR,
    CMD_FROZEN_SKIN_FEET,
    CMD_FROZEN_SKIN_FILTER, CMD_FROZEN_SKIN_INTENSITY, CMD_HOOK_WHEEL, CMD_HOOK_WHEEL_COLOR,
    CMD_HOOK_WHEEL_EFFECTS, CMD_HOOK_WHEEL_ENDLESS_STYLE, CMD_HOOK_WHEEL_OTHERS,
    CMD_HOOK_WHEEL_SIZE, CMD_HOOK_WHEEL_SMOOTH, CMD_HOOK_WHEEL_SMOOTHNESS,
    CMD_HOOK_WHEEL_URGENT_COLOR, CMD_HOOK_WHEEL_WARNING_COLOR,
};
use crate::config::{
    DEFAULT_FREEZE_TIMER_DANGER_COLOR, DEFAULT_FREEZE_TIMER_SAFE_COLOR,
    DEFAULT_FREEZE_TIMER_WARN_COLOR, DEFAULT_FROZEN_SKIN_COLOR, DEFAULT_HOOK_WHEEL_COLOR,
    DEFAULT_HOOK_WHEEL_URGENT_COLOR, DEFAULT_HOOK_WHEEL_WARNING_COLOR, ExtentedConfig,
};
use crate::features::{
    FROZEN_FILTER_ICE, FROZEN_FILTER_OFF, FROZEN_FILTER_PULSE, unpack_hsla_color,
};

/// Persistent UI state for frozen visuals, hook wheel, and freeze timer sections.
pub(crate) struct FreezeHookUiState {
    pub frozen_keep_skin_id: UiId,
    pub frozen_show_weapon_id: UiId,
    pub frozen_skin_filter: ExtDropDownState,
    pub frozen_skin_intensity: ExtSliderState,
    pub frozen_skin_color: ExtColorPickerState,
    pub frozen_skin_feet_id: UiId,
    pub frozen_hammer_icon_id: UiId,
    pub frozen_hammer_scope: ExtDropDownState,
    pub frozen_hammer_size: ExtSliderState,
    pub frozen_hammer_alpha: ExtSliderState,

    pub hook_wheel_id: UiId,
    pub hook_wheel_others_id: UiId,
    pub hook_wheel_smooth_id: UiId,
    pub hook_wheel_smoothness: ExtSliderState,
    pub hook_wheel_effects_id: UiId,
    pub hook_wheel_endless_style: ExtToggleSelectorState,
    pub hook_wheel_size: ExtSliderState,
    pub hook_wheel_color: ExtColorPickerState,
    pub hook_wheel_warning_color: ExtColorPickerState,
    pub hook_wheel_urgent_color: ExtColorPickerState,

    pub freeze_timer_id: UiId,
    pub freeze_timer_size: ExtSliderState,
    pub freeze_timer_colorize_id: UiId,
    pub freeze_timer_green_tiles: ExtSliderState,
    pub freeze_timer_orange_tiles: ExtSliderState,
    pub freeze_timer_safe_surface_id: UiId,
    pub freeze_timer_safe_color: ExtColorPickerState,
    pub freeze_timer_warn_color: ExtColorPickerState,
    pub freeze_timer_danger_color: ExtColorPickerState,
}

impl Default for FreezeHookUiState {
    fn default() -> Self {
        Self {
            frozen_keep_skin_id: UiId::new_unique(),
            frozen_show_weapon_id: UiId::new_unique(),
            frozen_skin_filter: ExtDropDownState::default(),
            frozen_skin_intensity: ExtSliderState::default(),
            frozen_skin_color: ExtColorPickerState::default(),
            frozen_skin_feet_id: UiId::new_unique(),
            frozen_hammer_icon_id: UiId::new_unique(),
            frozen_hammer_scope: ExtDropDownState::default(),
            frozen_hammer_size: ExtSliderState::default(),
            frozen_hammer_alpha: ExtSliderState::default(),

            hook_wheel_id: UiId::new_unique(),
            hook_wheel_others_id: UiId::new_unique(),
            hook_wheel_smooth_id: UiId::new_unique(),
            hook_wheel_smoothness: ExtSliderState::default(),
            hook_wheel_effects_id: UiId::new_unique(),
            hook_wheel_endless_style: ExtToggleSelectorState::default(),
            hook_wheel_size: ExtSliderState::default(),
            hook_wheel_color: ExtColorPickerState::default(),
            hook_wheel_warning_color: ExtColorPickerState::default(),
            hook_wheel_urgent_color: ExtColorPickerState::default(),

            freeze_timer_id: UiId::new_unique(),
            freeze_timer_size: ExtSliderState::default(),
            freeze_timer_colorize_id: UiId::new_unique(),
            freeze_timer_green_tiles: ExtSliderState::default(),
            freeze_timer_orange_tiles: ExtSliderState::default(),
            freeze_timer_safe_surface_id: UiId::new_unique(),
            freeze_timer_safe_color: ExtColorPickerState::default(),
            freeze_timer_warn_color: ExtColorPickerState::default(),
            freeze_timer_danger_color: ExtColorPickerState::default(),
        }
    }
}

pub(super) fn tee_hammer_extra_rows(cfg: &ExtentedConfig) -> usize {
    let skin_rows = if cfg.frozen_keep_skin != 0 {
        let mut r = 3; // Keep skin + Show selected weapon + Filter
        if cfg.frozen_skin_filter != FROZEN_FILTER_OFF {
            r += 2; // Intensity + Tint feet
        }
        if cfg.frozen_skin_filter == FROZEN_FILTER_ICE
            || cfg.frozen_skin_filter == FROZEN_FILTER_PULSE
        {
            r += 1; // Skin tint color
        }
        r
    } else {
        1
    };
    let hammer_rows = if cfg.frozen_hammer_icon != 0 { 4 } else { 1 };
    skin_rows + hammer_rows
}

pub(super) fn render_tee_frozen_controls(
    ui: &mut UiCtx<'_>,
    box_area: &mut UiRect,
    state: &mut FreezeHookUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;

    let keep_row = next_row(box_area);
    if ext_checkbox(
        ui,
        host,
        state.frozen_keep_skin_id,
        &host.localize("Keep skin when frozen"),
        &mut cfg.frozen_keep_skin,
        &keep_row,
        ROW_HEIGHT,
        &CMD_FROZEN_KEEP_SKIN,
    ) {
        changed = true;
    }

    if cfg.frozen_keep_skin != 0 {
        let weapon_row = next_row(box_area);
        changed |= ext_checkbox(
            ui,
            host,
            state.frozen_show_weapon_id,
            &host.localize("Show selected weapon"),
            &mut cfg.frozen_show_weapon,
            &weapon_row,
            ROW_HEIGHT,
            &CMD_FROZEN_SHOW_WEAPON,
        );

        let filter_labels = [
            host.localize("Off"),
            host.localize("Darken"),
            host.localize("Ice tint"),
            host.localize("Desaturate"),
            host.localize("Pulse"),
        ];
        let filter_refs: Vec<&str> = filter_labels.iter().map(String::as_str).collect();
        let filter_row = next_row(box_area);
        let cur = cfg.frozen_skin_filter.clamp(0, 4);
        let next = ext_dropdown(
            ui,
            host,
            &mut state.frozen_skin_filter,
            &filter_row,
            &host.localize("Frozen skin filter"),
            cur,
            &filter_refs,
            &CMD_FROZEN_SKIN_FILTER,
        );
        if next != cur {
            cfg.frozen_skin_filter = next.clamp(0, 4);
            changed = true;
        }

        if cfg.frozen_skin_filter != FROZEN_FILTER_OFF {
            let intensity_row = next_row(box_area);
            changed |= ext_slider(
                ui,
                host,
                &state.frozen_skin_intensity,
                &mut cfg.frozen_skin_intensity,
                &intensity_row,
                &host.localize("Filter intensity"),
                0,
                100,
                0,
                "%",
                &CMD_FROZEN_SKIN_INTENSITY,
            );
            if cfg.frozen_skin_filter == FROZEN_FILTER_ICE
                || cfg.frozen_skin_filter == FROZEN_FILTER_PULSE
            {
                let color_row = next_row(box_area);
                let lbl = host.localize("Frozen skin tint");
                changed |= ext_color_picker(
                    ui,
                    host,
                    &state.frozen_skin_color,
                    &color_row,
                    &lbl,
                    &mut cfg.frozen_skin_color,
                    unpack_hsla_color(DEFAULT_FROZEN_SKIN_COLOR, 1.0),
                    &CMD_FROZEN_SKIN_COLOR,
                );
            }
            let feet_row = next_row(box_area);
            changed |= ext_checkbox(
                ui,
                host,
                state.frozen_skin_feet_id,
                &host.localize("Tint frozen feet"),
                &mut cfg.frozen_skin_feet,
                &feet_row,
                ROW_HEIGHT,
                &CMD_FROZEN_SKIN_FEET,
            );
        }
    }

    let hammer_row = next_row(box_area);
    if ext_checkbox(
        ui,
        host,
        state.frozen_hammer_icon_id,
        &host.localize("Frozen hammer hold icon"),
        &mut cfg.frozen_hammer_icon,
        &hammer_row,
        ROW_HEIGHT,
        &CMD_FROZEN_HAMMER_ICON,
    ) {
        changed = true;
    }

    if cfg.frozen_hammer_icon != 0 {
        let scope_labels = [
            host.localize("All"),
            host.localize("Teammates"),
            host.localize("Own"),
        ];
        let scope_refs: Vec<&str> = scope_labels.iter().map(String::as_str).collect();
        let scope_row = next_row(box_area);
        let cur = cfg.frozen_hammer_scope.clamp(0, 2);
        let next = ext_dropdown(
            ui,
            host,
            &mut state.frozen_hammer_scope,
            &scope_row,
            &host.localize("Frozen hammer scope"),
            cur,
            &scope_refs,
            &CMD_FROZEN_HAMMER_SCOPE,
        );
        if next != cur {
            cfg.frozen_hammer_scope = next.clamp(0, 2);
            changed = true;
        }

        let size_row = next_row(box_area);
        changed |= ext_slider(
            ui,
            host,
            &state.frozen_hammer_size,
            &mut cfg.frozen_hammer_size,
            &size_row,
            &host.localize("Frozen hammer size"),
            40,
            150,
            0,
            "%",
            &CMD_FROZEN_HAMMER_SIZE,
        );

        let alpha_row = next_row(box_area);
        changed |= ext_slider(
            ui,
            host,
            &state.frozen_hammer_alpha,
            &mut cfg.frozen_hammer_alpha,
            &alpha_row,
            &host.localize("Frozen hammer alpha"),
            20,
            100,
            0,
            "%",
            &CMD_FROZEN_HAMMER_ALPHA,
        );
    }

    changed
}

pub(super) fn render_hook_wheel_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut FreezeHookUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.hook_wheel != 0;
    let rows = if enabled {
        if cfg.hook_wheel_smooth != 0 { 10 } else { 9 }
    } else {
        1
    };
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Hook wheel"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let enable_row = next_row(&mut box_area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.hook_wheel_id,
        &host.localize("Show hook countdown wheel"),
        &mut cfg.hook_wheel,
        &enable_row,
        ROW_HEIGHT,
        &CMD_HOOK_WHEEL,
    );
    if !enabled {
        return changed;
    }

    let others_row = next_row(&mut box_area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_wheel_others_id,
        &host.localize("Show for other players"),
        &mut cfg.hook_wheel_others,
        &others_row,
        ROW_HEIGHT,
        &CMD_HOOK_WHEEL_OTHERS,
    );

    let smooth_row = next_row(&mut box_area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_wheel_smooth_id,
        &host.localize("Smooth position animation"),
        &mut cfg.hook_wheel_smooth,
        &smooth_row,
        ROW_HEIGHT,
        &CMD_HOOK_WHEEL_SMOOTH,
    );

    if cfg.hook_wheel_smooth != 0 {
        let smoothness_row = next_row(&mut box_area);
        changed |= ext_slider(
            ui,
            host,
            &state.hook_wheel_smoothness,
            &mut cfg.hook_wheel_smoothness,
            &smoothness_row,
            &host.localize("Smoothness"),
            10,
            95,
            0,
            "%",
            &CMD_HOOK_WHEEL_SMOOTHNESS,
        );
    }

    let effects_row = next_row(&mut box_area);
    changed |= ext_checkbox(
        ui,
        host,
        state.hook_wheel_effects_id,
        &host.localize("Wheel glow and pulse effects"),
        &mut cfg.hook_wheel_effects,
        &effects_row,
        ROW_HEIGHT,
        &CMD_HOOK_WHEEL_EFFECTS,
    );

    let endless_row = next_row(&mut box_area);
    let endless_opts = [host.localize("Infinity"), host.localize("Rainbow ring")];
    changed |= ext_toggle_selector(
        ui,
        host,
        &mut state.hook_wheel_endless_style,
        &endless_row,
        &host.localize("Endless hook style"),
        &mut cfg.hook_wheel_endless_style,
        [endless_opts[0].as_str(), endless_opts[1].as_str()],
        ToggleSelectorLayout::default(),
        &CMD_HOOK_WHEEL_ENDLESS_STYLE,
    );

    let size_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.hook_wheel_size,
        &mut cfg.hook_wheel_size,
        &size_row,
        &host.localize("Wheel size"),
        50,
        200,
        0,
        "%",
        &CMD_HOOK_WHEEL_SIZE,
    );

    let c1_row = next_row(&mut box_area);
    let c1_lbl = host.localize("Base color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.hook_wheel_color,
        &c1_row,
        &c1_lbl,
        &mut cfg.hook_wheel_color,
        unpack_hsla_color(DEFAULT_HOOK_WHEEL_COLOR, 1.0),
        &CMD_HOOK_WHEEL_COLOR,
    );

    let c2_row = next_row(&mut box_area);
    let c2_lbl = host.localize("Warning color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.hook_wheel_warning_color,
        &c2_row,
        &c2_lbl,
        &mut cfg.hook_wheel_warning_color,
        unpack_hsla_color(DEFAULT_HOOK_WHEEL_WARNING_COLOR, 1.0),
        &CMD_HOOK_WHEEL_WARNING_COLOR,
    );

    let c3_row = next_row(&mut box_area);
    let c3_lbl = host.localize("Urgent color");
    changed |= ext_color_picker(
        ui,
        host,
        &state.hook_wheel_urgent_color,
        &c3_row,
        &c3_lbl,
        &mut cfg.hook_wheel_urgent_color,
        unpack_hsla_color(DEFAULT_HOOK_WHEEL_URGENT_COLOR, 1.0),
        &CMD_HOOK_WHEEL_URGENT_COLOR,
    );

    changed
}

pub(super) fn render_freeze_timer_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut FreezeHookUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let enabled = cfg.freeze_timer != 0;
    let rows = if enabled {
        if cfg.freeze_timer_colorize != 0 { 9 } else { 3 }
    } else {
        1
    };
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Freeze timer"),
        rows,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let enable_row = next_row(&mut box_area);
    let mut changed = ext_checkbox(
        ui,
        host,
        state.freeze_timer_id,
        &host.localize("Show freeze timer (0.00)"),
        &mut cfg.freeze_timer,
        &enable_row,
        ROW_HEIGHT,
        &CMD_FREEZE_TIMER,
    );
    if !enabled {
        return changed;
    }

    let size_row = next_row(&mut box_area);
    changed |= ext_slider(
        ui,
        host,
        &state.freeze_timer_size,
        &mut cfg.freeze_timer_size,
        &size_row,
        &host.localize("Timer font size"),
        7,
        22,
        0,
        "px",
        &CMD_FREEZE_TIMER_SIZE,
    );

    let colorize_row = next_row(&mut box_area);
    changed |= ext_checkbox(
        ui,
        host,
        state.freeze_timer_colorize_id,
        &host.localize("Colorize by landing safety"),
        &mut cfg.freeze_timer_colorize,
        &colorize_row,
        ROW_HEIGHT,
        &CMD_FREEZE_TIMER_COLORIZE,
    );

    if cfg.freeze_timer_colorize != 0 {
        let green_row = next_row(&mut box_area);
        changed |= ext_slider(
            ui,
            host,
            &state.freeze_timer_green_tiles,
            &mut cfg.freeze_timer_green_tiles,
            &green_row,
            &host.localize("Safe height (tiles)"),
            1,
            10,
            0,
            "",
            &CMD_FREEZE_TIMER_GREEN_TILES,
        );

        let orange_row = next_row(&mut box_area);
        changed |= ext_slider(
            ui,
            host,
            &state.freeze_timer_orange_tiles,
            &mut cfg.freeze_timer_orange_tiles,
            &orange_row,
            &host.localize("Warning height (tiles)"),
            0,
            5,
            0,
            "",
            &CMD_FREEZE_TIMER_ORANGE_TILES,
        );

        let surface_row = next_row(&mut box_area);
        changed |= ext_checkbox(
            ui,
            host,
            state.freeze_timer_safe_surface_id,
            &host.localize("Green over safe surface"),
            &mut cfg.freeze_timer_safe_surface,
            &surface_row,
            ROW_HEIGHT,
            &CMD_FREEZE_TIMER_SAFE_SURFACE,
        );

        let safe_row = next_row(&mut box_area);
        let safe_lbl = host.localize("Safe color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.freeze_timer_safe_color,
            &safe_row,
            &safe_lbl,
            &mut cfg.freeze_timer_safe_color,
            unpack_hsla_color(DEFAULT_FREEZE_TIMER_SAFE_COLOR, 1.0),
            &CMD_FREEZE_TIMER_SAFE_COLOR,
        );

        let warn_row = next_row(&mut box_area);
        let warn_lbl = host.localize("Warning color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.freeze_timer_warn_color,
            &warn_row,
            &warn_lbl,
            &mut cfg.freeze_timer_warn_color,
            unpack_hsla_color(DEFAULT_FREEZE_TIMER_WARN_COLOR, 1.0),
            &CMD_FREEZE_TIMER_WARN_COLOR,
        );

        let danger_row = next_row(&mut box_area);
        let danger_lbl = host.localize("Danger color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.freeze_timer_danger_color,
            &danger_row,
            &danger_lbl,
            &mut cfg.freeze_timer_danger_color,
            unpack_hsla_color(DEFAULT_FREEZE_TIMER_DANGER_COLOR, 1.0),
            &CMD_FREEZE_TIMER_DANGER_COLOR,
        );
    }

    changed
}
