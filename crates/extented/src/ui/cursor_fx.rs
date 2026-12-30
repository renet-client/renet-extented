//! Visuals subtab sections for Game cursor FX and Menu cursor FX.

use renet_graphics::{ColorRgba, Corners, LineItem};
use renet_text::{TEXTALIGN_MC, TEXTALIGN_ML};
use renet_ui::{
    BUTTONFLAG_LEFT, BUTTONFLAG_NONE, ButtonContainer, LabelProperties, ScrollRegion, UiCtx, UiId,
    UiRect,
};

use super::ExtentedUiHost;
use super::widgets::{
    ExtColorPickerState, ExtDropDownState, ExtSliderState, OPENGL_CURSOR_LEGACY_WARNING,
    ROW_HEIGHT, begin_opengl_warn_section_box_with, ext_checkbox, ext_color_picker, ext_dropdown,
    ext_slider, next_row, next_rows,
};
use crate::commands::{
    CMD_CURSOR_CENTER_X, CMD_CURSOR_CENTER_Y, CMD_CURSOR_CLICK_ALPHA, CMD_CURSOR_CLICK_COLOR,
    CMD_CURSOR_CLICK_COLOR_MODE, CMD_CURSOR_CLICK_DURATION_MS, CMD_CURSOR_CLICK_FX,
    CMD_CURSOR_CLICK_SIZE, CMD_CURSOR_CLICK_STYLE, CMD_CURSOR_FX_LEGACY_FX, CMD_CURSOR_TRAIL,
    CMD_CURSOR_TRAIL_ALPHA, CMD_CURSOR_TRAIL_COLOR, CMD_CURSOR_TRAIL_COLOR_MODE,
    CMD_CURSOR_TRAIL_FADE, CMD_CURSOR_TRAIL_HELIX_COUNT, CMD_CURSOR_TRAIL_LENGTH,
    CMD_CURSOR_TRAIL_SPARKLE_DENSITY, CMD_CURSOR_TRAIL_SPARKLE_SIZE,
    CMD_CURSOR_TRAIL_SPARKLE_SPEED, CMD_CURSOR_TRAIL_SPARKLE_SPREAD, CMD_CURSOR_TRAIL_STYLE,
    CMD_CURSOR_TRAIL_TAPER, CMD_CURSOR_TRAIL_WIDTH, CMD_MENU_CURSOR_CENTER_X,
    CMD_MENU_CURSOR_CENTER_Y, CMD_MENU_CURSOR_CLICK_ALPHA, CMD_MENU_CURSOR_CLICK_COLOR,
    CMD_MENU_CURSOR_CLICK_COLOR_MODE, CMD_MENU_CURSOR_CLICK_DURATION_MS,
    CMD_MENU_CURSOR_CLICK_FX, CMD_MENU_CURSOR_CLICK_SIZE, CMD_MENU_CURSOR_CLICK_STYLE,
    CMD_MENU_CURSOR_FX_LEGACY_FX, ExtCommandSpec, format_command_tooltip,
};
use crate::config::ExtentedConfig;
use crate::features::{
    CURSOR_CLICK_COLOR_SOLID, DEFAULT_CURSOR_FX_COLOR, TEE_TAIL_COLOR_SOLID,
    TEE_TAIL_STYLE_CONSTELLATION, TEE_TAIL_STYLE_HELIX, TEE_TAIL_STYLE_NEW_YEAR,
    TEE_TAIL_STYLE_PLASMA_ORBS, TEE_TAIL_STYLE_SPARKLE_PIXELS, unpack_hsla_color,
};

struct CursorClickGroupUiState {
    enable_id: UiId,
    style: ExtDropDownState,
    color_mode: ExtDropDownState,
    color: ExtColorPickerState,
    size: ExtSliderState,
    alpha: ExtSliderState,
    duration_ms: ExtSliderState,
}

