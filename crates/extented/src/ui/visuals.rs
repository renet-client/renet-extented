//! `Visuals` subtab inside `Extented` settings.

use renet_graphics::Corners;
use renet_ui::{BUTTONFLAG_LEFT, ScrollRegion, UiCtx, UiRect, font_icon};

use super::widgets::{
    COLUMN_GAP, ROW_HEIGHT, begin_section_box, ext_checkbox, ext_color_picker, ext_dropdown,
    ext_slider, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_CUSTOM_FONT, CMD_EMOTE_WHEEL_ANIM_MODE, CMD_EMOTE_WHEEL_ANIM_MS,
    CMD_EMOTE_WHEEL_HOVER_SCALE, CMD_FONT_SIZE, CMD_HAMMER_MODE, CMD_JUMP_HEIGHT,
    CMD_JUMP_HEIGHT_ALPHA, CMD_JUMP_HEIGHT_CEILING_STOP, CMD_JUMP_HEIGHT_COLOR,
    CMD_JUMP_HEIGHT_HIDE_NO_JUMP, CMD_JUMP_HEIGHT_SIZE, CMD_NAMEPLATE_COUNTRY,
    CMD_NAMEPLATE_PING_CIRCLE, CMD_WHITE_FEET,
};
use crate::config::ExtentedConfig;
use crate::features::DEFAULT_JUMP_HEIGHT_RGBA;

pub(super) fn render_visuals_tab(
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
    changed |= render_font_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_tee_hammer_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_nameplates_box(ui, scroll, &mut right, state, cfg, host);
    changed |= render_emote_wheel_box(ui, scroll, &mut right, state, cfg, host);
    changed
}

fn render_font_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let (mut box_area, clipped) = begin_section_box(ui, scroll, col, &host.localize("Font"), 2);
    if clipped {
        return false;
    }

    let mut changed = false;
    let faces: Vec<String> = ui.text.custom_faces().to_vec();
    let face_refs: Vec<&str> = faces.iter().map(String::as_str).collect();
    let cur_face_idx = faces
        .iter()
        .position(|f| f.eq_ignore_ascii_case(&cfg.custom_font))
        .map(|i| i as i32)
        .unwrap_or(0);

    let font_row = next_row(&mut box_area);
    let (drop_area, folder_btn) = font_row.v_split_right(ROW_HEIGHT);
    let drop_area = drop_area.v_split_right(4.0).0;
    if !face_refs.is_empty() {
        let new_idx = ext_dropdown(
            ui,
            host,
            &mut state.font_drop_down,
            &drop_area,
            &host.localize("Custom font"),
            cur_face_idx,
            &face_refs,
            &CMD_CUSTOM_FONT,
        );
        if new_idx != cur_face_idx
            && let Some(selected) = faces.get(new_idx as usize)
        {
            cfg.custom_font = selected.clone();
            host.on_font_changed(ui, &cfg.custom_font);
            changed = true;
        }
    }
    if ui.do_button_font_icon(
        &state.font_dir_btn,
        font_icon::FOLDER,
        0,
        &folder_btn,
        BUTTONFLAG_LEFT,
        Corners::ALL,
        true,
        None,
    ) != 0
    {
        host.open_fonts_dir();
    }

    let size_row = next_row(&mut box_area);
    if ext_slider(
        ui,
        host,
        &state.font_size,
        &mut cfg.font_size,
        &size_row,
        &host.localize("Font size"),
        70,
        150,
        0,
        "%",
        &CMD_FONT_SIZE,
    ) {
        cfg.font_size = cfg.font_size.clamp(70, 150);
        host.on_font_size_changed(ui, cfg.font_size);
        changed = true;
    }

    changed
}

