//! `Visuals` subtab inside `Extented` settings.

use renet_graphics::Corners;
use renet_ui::{BUTTONFLAG_LEFT, ScrollRegion, UiCtx, UiRect, font_icon};

use super::widgets::{
    COLUMN_GAP, ROW_HEIGHT, SectionBoxOptions, ToggleSelectorLayout, begin_section_box,
    ext_checkbox, ext_dropdown, ext_slider, ext_toggle_selector, next_row,
};
use super::{ExtentedUiHost, ExtentedUiState};
use crate::commands::{
    CMD_CUSTOM_FONT, CMD_EMOTE_WHEEL_ANIM_MODE, CMD_EMOTE_WHEEL_ANIM_MS,
    CMD_EMOTE_WHEEL_HOVER_ANIM_MS, CMD_EMOTE_WHEEL_HOVER_SCALE, CMD_FONT_SIZE, CMD_HAMMER_MODE,
    CMD_HUD_WEAPON_ANIM, CMD_NAMEPLATE_COUNTRY, CMD_NAMEPLATE_PING_CIRCLE,
    CMD_NAMEPLATE_PING_POSITION, CMD_NAMEPLATE_PING_STYLE, CMD_WHITE_FEET,
};
use crate::config::ExtentedConfig;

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
    changed |= super::visuals_extra::render_hammer_hit_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::jump_height::render_jump_height_box(ui, scroll, &mut left, state, cfg, host);
    changed |=
        super::visuals_extra::render_frozen_tees_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::visuals_extra::render_rgb_box(ui, scroll, &mut left, state, cfg, host);
    changed |= super::visuals_extra::render_tee_tail_box(ui, scroll, &mut left, state, cfg, host);
    changed |= render_nameplates_box(ui, scroll, &mut right, state, cfg, host);
    changed |= render_hud_box(ui, scroll, &mut right, state, cfg, host);
    changed |= render_emote_wheel_box(ui, scroll, &mut right, state, cfg, host);
    changed |=
        super::visuals_extra::render_detailed_votes_box(ui, scroll, &mut right, state, cfg, host);
    changed |= super::visuals_extra::render_outlines_box(ui, scroll, &mut right, state, cfg, host);
    changed |=
        super::visuals_extra::render_cursor_draw_box(ui, scroll, &mut right, state, cfg, host);
    changed |=
        super::visuals_extra::render_player_indicator_box(ui, scroll, &mut right, state, cfg, host);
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
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Font"),
        2,
        SectionBoxOptions::default(),
        host,
    );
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
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Tee & Hammer"),
        2,
        SectionBoxOptions::default(),
        host,
    );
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

    changed
}

fn render_hud_box(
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
        &host.localize("HUD"),
        1,
        SectionBoxOptions::default(),
        host,
    );
    if clipped {
        return false;
    }

    let anim_labels = [
        host.localize("Off"),
        host.localize("Reduced"),
        host.localize("Full"),
    ];
    let anim_refs: Vec<&str> = anim_labels.iter().map(String::as_str).collect();
    let row = next_row(&mut box_area);
    let cur = cfg.hud_weapon_anim.clamp(0, 2);
    let next = ext_dropdown(
        ui,
        host,
        &mut state.hud_weapon_anim_drop_down,
        &row,
        &host.localize("Weapon bar switch animation"),
        cur,
        &anim_refs,
        &CMD_HUD_WEAPON_ANIM,
    );
    if next != cur {
        cfg.hud_weapon_anim = next.clamp(0, 2);
        return true;
    }
    false
}

fn render_nameplates_box(
    ui: &mut UiCtx<'_>,
    scroll: &mut ScrollRegion,
    col: &mut UiRect,
    state: &mut ExtentedUiState,
    cfg: &mut ExtentedConfig,
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let ping_enabled = cfg.nameplate_ping_circle != 0;
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Nameplates"),
        if ping_enabled { 4 } else { 2 },
        SectionBoxOptions::default(),
        host,
    );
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

    if ping_enabled {
        let pos_left = host.localize("Left");
        let pos_right = host.localize("Right");
        let pos_row = next_row(&mut box_area);
        let pos_lbl = host.localize("Position");
        changed |= ext_toggle_selector(
            ui,
            host,
            &mut state.ping_position_toggle,
            &pos_row,
            &pos_lbl,
            &mut cfg.nameplate_ping_position,
            [&pos_left, &pos_right],
            ToggleSelectorLayout::Horizontal,
            &CMD_NAMEPLATE_PING_POSITION,
        );

        let style_labels = [
            host.localize("Circle"),
            host.localize("Numbers"),
            host.localize("Signal"),
        ];
        let style_refs: Vec<&str> = style_labels.iter().map(String::as_str).collect();
        let style_row = next_row(&mut box_area);
        let cur_style = cfg.nameplate_ping_style.clamp(0, 2);
        let next_style = ext_dropdown(
            ui,
            host,
            &mut state.ping_style_drop_down,
            &style_row,
            &host.localize("Style"),
            cur_style,
            &style_refs,
            &CMD_NAMEPLATE_PING_STYLE,
        );
        if next_style != cur_style {
            cfg.nameplate_ping_style = next_style.clamp(0, 2);
            changed = true;
        }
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
    host: &mut dyn ExtentedUiHost,
) -> bool {
    let hover_enabled = cfg.emote_wheel_hover_scale != 0;
    let (mut box_area, clipped) = begin_section_box(
        ui,
        scroll,
        col,
        &host.localize("Emote wheel"),
        if hover_enabled { 4 } else { 3 },
        SectionBoxOptions::default(),
        host,
    );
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

    let anim_std = host.localize("Standard");
    let anim_seq = host.localize("One by one");
    let anim_row = next_row(&mut box_area);
    let anim_lbl = host.localize("Animation");
    changed |= ext_toggle_selector(
        ui,
        host,
        &mut state.emote_wheel_anim_mode_toggle,
        &anim_row,
        &anim_lbl,
        &mut cfg.emote_wheel_anim_mode,
        [&anim_std, &anim_seq],
        ToggleSelectorLayout::Horizontal,
        &CMD_EMOTE_WHEEL_ANIM_MODE,
    );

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

    if hover_enabled {
        let hover_speed_row = next_row(&mut box_area);
        let hover_suffix = if cfg.emote_wheel_hover_anim_ms > 0 {
            " ms"
        } else {
            " ms (off)"
        };
        if ext_slider(
            ui,
            host,
            &state.emote_wheel_hover_anim,
            &mut cfg.emote_wheel_hover_anim_ms,
            &hover_speed_row,
            &host.localize("Hover animation speed"),
            0,
            1000,
            0,
            hover_suffix,
            &CMD_EMOTE_WHEEL_HOVER_ANIM_MS,
        ) {
            changed = true;
        }
    }

    changed
}