impl Default for CursorClickGroupUiState {
    fn default() -> Self {
        Self {
            enable_id: UiId::new_unique(),
            style: ExtDropDownState::default(),
            color_mode: ExtDropDownState::default(),
            color: ExtColorPickerState::default(),
            size: ExtSliderState::default(),
            alpha: ExtSliderState::default(),
            duration_ms: ExtSliderState::default(),
        }
    }
}

struct CenterCalibrationUiState {
    drag_id: UiId,
    hover_id: UiId,
    reset_id: UiId,
}

impl Default for CenterCalibrationUiState {
    fn default() -> Self {
        Self {
            drag_id: UiId::new_unique(),
            hover_id: UiId::new_unique(),
            reset_id: UiId::new_unique(),
        }
    }
}

/// Persistent widget IDs and control states for game and menu cursor effects.
pub(super) struct CursorFxUiState {
    game_help_button: ButtonContainer,
    menu_help_button: ButtonContainer,
    game_legacy_id: UiId,
    menu_legacy_id: UiId,
    trail_id: UiId,
    trail_fade_id: UiId,
    trail_taper_id: UiId,
    trail_style: ExtDropDownState,
    trail_color_mode: ExtDropDownState,
    trail_color: ExtColorPickerState,
    trail_width: ExtSliderState,
    trail_length: ExtSliderState,
    trail_alpha: ExtSliderState,
    trail_sparkle_density: ExtSliderState,
    trail_sparkle_size: ExtSliderState,
    trail_sparkle_spread: ExtSliderState,
    trail_sparkle_speed: ExtSliderState,
    trail_helix_count: ExtDropDownState,
    game_click: CursorClickGroupUiState,
    game_calibration: CenterCalibrationUiState,
    menu_click: CursorClickGroupUiState,
    menu_calibration: CenterCalibrationUiState,
}

impl Default for CursorFxUiState {
    fn default() -> Self {
        Self {
            game_help_button: ButtonContainer::default(),
            menu_help_button: ButtonContainer::default(),
            game_legacy_id: UiId::new_unique(),
            menu_legacy_id: UiId::new_unique(),
            trail_id: UiId::new_unique(),
            trail_fade_id: UiId::new_unique(),
            trail_taper_id: UiId::new_unique(),
            trail_style: ExtDropDownState::default(),
            trail_color_mode: ExtDropDownState::default(),
            trail_color: ExtColorPickerState::default(),
            trail_width: ExtSliderState::default(),
            trail_length: ExtSliderState::default(),
            trail_alpha: ExtSliderState::default(),
            trail_sparkle_density: ExtSliderState::default(),
            trail_sparkle_size: ExtSliderState::default(),
            trail_sparkle_spread: ExtSliderState::default(),
            trail_sparkle_speed: ExtSliderState::default(),
            trail_helix_count: ExtDropDownState::default(),
            game_click: CursorClickGroupUiState::default(),
            game_calibration: CenterCalibrationUiState::default(),
            menu_click: CursorClickGroupUiState::default(),
            menu_calibration: CenterCalibrationUiState::default(),
        }
    }
}

struct ClickGroupCmds {
    enable: &'static ExtCommandSpec,
    style: &'static ExtCommandSpec,
    color_mode: &'static ExtCommandSpec,
    color: &'static ExtCommandSpec,
    size: &'static ExtCommandSpec,
    alpha: &'static ExtCommandSpec,
    duration_ms: &'static ExtCommandSpec,
}

const GAME_CLICK_CMDS: ClickGroupCmds = ClickGroupCmds {
    enable: &CMD_CURSOR_CLICK_FX,
    style: &CMD_CURSOR_CLICK_STYLE,
    color_mode: &CMD_CURSOR_CLICK_COLOR_MODE,
    color: &CMD_CURSOR_CLICK_COLOR,
    size: &CMD_CURSOR_CLICK_SIZE,
    alpha: &CMD_CURSOR_CLICK_ALPHA,
    duration_ms: &CMD_CURSOR_CLICK_DURATION_MS,
};