fn render_tee_hammer_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let num_rows = if cfg.jump_height != 0 { 8 } else { 3 };
    let (mut box_area, clipped) =
        begin_section_box(ui, scroll, col, &host.localize("Tee & Hammer"), num_rows);
    if clipped {
        return false;
    }

    let mut changed = false;
    let hammer_labels = [
        host.localize("Normal"),
        host.localize("Rotate with cursor"),
        host.localize("Rotate with cursor like gun"),
    ];
    let hammer_refs: Vec<&str> = hammer_labels.iter().map(String::as_str).collect();
    let hammer_row = next_row(&mut box_area);
    let cur = cfg.hammer_mode.clamp(0, 2);
    let next = ext_dropdown(
        ui,
        host,
        &mut state.hammer_drop_down,
        &hammer_row,
        &host.localize("Hammer mode"),
        cur,
        &hammer_refs,
        &CMD_HAMMER_MODE,
    );
    if next != cur {
        cfg.hammer_mode = next.clamp(0, 2);
        changed = true;
    }

    let feet_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.white_feet_id,
        &host.localize("White feet"),
        &mut cfg.white_feet,
        &feet_row,
        ROW_HEIGHT,
        &CMD_WHITE_FEET,
    ) {
        changed = true;
    }

    let jump_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.jump_height_id,
        &host.localize("Show jump height"),
        &mut cfg.jump_height,
        &jump_row,
        ROW_HEIGHT,
        &CMD_JUMP_HEIGHT,
    ) {
        changed = true;
    }

    if cfg.jump_height != 0 {
        let color_row = next_row(&mut box_area);
        let color_lbl = host.localize("Color");
        if ext_color_picker(
            ui,
            host,
            &state.jump_height_color,
            &color_row,
            &color_lbl,
            &mut cfg.jump_height_color,
            DEFAULT_JUMP_HEIGHT_RGBA,
            &CMD_JUMP_HEIGHT_COLOR,
        ) {
            changed = true;
        }

        let size_row = next_row(&mut box_area);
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

        let alpha_row = next_row(&mut box_area);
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

        let ceil_row = next_row(&mut box_area);
        if ext_checkbox(
            ui,
            host,
            state.jump_height_ceiling_stop_id,
            &host.localize("Stop at ceiling"),
            &mut cfg.jump_height_ceiling_stop,
            &ceil_row,
            ROW_HEIGHT,
            &CMD_JUMP_HEIGHT_CEILING_STOP,
        ) {
            changed = true;
        }

        let hide_no_jump_row = next_row(&mut box_area);
        if ext_checkbox(
            ui,
            host,
            state.jump_height_hide_no_jump_id,
            &host.localize("Hide without double jump"),
            &mut cfg.jump_height_hide_no_jump,
            &hide_no_jump_row,
            ROW_HEIGHT,
            &CMD_JUMP_HEIGHT_HIDE_NO_JUMP,
        ) {
            changed = true;
        }
    }

    changed
}

fn render_nameplates_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let (mut box_area, clipped) =
        begin_section_box(ui, scroll, col, &host.localize("Nameplates"), 2);
    if clipped {
        return false;
    }

    let mut changed = false;
    let ping_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.ping_circle_id,
        &host.localize("Show ping circle next to name"),
        &mut cfg.nameplate_ping_circle,
        &ping_row,
        ROW_HEIGHT,
        &CMD_NAMEPLATE_PING_CIRCLE,
    ) {
        changed = true;
    }
    let country_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.country_flag_id,
        &host.localize("Show country flag next to name"),
        &mut cfg.nameplate_country,
        &country_row,
        ROW_HEIGHT,
        &CMD_NAMEPLATE_COUNTRY,
    ) {
        changed = true;
    }

    changed
}

fn render_emote_wheel_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &dyn ExtentedUiHost,
) -> bool {
    let (mut box_area, clipped) =
        begin_section_box(ui, scroll, col, &host.localize("Emote wheel"), 3);
    if clipped {
        return false;
    }

    let mut changed = false;
    let speed_row = next_row(&mut box_area);
    let suffix = if cfg.emote_wheel_anim_ms > 0 {
        " ms"
    } else {
        " ms (off)"
    };
    if ext_slider(
        ui,
        host,
        &state.emote_wheel_anim,
        &mut cfg.emote_wheel_anim_ms,
        &speed_row,
        &host.localize("Animation speed"),
        0,
        1000,
        0,
        suffix,
        &CMD_EMOTE_WHEEL_ANIM_MS,
    ) {
        changed = true;
    }

    let anim_labels = [host.localize("Standard"), host.localize("One by one")];
    let anim_refs: Vec<&str> = anim_labels.iter().map(String::as_str).collect();
    let anim_row = next_row(&mut box_area);
    let cur_anim = cfg.emote_wheel_anim_mode.clamp(0, 1);
    let next_anim = ext_dropdown(
        ui,
        host,
        &mut state.emote_wheel_anim_mode_drop_down,
        &anim_row,
        &host.localize("Animation"),
        cur_anim,
        &anim_refs,
        &CMD_EMOTE_WHEEL_ANIM_MODE,
    );
    if next_anim != cur_anim {
        cfg.emote_wheel_anim_mode = next_anim.clamp(0, 1);
        changed = true;
    }

    let hover_row = next_row(&mut box_area);
    if ext_checkbox(
        ui,
        host,
        state.emote_wheel_hover_scale_id,
        &host.localize("Enlarge on hover"),
        &mut cfg.emote_wheel_hover_scale,
        &hover_row,
        ROW_HEIGHT,
        &CMD_EMOTE_WHEEL_HOVER_SCALE,
    ) {
        changed = true;
    }

    changed
}