const MENU_CLICK_CMDS: ClickGroupCmds = ClickGroupCmds {
    enable: &CMD_MENU_CURSOR_CLICK_FX,
    style: &CMD_MENU_CURSOR_CLICK_STYLE,
    color_mode: &CMD_MENU_CURSOR_CLICK_COLOR_MODE,
    color: &CMD_MENU_CURSOR_CLICK_COLOR,
    size: &CMD_MENU_CURSOR_CLICK_SIZE,
    alpha: &CMD_MENU_CURSOR_CLICK_ALPHA,
    duration_ms: &CMD_MENU_CURSOR_CLICK_DURATION_MS,
};

fn click_group_rows(enabled: bool, color_mode: i32) -> usize {
    if !enabled {
        1
    } else {
        6 + usize::from(color_mode == CURSOR_CLICK_COLOR_SOLID)
    }
}

fn trail_style_extra_rows(style: i32, vulkan_fx: bool) -> usize {
    if !vulkan_fx {
        return match style {
            TEE_TAIL_STYLE_SPARKLE_PIXELS
            | TEE_TAIL_STYLE_NEW_YEAR
            | TEE_TAIL_STYLE_CONSTELLATION => 4,
            TEE_TAIL_STYLE_HELIX => 1,
            _ => 0,
        };
    }
    match style {
        TEE_TAIL_STYLE_SPARKLE_PIXELS | TEE_TAIL_STYLE_CONSTELLATION => 4,
        TEE_TAIL_STYLE_NEW_YEAR => 3,
        TEE_TAIL_STYLE_PLASMA_ORBS => 2,
        TEE_TAIL_STYLE_HELIX => 1,
        _ => 0,
    }
}

pub(super) fn render_game_cursor_fx_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut CursorFxUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let supports_vk = ui.gfx.supports_vulkan_fx();
    let use_new_vk = supports_vk && cfg.cursor_fx_legacy_fx == 0;
    let trail_on = cfg.cursor_trail != 0;
    let show_trail_color = trail_on && cfg.cursor_trail_color_mode == TEE_TAIL_COLOR_SOLID;
    let trail_style_rows = if trail_on {
        trail_style_extra_rows(cfg.cursor_trail_style, use_new_vk)
    } else {
        0
    };
    let trail_rows = if trail_on {
        8 + usize::from(show_trail_color) + trail_style_rows
    } else {
        1
    };
    let click_rows = click_group_rows(cfg.cursor_click_fx != 0, cfg.cursor_click_color_mode);
    let show_calibration = trail_on || cfg.cursor_click_fx != 0;
    let show_legacy = supports_vk && show_calibration;
    let cal_rows = if show_calibration { 3 } else { 0 };

    let (mut area, clipped) = begin_opengl_warn_section_box_with(
        ui,
        scroll,
        col,
        &host.localize("Game cursor FX"),
        trail_rows + click_rows + cal_rows + usize::from(show_legacy),
        &state.game_help_button,
        OPENGL_CURSOR_LEGACY_WARNING,
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    if show_legacy {
        let leg_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.game_legacy_id,
            &host.localize("Legacy effects"),
            &mut cfg.cursor_fx_legacy_fx,
            &leg_row,
            ROW_HEIGHT,
            &CMD_CURSOR_FX_LEGACY_FX,
        );
    }
    let trail_row = next_row(&mut area);
    changed |= ext_checkbox(
        ui,
        host,
        state.trail_id,
        &host.localize("Cursor trail"),
        &mut cfg.cursor_trail,
        &trail_row,
        ROW_HEIGHT,
        &CMD_CURSOR_TRAIL,
    );
    if trail_on {
        changed |= render_cursor_trail_options(
            ui,
            &mut area,
            state,
            cfg,
            show_trail_color,
            use_new_vk,
            host,
        );
    }

    changed |= render_cursor_click_group(
        ui,
        &mut area,
        &mut state.game_click,
        &host.localize("Click effects"),
        &mut cfg.cursor_click_fx,
        &mut cfg.cursor_click_style,
        &mut cfg.cursor_click_color_mode,
        &mut cfg.cursor_click_color,
        &mut cfg.cursor_click_size,
        &mut cfg.cursor_click_alpha,
        &mut cfg.cursor_click_duration_ms,
        &GAME_CLICK_CMDS,
        use_new_vk,
        host,
    );
    if show_calibration {
        let mut cx = cfg.cursor_center_x;
        let mut cy = cfg.cursor_center_y;
        if render_cursor_center_calibration(
            ui,
            &mut area,
            &state.game_calibration,
            cfg,
            false,
            &mut cx,
            &mut cy,
            &CMD_CURSOR_CENTER_X,
            &CMD_CURSOR_CENTER_Y,
            host,
        ) {
            cfg.cursor_center_x = cx;
            cfg.cursor_center_y = cy;
            changed = true;
        }
    }
    changed
}

pub(super) fn render_menu_cursor_fx_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut CursorFxUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let supports_vk = ui.gfx.supports_vulkan_fx();
    let use_new_vk = supports_vk && cfg.menu_cursor_fx_legacy_fx == 0;
    let show_calibration = cfg.menu_cursor_click_fx != 0;
    let show_legacy = supports_vk && show_calibration;
    let rows = click_group_rows(
        cfg.menu_cursor_click_fx != 0,
        cfg.menu_cursor_click_color_mode,
    ) + if show_calibration { 3 } else { 0 }
        + usize::from(show_legacy);
    let (mut area, clipped) = begin_opengl_warn_section_box_with(
        ui,
        scroll,
        col,
        &host.localize("Menu cursor FX"),
        rows,
        &state.menu_help_button,
        OPENGL_CURSOR_LEGACY_WARNING,
        host,
    );
    if clipped {
        return false;
    }

    let mut changed = false;
    if show_legacy {
        let leg_row = next_row(&mut area);
        changed |= ext_checkbox(
            ui,
            host,
            state.menu_legacy_id,
            &host.localize("Legacy effects"),
            &mut cfg.menu_cursor_fx_legacy_fx,
            &leg_row,
            ROW_HEIGHT,
            &CMD_MENU_CURSOR_FX_LEGACY_FX,
        );
    }
    changed |= render_cursor_click_group(
        ui,
        &mut area,
        &mut state.menu_click,
        &host.localize("Click effects"),
        &mut cfg.menu_cursor_click_fx,
        &mut cfg.menu_cursor_click_style,
        &mut cfg.menu_cursor_click_color_mode,
        &mut cfg.menu_cursor_click_color,
        &mut cfg.menu_cursor_click_size,
        &mut cfg.menu_cursor_click_alpha,
        &mut cfg.menu_cursor_click_duration_ms,
        &MENU_CLICK_CMDS,
        use_new_vk,
        host,
    );
    if show_calibration {
        let mut cx = cfg.menu_cursor_center_x;
        let mut cy = cfg.menu_cursor_center_y;
        if render_cursor_center_calibration(
            ui,
            &mut area,
            &state.menu_calibration,
            cfg,
            true,
            &mut cx,
            &mut cy,
            &CMD_MENU_CURSOR_CENTER_X,
            &CMD_MENU_CURSOR_CENTER_Y,
            host,
        ) {
            cfg.menu_cursor_center_x = cx;
            cfg.menu_cursor_center_y = cy;
            changed = true;
        }
    }
    changed
}

fn render_cursor_trail_options(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    state: &mut CursorFxUiState,
    cfg: &mut ExtentedConfig,
    show_color: bool,
    vulkan_fx: bool,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;

    let fade_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.trail_fade_id,
        &host.localize("Fade"),
        &mut cfg.cursor_trail_fade,
        &fade_row,
        ROW_HEIGHT,
        &CMD_CURSOR_TRAIL_FADE,
    );
    let taper_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        state.trail_taper_id,
        &host.localize("Taper"),
        &mut cfg.cursor_trail_taper,
        &taper_row,
        ROW_HEIGHT,
        &CMD_CURSOR_TRAIL_TAPER,
    );

    let style_options = if vulkan_fx {
        [
            host.localize("Laser Trace"),
            host.localize("Pixel Dust"),
            host.localize("Comet Streak"),
            host.localize("Orbital Stream"),
            host.localize("Photon Pulse"),
            host.localize("Cyber Trace"),
            host.localize("Constellation"),
        ]
    } else {
        [
            host.localize("Simple"),
            host.localize("Sparkle pixels"),
            host.localize("Neon glow"),
            host.localize("Helix"),
            host.localize("Plasma orbs"),
            host.localize("New Year"),
            host.localize("Constellation"),
        ]
    };
    let style_refs: Vec<&str> = style_options.iter().map(String::as_str).collect();
    let style_row = next_row(area);
    let cur_style = cfg.cursor_trail_style.clamp(0, 6);
    let next_style = ext_dropdown(
        ui,
        host,
        &mut state.trail_style,
        &style_row,
        &host.localize("Style"),
        cur_style,
        &style_refs,
        &CMD_CURSOR_TRAIL_STYLE,
    );
    if next_style != cur_style {
        cfg.cursor_trail_style = next_style.clamp(0, 6);
        changed = true;
    }

    let style = cfg.cursor_trail_style;
    let show_density = matches!(
        style,
        TEE_TAIL_STYLE_SPARKLE_PIXELS | TEE_TAIL_STYLE_NEW_YEAR | TEE_TAIL_STYLE_CONSTELLATION
    );
    let show_size = show_density || (vulkan_fx && style == TEE_TAIL_STYLE_PLASMA_ORBS);
    let show_spread = if vulkan_fx {
        matches!(
            style,
            TEE_TAIL_STYLE_SPARKLE_PIXELS | TEE_TAIL_STYLE_CONSTELLATION
        )
    } else {
        show_density
    };
    let show_speed = show_size;

    for (enabled, slider_state, val, label, min, max, unit, cmd) in [
        (
            show_density,
            &state.trail_sparkle_density,
            &mut cfg.cursor_trail_sparkle_density,
            "Particle density",
            1,
            8,
            "",
            &CMD_CURSOR_TRAIL_SPARKLE_DENSITY,
        ),
        (
            show_size,
            &state.trail_sparkle_size,
            &mut cfg.cursor_trail_sparkle_size,
            "Particle size",
            50,
            250,
            "%",
            &CMD_CURSOR_TRAIL_SPARKLE_SIZE,
        ),
        (
            show_spread,
            &state.trail_sparkle_spread,
            &mut cfg.cursor_trail_sparkle_spread,
            "Particle spread",
            20,
            250,
            "%",
            &CMD_CURSOR_TRAIL_SPARKLE_SPREAD,
        ),
        (
            show_speed,
            &state.trail_sparkle_speed,
            &mut cfg.cursor_trail_sparkle_speed,
            "Animation speed",
            0,
            300,
            "%",
            &CMD_CURSOR_TRAIL_SPARKLE_SPEED,
        ),
    ] {
        if !enabled {
            continue;
        }
        let row = next_row(area);
        changed |= ext_slider(
            ui,
            host,
            slider_state,
            val,
            &row,
            &host.localize(label),
            min,
            max,
            0,
            unit,
            cmd,
        );
    }
    if style == TEE_TAIL_STYLE_HELIX {
        let row = next_row(area);
        let cur = cfg.cursor_trail_helix_count.clamp(2, 4) - 2;
        let label = if vulkan_fx {
            "Orbital strands"
        } else {
            "Helix strands"
        };
        let next = ext_dropdown(
            ui,
            host,
            &mut state.trail_helix_count,
            &row,
            &host.localize(label),
            cur,
            &["2", "3", "4"],
            &CMD_CURSOR_TRAIL_HELIX_COUNT,
        );
        if next != cur {
            cfg.cursor_trail_helix_count = (next + 2).clamp(2, 4);
            changed = true;
        }
    }

    let color_options = [
        host.localize("Solid"),
        host.localize("Tee color"),
        host.localize("RGB"),
        host.localize("Speed"),
    ];
    let color_refs: Vec<&str> = color_options.iter().map(String::as_str).collect();
    let mode_row = next_row(area);
    let cur_mode = cfg.cursor_trail_color_mode.clamp(0, 3);
    let next_mode = ext_dropdown(
        ui,
        host,
        &mut state.trail_color_mode,
        &mode_row,
        &host.localize("Color mode"),
        cur_mode,
        &color_refs,
        &CMD_CURSOR_TRAIL_COLOR_MODE,
    );
    if next_mode != cur_mode {
        cfg.cursor_trail_color_mode = next_mode.clamp(0, 3);
        changed = true;
    }

    if show_color {
        let color_row = next_row(area);
        let color_label = host.localize("Color");
        changed |= ext_color_picker(
            ui,
            host,
            &state.trail_color,
            &color_row,
            &color_label,
            &mut cfg.cursor_trail_color,
            unpack_hsla_color(DEFAULT_CURSOR_FX_COLOR, 1.0),
            &CMD_CURSOR_TRAIL_COLOR,
        );
    }

    for (slider_state, val, label, min, max, unit, cmd) in [
        (
            &state.trail_width,
            &mut cfg.cursor_trail_width,
            "Width",
            0,
            20,
            "",
            &CMD_CURSOR_TRAIL_WIDTH,
        ),
        (
            &state.trail_length,
            &mut cfg.cursor_trail_length,
            "Length",
            5,
            100,
            "",
            &CMD_CURSOR_TRAIL_LENGTH,
        ),
        (
            &state.trail_alpha,
            &mut cfg.cursor_trail_alpha,
            "Opacity",
            1,
            100,
            "%",
            &CMD_CURSOR_TRAIL_ALPHA,
        ),
    ] {
        let row = next_row(area);
        changed |= ext_slider(
            ui,
            host,
            slider_state,
            val,
            &row,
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

#[allow(clippy::too_many_arguments)]
fn render_cursor_click_group(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    group_state: &mut CursorClickGroupUiState,
    enable_label: &str,
    enabled: &mut i32,
    style: &mut i32,
    color_mode: &mut i32,
    color: &mut u32,
    size: &mut i32,
    alpha: &mut i32,
    duration_ms: &mut i32,
    cmds: &ClickGroupCmds,
    vulkan_fx: bool,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let mut changed = false;
    let enable_row = next_row(area);
    changed |= ext_checkbox(
        ui,
        host,
        group_state.enable_id,
        enable_label,
        enabled,
        &enable_row,
        ROW_HEIGHT,
        cmds.enable,
    );
    if *enabled == 0 {
        return changed;
    }

    let style_options = if vulkan_fx {
        [
            host.localize("Sonar Ping"),
            host.localize("Target Lock"),
            host.localize("Glint Burst"),
            host.localize("Magic circle"),
            host.localize("Aperture Snap"),
            host.localize("Chromatic Wave"),
        ]
    } else {
        [
            host.localize("Ripple ring"),
            host.localize("Shockwave Nova"),
            host.localize("Sparkle burst"),
            host.localize("Magic circle"),
            host.localize("Star burst"),
            host.localize("New Year"),
        ]
    };
    let style_refs: Vec<&str> = style_options.iter().map(String::as_str).collect();
    let style_row = next_row(area);
    let cur_style = (*style).clamp(0, 5);
    let next_style = ext_dropdown(
        ui,
        host,
        &mut group_state.style,
        &style_row,
        &host.localize("Style"),
        cur_style,
        &style_refs,
        cmds.style,
    );
    if next_style != cur_style {
        *style = next_style.clamp(0, 5);
        changed = true;
    }

    let color_options = [
        host.localize("Solid"),
        host.localize("Tee color"),
        host.localize("RGB"),
    ];
    let color_refs: Vec<&str> = color_options.iter().map(String::as_str).collect();
    let mode_row = next_row(area);
    let cur_mode = (*color_mode).clamp(0, 2);
    let next_mode = ext_dropdown(
        ui,
        host,
        &mut group_state.color_mode,
        &mode_row,
        &host.localize("Color mode"),
        cur_mode,
        &color_refs,
        cmds.color_mode,
    );
    if next_mode != cur_mode {
        *color_mode = next_mode.clamp(0, 2);
        changed = true;
    }

    if *color_mode == CURSOR_CLICK_COLOR_SOLID {
        let color_row = next_row(area);
        let color_label = host.localize("Color");
        changed |= ext_color_picker(
            ui,
            host,
            &group_state.color,
            &color_row,
            &color_label,
            color,
            unpack_hsla_color(DEFAULT_CURSOR_FX_COLOR, 1.0),
            cmds.color,
        );
    }

    for (slider_state, val, label, min, max, unit, cmd) in [
        (
            &group_state.size,
            size,
            "Size",
            40,
            220,
            "%",
            cmds.size,
        ),
        (
            &group_state.alpha,
            alpha,
            "Opacity",
            10,
            100,
            "%",
            cmds.alpha,
        ),
        (
            &group_state.duration_ms,
            duration_ms,
            "Duration",
            120,
            1500,
            " ms",
            cmds.duration_ms,
        ),
    ] {
        let row = next_row(area);
        changed |= ext_slider(
            ui,
            host,
            slider_state,
            val,
            &row,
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

#[allow(clippy::too_many_arguments)]
fn render_cursor_center_calibration(
    ui: &mut UiCtx<'_>,
    area: &mut UiRect,
    cal_state: &CenterCalibrationUiState,
    cfg: &ExtentedConfig,
    is_menu: bool,
    center_x: &mut i32,
    center_y: &mut i32,
    cmd_x: &'static ExtCommandSpec,
    cmd_y: &'static ExtCommandSpec,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let cal_rect = next_rows(area, 3);
    let (mut left_area, right_area) = cal_rect.v_split_left(120.0);

    let lbl_row = next_row(&mut left_area);
    ui.do_label(
        &lbl_row,
        &host.localize("Center calibration"),
        13.0,
        TEXTALIGN_ML,
        &LabelProperties::default(),
    );

    let coords_row = next_row(&mut left_area);
    let coords_text = format!("{center_x}%, {center_y}%");
    ui.text.set_text_color(ColorRgba::new(1.0, 1.0, 1.0, 0.72));
    ui.do_label(
        &coords_row,
        &coords_text,
        11.0,
        TEXTALIGN_ML,
        &LabelProperties::default(),
    );
    ui.text.set_text_color(renet_text::DEFAULT_TEXT_COLOR);

    let reset_row = next_row(&mut left_area);
    let (reset_btn, _) = reset_row.v_split_left(72.0);
    let mut changed = false;
    let reset_hover = ui.ui.hot_item() == Some(cal_state.reset_id);
    let reset_bg = if reset_hover {
        ColorRgba::new(1.0, 1.0, 1.0, 0.22)
    } else {
        ColorRgba::new(1.0, 1.0, 1.0, 0.12)
    };
    reset_btn.draw(ui.gfx, reset_bg, Corners::ALL, 4.0);
    ui.do_label(
        &reset_btn,
        &host.localize("Reset"),
        11.5,
        TEXTALIGN_MC,
        &LabelProperties::default(),
    );
    if ui.do_button_logic(cal_state.reset_id, 0, &reset_btn, BUTTONFLAG_LEFT) != 0
        && (*center_x != 0 || *center_y != 0)
    {
        *center_x = 0;
        *center_y = 0;
        changed = true;
    }

    let side = right_area.h.min(right_area.w).max(40.0);
    let preview_box = UiRect::new(
        right_area.x + (right_area.w - side) * 0.5,
        right_area.y + (right_area.h - side) * 0.5,
        side,
        side,
    );
    let box_bg =
        if ui.ui.check_active_item(cal_state.drag_id) || ui.ui.mouse_hovered(&preview_box) {
            ColorRgba::new(0.0, 0.0, 0.0, 0.42)
        } else {
            ColorRgba::new(0.0, 0.0, 0.0, 0.30)
        };
    preview_box.draw(ui.gfx, box_bg, Corners::ALL, 5.0);

    let sprite_rect = preview_box.margin(5.0);
    let mid_x = sprite_rect.x + sprite_rect.w * 0.5;
    let mid_y = sprite_rect.y + sprite_rect.h * 0.5;
    ui.gfx.texture_clear();
    ui.gfx.lines_begin();
    ui.gfx.set_color_rgba(1.0, 1.0, 1.0, 0.15);
    ui.gfx.lines_draw(&[
        LineItem::new(sprite_rect.x, mid_y, sprite_rect.x + sprite_rect.w, mid_y),
        LineItem::new(mid_x, sprite_rect.y, mid_x, sprite_rect.y + sprite_rect.h),
    ]);
    ui.gfx.lines_end();

    host.render_cursor_calibration_preview(ui, &sprite_rect, cfg, is_menu);

    let mouse = ui.ui.mouse_pos();
    if ui.ui.mouse_hovered(&preview_box) && ui.ui.mouse_button_clicked(0) {
        ui.ui.set_active_item(Some(cal_state.drag_id));
    }
    if ui.ui.check_active_item(cal_state.drag_id) {
        if ui.ui.mouse_button(0) {
            let nx = (((mouse.x - sprite_rect.x) / sprite_rect.w.max(1.0)) * 200.0 - 100.0)
                .round()
                .clamp(-100.0, 100.0) as i32;
            let ny = (((mouse.y - sprite_rect.y) / sprite_rect.h.max(1.0)) * 200.0 - 100.0)
                .round()
                .clamp(-100.0, 100.0) as i32;
            if nx != *center_x || ny != *center_y {
                *center_x = nx;
                *center_y = ny;
                changed = true;
            }
        } else {
            ui.ui.set_active_item(None);
        }
    }

    let dot_x = sprite_rect.x + ((*center_x as f32 + 100.0) / 200.0) * sprite_rect.w;
    let dot_y = sprite_rect.y + ((*center_y as f32 + 100.0) / 200.0) * sprite_rect.h;
    ui.gfx.texture_clear();
    ui.gfx.quads_begin();
    ui.gfx.set_color_rgba(0.05, 0.05, 0.05, 0.92);
    ui.gfx.draw_circle(dot_x, dot_y, 3.2, 14);
    ui.gfx.set_color_rgba(1.0, 1.0, 1.0, 0.88);
    ui.gfx.draw_circle(dot_x, dot_y, 2.5, 14);
    ui.gfx.set_color_rgba(1.0, 0.14, 0.14, 1.0);
    ui.gfx.draw_circle(dot_x, dot_y, 1.9, 14);
    ui.gfx.quads_end();
    ui.gfx.set_color_rgba(1.0, 1.0, 1.0, 1.0);

    let tip = format!(
        "{}\n{}",
        format_command_tooltip(cmd_x.into(), |k| host.localize(k)),
        format_command_tooltip(cmd_y.into(), |k| host.localize(k))
    );
    ui.do_button_logic(cal_state.hover_id, 0, &preview_box, BUTTONFLAG_NONE);
    ui.do_tooltip(cal_state.hover_id, &preview_box, &tip, -1.0);

    changed
}
